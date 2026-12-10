//! Hero Defense: vyber karty z knizky kouzel (`core/HERO_DEFENSE_SPELLBOOKS.md`).
//!
//! Karty jsou prevzate z Azeroth Survivors (`OutThisLife/azeroth-survivors-re`,
//! `crates/benilla-app/src/survivors/cards.rs` a `fill.rs`, MIT OR Apache-2.0): rozdaji se jedna po
//! druhe, naklani se za mysi, pod mysi se zvednou a pri vyberu vybuchnou. Barva je rarita podle
//! kvality itemu WoW. Bez efektu pozadi (ztmaveni, zare): hra je za kartami videt beze zmeny.
//! Pod kartami tlacitko "Vybrat pozdeji" ve stejnem stylu (knizka zustane, addon se to dozvi pres
//! `HeroDefense_CardLater`) a vedle nej "Prehodit karty (N)", kdyz ho addon nabidce da
//! (`HeroDefense_CardsReroll`; klik si addon vezme pres `HeroDefense_CardReroll` a server posle nove
//! karty, core changelog 120). Vzhled oken addonu (`core/addon/HeroDefense/Skin.lua`) z nich vychazi.
//!
//! Nabidku posila server, addon ji preda pres most `benilla_ui::script::hero_defense_cards`
//! (`HeroDefense_CardsShow`), tady se vykresli, a vyber se zapise zpet do mostu, odkud si ho addon
//! vezme (`HeroDefense_CardPick`) a posle serveru. Hra pri vyberu bezi dal (hraje se ve vic lidech).
//! Klavesy 1 az 3 nejsou: sesilaji kouzla z listy.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::ui::RelativeCursorPosition;
use bevy::ui_render::ui_material::UiMaterial;

use benilla_ui::script::hero_defense_cards::{HdCard, HD_CARDS, HD_SPELL_ICONS};

/// Barvy kvality itemu WoW (`ITEM_QUALITY_COLORS`).
const COMMON: Color = Color::srgb(1.0, 1.0, 1.0);
const UNCOMMON: Color = Color::srgb(0.118, 1.0, 0.0);
const RARE: Color = Color::srgb(0.0, 0.439, 0.867);
const EPIC: Color = Color::srgb(0.639, 0.208, 0.933);
const LEGENDARY: Color = Color::srgb(1.0, 0.502, 0.0);
const GOLD: Color = Color::srgb(1.0, 0.82, 0.0);
const DIM: Color = Color::srgb(0.6, 0.6, 0.6);

const CARD_W: f32 = 236.0;
const CARD_H: f32 = 330.0;
/// Karta rasy stavby je vyssi (pod obrazkem ma strom v bodech) a uzsi (sest ras vedle sebe).
const RACE_CARD_H: f32 = 430.0;
const RACE_CARD_W: f32 = 200.0;
/// Kategorie nabidky "vyber rasy stavby" (server `HD_CARDS_RACE`): karta na rasu, bez "Vybrat pozdeji".
const RACE_CATEGORY: u8 = 5;
/// Sekundy mezi dopadem jedne karty a dalsi.
const DEAL_STAGGER: f32 = 0.09;
const DEAL_SECS: f32 = 0.38;
const PICK_SECS: f32 = 0.28;

const RARITY_NAMES: [&str; 5] = ["Bezna", "Neobvykla", "Vzacna", "Epicka", "Legendarni"];
const RARITY_NAMES_EN: [&str; 5] = ["Common", "Uncommon", "Rare", "Epic", "Legendary"];
/// Sesta barva (zlata) je jen pro kartu rasy (The Venture Co.), kouzla maji rarity 0 az 4.
const RARITY_COLORS: [Color; 6] = [COMMON, UNCOMMON, RARE, EPIC, LEGENDARY, GOLD];
/// Nadpis podle kategorie nabidky: 0 az 3 knizky, 4 vyber za level (`HdSpellbook::Update`), 5 vyber
/// rasy stavby na zacatku hry (`HdSpellbook::OfferRace`).
const TITLES: [&str; 6] =
    ["KNIHA UTOKU", "KNIHA ZKAZY", "KNIHA PODPORY", "KNIHA OBRANY", "NOVY LEVEL", "VYBER RASU"];
const TITLES_EN: [&str; 6] =
    ["BOOK OF ATTACK", "BOOK OF DOOM", "BOOK OF SUPPORT", "BOOK OF DEFENSE", "NEW LEVEL", "CHOOSE A RACE"];

fn rarity_color(r: u8) -> Color {
    RARITY_COLORS[usize::from(r.min(5))]
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(bevy::ui_render::UiMaterialPlugin::<FillMaterial>::default())
        .init_resource::<CardsUi>()
        .add_systems(
            Update,
            (sync_offer, choose_card, later_button, reroll_button, animate_cards, fill_icons).chain(),
        )
        .add_systems(Update, answer_icon_requests)
        .add_systems(OnExit(crate::char_select::ClientState::InWorld), close_on_leaving_world);
}

/// Odchod ze sveta zavre otevrenou nabidku karet. Karty kresli klient mimo okna Lua, takze je
/// konec herniho rozhrani sam neschova: po odhlaseni s otevrenou nabidkou (i po odchodu z lobby,
/// kterym server hrace posle do menu, changelog 45) zustavaly viset pres hlavni menu.
fn close_on_leaving_world() {
    if let Ok(mut b) = HD_CARDS.lock() {
        if b.open {
            b.open = false;
            b.cards.clear();
            b.serial = b.serial.wrapping_add(1);
        }
    }
}

/// Odpovi na dotazy addonu `HeroDefense_SpellIcon`: cesta ikony kouzla ze `SpellIcon.dbc`
/// (neznama kouzla otaznik). Karty knizek kresli addon v okne ve stylu ostatniho UI.
fn answer_icon_requests(spells: Option<Res<crate::ui_action::Spells>>) {
    let Some(spells) = spells.as_deref() else {
        return;
    };
    let Ok(mut s) = HD_SPELL_ICONS.lock() else {
        return;
    };
    if s.requests.is_empty() {
        return;
    }
    for id in std::mem::take(&mut s.requests) {
        let path = spells
            .catalog
            .get(id)
            .and_then(|d| d.icon.clone())
            .unwrap_or_else(|| "Interface\\Icons\\INV_Misc_QuestionMark".into());
        s.icons.insert(id, path);
    }
}

/// Stav okna: ktera nabidka z mostu je na obrazovce a probihajici vyber.
#[derive(Resource, Default)]
struct CardsUi {
    serial: u32,
    root: Option<Entity>,
    font: Option<Handle<Font>>,
    /// Vybrana karta a cas od kliknuti (karta vybuchne, pak se vyber zapise).
    pending: Option<(usize, f32)>,
    count: usize,
    /// "Prehodit karty" uz bylo v teto nabidce stisknuto: dalsi klik nic, dokud neprijdou nove karty.
    reroll_sent: bool,
}

/// Pohyb jedne karty: rozdani, naklon k mysi, zvednuti, vybuch pri vyberu.
#[derive(Component)]
struct Card {
    index: usize,
    /// Sekundy od zacatku rozdavani teto karty; zaporne, dokud ceka na svuj tah.
    t: f32,
    hover: f32,
    tilt: Vec2,
    picked: Option<f32>,
    rarity: u8,
}

/// Tlacitko "Vybrat pozdeji" pod kartami.
#[derive(Component)]
struct LaterButton;

/// Tlacitko "Prehodit karty (N)" vedle nej; `true` = hrdina ma nabiti (jinak je sede a mrtve).
#[derive(Component)]
struct RerollButton(bool);

/// Ikona kouzla, doplni se z `SpellIcon.dbc`, jakmile jsou data klienta nactena.
#[derive(Component)]
struct SpellIcon(u32);

#[derive(Component)]
struct IconDone;

// ---- material (survivors `fill.rs`) ------------------------------------------------------------

/// Velke mekke prechody (licni strana karty, ztmaveni) s ditheringem proti pruhum.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct FillMaterial {
    #[uniform(0)]
    fill: FillUniform,
}

#[derive(Clone, Copy, ShaderType)]
struct FillUniform {
    a: Vec4,
    b: Vec4,
    c: Vec4,
    glow: Vec4,
    glow_at: Vec4,
    shape: Vec4,
}

impl UiMaterial for FillMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://benilla_app/shaders/hd_cards_fill.wgsl".into()
    }
}

fn lin(c: Color) -> Vec4 {
    c.to_linear().to_vec4()
}

impl FillMaterial {
    fn vertical(top: Color, mid: Color, mid_at: f32, bottom: Color, radius: f32) -> Self {
        Self {
            fill: FillUniform {
                a: lin(top),
                b: lin(mid),
                c: lin(bottom),
                glow: Vec4::ZERO,
                glow_at: Vec4::ZERO,
                shape: Vec4::new(radius, 0.0, mid_at, 0.0),
            },
        }
    }

    fn with_glow(mut self, color: Color, at: Vec2, radii: Vec2) -> Self {
        self.fill.glow = lin(color);
        self.fill.glow_at = Vec4::new(at.x, at.y, radii.x, radii.y);
        self
    }

    /// Prechod i zare se pocitaji pro tuto vysku v bodech; vyssi plocha pod ni pokracuje spodni
    /// barvou (karta, ktera vyrostla s textem). Bez toho se pocitaji z vysky plochy.
    fn with_base_height(mut self, px: f32) -> Self {
        self.fill.shape.w = px;
        self
    }
}

// ---- texty ---------------------------------------------------------------------------------------

fn text(font: &Handle<Font>, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(s),
        TextFont {
            font: font.clone(),
            font_size: size,
            ..default()
        },
        TextColor(color),
        TextShadow {
            offset: Vec2::splat(1.5),
            color: Color::BLACK,
        },
    )
}

fn centered(font: &Handle<Font>, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        text(font, s, size, color),
        TextLayout::new_with_justify(Justify::Center),
    )
}

/// Text ze serveru: `^` je novy radek, `>>` sipka. Kody barev WoW (`|cAARRGGBB`, `|r`) pryc: karta
/// je nekresli a text z tooltipu (popis kouzla od addonu v jinem jazyce) je muze nest.
fn display(s: &str) -> String {
    plain(s).replace('^', "\n").replace(">>", "\u{00bb}")
}

/// Text bez kodu barev WoW; `||` je svislitko.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('|') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let code = after.as_bytes();
        if code.first() == Some(&b'|') {
            out.push('|');
            rest = &after[1..];
        } else if matches!(code.first(), Some(b'r' | b'R')) {
            rest = &after[1..];
        } else if matches!(code.first(), Some(b'c' | b'C'))
            && code.len() >= 9
            && code[1..9].iter().all(u8::is_ascii_hexdigit)
        {
            rest = &after[9..];
        } else {
            out.push('|');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Radek textu ze serveru, ktery zacina `!`, je vzacne vylepseni (cile navic, `HdSpellbook`
/// `CardText`): kresli se oranzovo-zlate a vetsi. Vraci radky (text, vzacny).
fn text_lines(s: &str) -> Vec<(String, bool)> {
    s.split('^')
        .map(|line| match line.strip_prefix('!') {
            Some(rare) => (display(rare), true),
            None => (display(line), false),
        })
        .collect()
}

/// Barva vzacneho vylepseni na karte.
const RARE_UPGRADE: Color = Color::srgb(1.0, 0.66, 0.0);

// ---- okno ----------------------------------------------------------------------------------------

/// Nabidka z mostu na obrazovku: pri kazde zmene (nova nabidka, zavreni) se okno postavi znovu.
fn sync_offer(
    mut commands: Commands,
    mut ui: ResMut<CardsUi>,
    asset_server: Res<AssetServer>,
    spells: Option<Res<crate::ui_action::Spells>>,
    mut fills: ResMut<Assets<FillMaterial>>,
    me: Query<&crate::net::ObjectStore, With<crate::net::SelfPlayer>>,
    cvars: Option<Res<crate::cvars::Cvars>>,
) {
    // Jazyk textu okna (CVar hdLanguage, prepina addon Lang.lua); texty karet uz prelozil addon.
    let en = cvars.as_deref().and_then(|c| c.get("hdLanguage")).is_some_and(|v| v == "en");
    let (serial, open, category, cards, rerolls) = {
        let Ok(b) = HD_CARDS.lock() else { return };
        if b.serial == ui.serial {
            return;
        }
        (b.serial, b.open, b.category, b.cards.clone(), b.rerolls)
    };
    ui.serial = serial;
    ui.pending = None;
    ui.reroll_sent = false;
    if let Some(root) = ui.root.take() {
        commands.entity(root).despawn();
    }
    if !open || cards.is_empty() {
        return;
    }
    let font = ui
        .font
        .get_or_insert_with(|| asset_server.load("mpq://Fonts/FRIZQT__.ttf"))
        .clone();
    ui.count = cards.len();
    let root = spawn_root(
        &mut commands,
        &font,
        category,
        &cards,
        rerolls,
        spells.as_deref(),
        me.single().ok(),
        &mut fills,
        en,
    );
    ui.root = Some(root);
}

#[allow(clippy::too_many_arguments)]
fn spawn_root(
    commands: &mut Commands,
    f: &Handle<Font>,
    category: u8,
    cards: &[HdCard],
    rerolls: Option<u32>,
    spells: Option<&crate::ui_action::Spells>,
    me: Option<&crate::net::ObjectStore>,
    fills: &mut Assets<FillMaterial>,
    en: bool,
) -> Entity {
    let race = category == RACE_CATEGORY;
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                // Stred o kus vys: tlacitka pod kartami jinak lezi pres listu jednotek.
                padding: UiRect::bottom(Val::Px(90.0)),
                ..default()
            },
            GlobalZIndex(420),
            bevy::ui::FocusPolicy::Pass,
        ))
        .with_children(|root| {
            let title = if en {
                TITLES_EN.get(usize::from(category)).copied().unwrap_or("SPELLBOOK")
            } else {
                TITLES.get(usize::from(category)).copied().unwrap_or("KNIHA KOUZEL")
            };
            root.spawn(centered(f, title, 52.0, GOLD));
            // Napoveda je jen tady nad kartami: radek pod nimi zakryvala lista jednotek.
            let hint = match (race, en) {
                (true, false) => "Za koho budes stavet jednotky? Klikni na kartu.",
                (false, false) => "Klikni na kartu, kterou chces",
                (true, true) => "Which race will you build units from? Click a card.",
                (false, true) => "Click the card you want",
            };
            root.spawn(centered(f, hint, 16.0, Color::srgb(0.85, 0.78, 0.6)));
            root.spawn(Node {
                // Sest karet ras vedle sebe: uzsi mezery, at se vejdou i na mensi obrazovku.
                column_gap: Val::Px(if race { 12.0 } else { 22.0 }),
                margin: UiRect::new(Val::ZERO, Val::ZERO, Val::Px(28.0), Val::Px(16.0)),
                ..default()
            })
            .with_children(|row| {
                for (i, card) in cards.iter().enumerate() {
                    spawn_card(row, f, i, card, race, spells, me, fills, en);
                }
            });
            // Vyber rasy nema "Vybrat pozdeji": hrac klikne na kartu rasy (i te, kterou uz ma).
            if race {
                return;
            }
            // Vybrat pozdeji a Prehodit karty: male panely jako karta (zlaty ram, tmavy prechod),
            // vedle sebe pod kartami.
            root.spawn(Node {
                column_gap: Val::Px(14.0),
                margin: UiRect::top(Val::Px(14.0)),
                ..default()
            })
            .with_children(|row| {
                row.spawn((LaterButton, small_button(LATER_RING))).with_children(|b| {
                    let later = if en { "Choose later" } else { "Vybrat pozdeji" };
                    b.spawn(centered(f, later, 15.0, GOLD));
                });
                // Prehodit karty: jen kdyz ho addon nabidce dal; bez nabiti sede a nejde stisknout.
                let Some(count) = rerolls else { return };
                let live = count > 0;
                let (ring, ink) = if live { (LATER_RING, GOLD) } else { (REROLL_RING_OFF, DIM) };
                row.spawn((RerollButton(live), small_button(ring))).with_children(|b| {
                    let reroll = if en { "Reroll cards" } else { "Prehodit karty" };
                    b.spawn(centered(f, format!("{reroll} ({count})"), 15.0, ink));
                });
            });
        })
        .id()
}

#[allow(clippy::too_many_arguments)]
fn spawn_card(
    row: &mut bevy::ecs::hierarchy::ChildSpawnerCommands,
    f: &Handle<Font>,
    i: usize,
    card: &HdCard,
    race: bool,
    spells: Option<&crate::ui_action::Spells>,
    me: Option<&crate::net::ObjectStore>,
    fills: &mut Assets<FillMaterial>,
    en: bool,
) {
    let rc = rarity_color(card.rarity);
    // Karta rasy: vyssi, vetsi obrazek, bez jmena rarity a text v bodech zarovnany vlevo.
    let card_h = if race { RACE_CARD_H } else { CARD_H };
    let card_w = if race { RACE_CARD_W } else { CARD_W };
    let icon = if race { 96.0 } else { 74.0 };
    // Nove kouzlo: jeho popis z klienta nad bonusem ze serveru.
    // V jinem jazyce nez cestine popis prelozeny posila addon v textu karty (Spellbook.lua).
    let mut desc = String::new();
    if card.is_new && !en {
        if let Some(d) = spells.and_then(|s| s.catalog.get(card.spell)).and_then(|d| d.description.clone()) {
            desc.push_str(&super::spell_text::expand(&d, me));
            desc.push_str("\n\n");
        }
    }
    // Text ze serveru po radcich, vzacne vylepseni (`!`) jinou barvou.
    let mut lines: Vec<(String, bool)> = Vec::new();
    if !desc.is_empty() {
        lines.push((desc.trim_end().to_string() + "\n", false));
    }
    lines.extend(text_lines(&card.text));
    let tag_color = if card.is_new {
        Color::srgb(0.3, 1.0, 0.3)
    } else {
        Color::WHITE
    };

    row.spawn((
        Card {
            index: i,
            t: -(i as f32) * DEAL_STAGGER,
            hover: 0.0,
            tilt: Vec2::ZERO,
            picked: None,
            rarity: card.rarity,
        },
        Button,
        Interaction::default(),
        RelativeCursorPosition::default(),
        Node {
            width: Val::Px(card_w),
            // Nejmensi vyska: karta s delsim textem vyroste a ostatni karty v rade se ji prizpusobi
            // (rada je roztahuje), takze text nikdy nepretece pres spodni okraj.
            min_height: Val::Px(card_h),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::new(Val::Px(16.0), Val::Px(16.0), Val::Px(18.0), Val::Px(14.0)),
            row_gap: Val::Px(6.0),
            border: UiRect::all(Val::Px(2.0)),
            border_radius: BorderRadius::ZERO,
            ..default()
        },
        BorderColor::all(rc),
        BoxShadow::new(rc.with_alpha(0.0), Val::Px(0.0), Val::Px(0.0), Val::Px(0.0), Val::Px(26.0)),
        UiTransform {
            translation: Val2::px(0.0, 260.0),
            scale: Vec2::splat(0.6),
            rotation: Rot2::degrees(-14.0),
        },
        Visibility::Hidden,
    ))
    .with_children(|c| {
        // Tmava licni strana osvetlena shora barvou rarity: jedna plocha pres celou kartu. Prechod
        // a zare u ikony se pocitaji pro vysku zakladni karty (`with_base_height`); kdyz karta
        // vyroste s textem, pokracuje plocha pod ni spodni barvou prechodu. Dve plochy pod sebou
        // nechavaly na styku viditelnou linku.
        let inner_h = card_h - 4.0;
        c.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                ..default()
            },
            MaterialNode(
                fills.add(
                    FillMaterial::vertical(
                        rc.mix(&Color::BLACK, 0.55).with_alpha(0.98),
                        Color::srgba(0.05, 0.04, 0.035, 0.97),
                        0.42,
                        Color::srgba(0.02, 0.015, 0.01, 0.98),
                        0.0, // ostre rohy jako okna addonu
                    )
                    .with_glow(
                        rc.with_alpha(0.45),
                        Vec2::new(0.5, 60.0 / inner_h),
                        Vec2::new((card_w - 4.0) / 2.0 / inner_h, 90.0 / inner_h),
                    )
                    .with_base_height(inner_h),
                ),
            ),
            bevy::ui::FocusPolicy::Pass,
        ));
        // Cislo karty a rarita nahore.
        c.spawn(Node {
            width: Val::Percent(100.0),
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        })
        .with_children(|top| {
            top.spawn(text(f, format!("{}", i + 1), 15.0, DIM));
            // U karty rasy je rarita jen barva karty, jmeno rarity by matlo.
            let names = if en { &RARITY_NAMES_EN } else { &RARITY_NAMES };
            let rarity = if race { "" } else { names[usize::from(card.rarity.min(4))] };
            top.spawn(text(f, rarity, 13.0, rc));
        });
        // Ikona v pozlacenem luzku.
        c.spawn((
            Node {
                width: Val::Px(icon),
                height: Val::Px(icon),
                margin: UiRect::vertical(Val::Px(6.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::ZERO,
                ..default()
            },
            BorderColor::all(rc.mix(&GOLD, 0.4)),
            BoxShadow::new(rc.with_alpha(0.55), Val::Px(0.0), Val::Px(0.0), Val::Px(2.0), Val::Px(14.0)),
        ))
        .with_children(|s| {
            s.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    border_radius: BorderRadius::ZERO,
                    ..default()
                },
                ImageNode {
                    color: Color::srgba(0.0, 0.0, 0.0, 0.6),
                    ..default()
                },
                SpellIcon(card.spell),
            ));
        });
        c.spawn(centered(f, card.name.clone(), 21.0, rc.mix(&Color::WHITE, 0.25)));
        c.spawn(centered(f, display(&card.tag), 14.0, tag_color));
        // Puntiky: rank ted a ten, ktery vyber prida.
        if card.max_rank > 0 {
            c.spawn(Node {
                column_gap: Val::Px(4.0),
                margin: UiRect::vertical(Val::Px(2.0)),
                ..default()
            })
            .with_children(|pips| {
                for r in 0..card.max_rank {
                    let color = if r < card.rank {
                        GOLD
                    } else if r == card.rank {
                        rc
                    } else {
                        Color::srgba(1.0, 1.0, 1.0, 0.12)
                    };
                    pips.spawn((
                        Node {
                            width: Val::Px(14.0),
                            height: Val::Px(6.0),
                            border_radius: BorderRadius::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(color),
                    ));
                }
            });
        }
        c.spawn((
            Node {
                width: Val::Percent(80.0),
                height: Val::Px(1.0),
                margin: UiRect::vertical(Val::Px(4.0)),
                ..default()
            },
            BackgroundGradient::from(LinearGradient::to_right(vec![
                ColorStop::percent(rc.with_alpha(0.0), 0.0),
                ColorStop::percent(rc.with_alpha(0.8), 50.0),
                ColorStop::percent(rc.with_alpha(0.0), 100.0),
            ])),
        ));
        let justify = if race { Justify::Left } else { Justify::Center };
        c.spawn((text(f, "", 13.0, Color::srgb(0.92, 0.9, 0.84)), TextLayout::new_with_justify(justify)))
            .with_children(|t| {
                for (k, (line, rare)) in lines.iter().enumerate() {
                    let body = if k + 1 < lines.len() { format!("{line}\n") } else { line.clone() };
                    let (size, color) = if *rare {
                        (15.0, RARE_UPGRADE)
                    } else {
                        (13.0, Color::srgb(0.92, 0.9, 0.84))
                    };
                    t.spawn((
                        TextSpan::new(body),
                        TextFont {
                            font: f.clone(),
                            font_size: size,
                            ..default()
                        },
                        TextColor(color),
                    ));
                }
            });
    });
}

fn ease_out_back(t: f32) -> f32 {
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

const LATER_RING: Color = Color::srgba(0.55, 0.45, 0.27, 0.9);
const LATER_RING_HOVER: Color = Color::srgb(0.85, 0.7, 0.4);
/// Ram tlacitka "Prehodit karty" bez nabiti.
const REROLL_RING_OFF: Color = Color::srgba(0.35, 0.33, 0.3, 0.9);

/// Male tlacitko pod kartami ("Vybrat pozdeji", "Prehodit karty"): zlaty ram, tmavy prechod.
fn small_button(ring: Color) -> impl Bundle {
    (
        Button,
        Interaction::default(),
        Node {
            padding: UiRect::axes(Val::Px(22.0), Val::Px(7.0)),
            border: UiRect::all(Val::Px(2.0)),
            border_radius: BorderRadius::ZERO,
            ..default()
        },
        BorderColor::all(ring),
        BackgroundGradient::from(LinearGradient::to_bottom(vec![
            ColorStop::percent(Color::srgba(0.13, 0.1, 0.055, 0.95), 0.0),
            ColorStop::percent(Color::srgba(0.05, 0.04, 0.025, 0.95), 100.0),
        ])),
        BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.5), Val::Px(0.0), Val::Px(3.0), Val::Px(0.0), Val::Px(10.0)),
    )
}

/// "Vybrat pozdeji": okno zavrit, knizka zustane (addon si to vezme z mostu a serveru nic neposle).
fn later_button(
    mut commands: Commands,
    mut ui: ResMut<CardsUi>,
    mut buttons: Query<(&Interaction, &mut BorderColor), (With<LaterButton>, Changed<Interaction>)>,
) {
    if ui.root.is_none() || ui.pending.is_some() {
        return;
    }
    let mut close = false;
    for (interaction, mut border) in &mut buttons {
        match interaction {
            Interaction::Pressed => close = true,
            Interaction::Hovered => *border = BorderColor::all(LATER_RING_HOVER),
            Interaction::None => *border = BorderColor::all(LATER_RING),
        }
    }
    if !close {
        return;
    }
    if let Some(root) = ui.root.take() {
        commands.entity(root).despawn();
    }
    if let Ok(mut b) = HD_CARDS.lock() {
        b.later = true;
        b.open = false;
        b.cards.clear();
        b.serial = b.serial.wrapping_add(1);
        ui.serial = b.serial;
    }
}

/// "Prehodit karty": okno zustane, addon si klik vezme z mostu (`HeroDefense_CardReroll`) a pozada
/// server o nove karty; ty prijdou jako nova nabidka a okno se postavi znovu. Jen jednou na nabidku.
#[allow(clippy::type_complexity)]
fn reroll_button(
    mut ui: ResMut<CardsUi>,
    mut buttons: Query<(&RerollButton, &Interaction, &mut BorderColor), Changed<Interaction>>,
) {
    if ui.root.is_none() || ui.pending.is_some() {
        return;
    }
    let mut click = false;
    for (button, interaction, mut border) in &mut buttons {
        if !button.0 {
            continue;
        }
        match interaction {
            Interaction::Pressed => click = true,
            Interaction::Hovered => *border = BorderColor::all(LATER_RING_HOVER),
            Interaction::None => *border = BorderColor::all(LATER_RING),
        }
    }
    if !click || ui.reroll_sent {
        return;
    }
    ui.reroll_sent = true;
    if let Ok(mut b) = HD_CARDS.lock() {
        b.reroll = true;
    }
}

/// Klik na kartu: zacne jeji vybuch, vyber se zapise az po nem.
fn choose_card(mut ui: ResMut<CardsUi>, cards: Query<(&Card, &Interaction), Changed<Interaction>>) {
    // Po "Prehodit karty" se ceka na nove karty: klik by server vzal uz jako vyber z nich.
    if ui.root.is_none() || ui.pending.is_some() || ui.reroll_sent {
        return;
    }
    let pick = cards
        .iter()
        .find(|(c, i)| **i == Interaction::Pressed && c.t >= DEAL_SECS)
        .map(|(c, _)| c.index);
    if let Some(i) = pick.filter(|&i| i < ui.count) {
        ui.pending = Some((i, 0.0));
    }
}

/// Rozdani, naklon, zvednuti a vybuch (survivors `animate_cards`), v realnem case.
#[allow(clippy::type_complexity)]
fn animate_cards(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut ui: ResMut<CardsUi>,
    mut cards: Query<(
        &mut Card,
        &Interaction,
        &RelativeCursorPosition,
        &mut UiTransform,
        &mut BoxShadow,
        &mut Visibility,
    )>,
) {
    if ui.root.is_none() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    let chosen = ui.pending.map(|(i, _)| i);
    for (mut card, interaction, cursor, mut tf, mut shadow, mut vis) in &mut cards {
        let card = &mut *card;
        card.t += dt;
        if card.t < 0.0 {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Inherited;
        let deal = (card.t / DEAL_SECS).clamp(0.0, 1.0);
        let e = ease_out_back(deal);
        let hot = *interaction != Interaction::None && chosen.is_none() && deal >= 1.0;
        let k = 1.0 - (-dt * 14.0).exp();
        let hv = card.hover;
        card.hover = hv + ((if hot { 1.0 } else { 0.0 }) - hv) * k;
        let want_tilt = if hot {
            cursor
                .normalized
                .unwrap_or_default()
                .clamp(Vec2::splat(-0.5), Vec2::splat(0.5))
        } else {
            Vec2::ZERO
        };
        let tl = card.tilt;
        card.tilt = tl + (want_tilt - tl) * k;
        let h = card.hover;
        // Vyber: vybrana karta naroste a zvedne se, ostatni odpadnou.
        let (pick_scale, pick_y, pick_fade) = match chosen {
            Some(c) if c == card.index => {
                let p = card.picked.get_or_insert(0.0);
                *p += dt;
                let u = (*p / PICK_SECS).clamp(0.0, 1.0);
                (1.0 + 0.18 * u, -30.0 * u, 0.0)
            }
            Some(_) => {
                let p = card.picked.get_or_insert(0.0);
                *p += dt;
                let u = (*p / PICK_SECS).clamp(0.0, 1.0);
                (1.0 - 0.15 * u, 140.0 * u * u, u)
            }
            None => (1.0, 0.0, 0.0),
        };
        // Naoko perspektivni naklon: karta se toci k strane mysi a nakloni se s ni.
        let lean = card.tilt.x * 7.0;
        let squash = 1.0 - card.tilt.x.abs() * 0.08;
        let bob = (now * 2.2 + card.index as f32 * 1.3).sin() * 1.5 * (1.0 - h);
        tf.translation = Val2::px(
            0.0,
            (1.0 - e) * 260.0 - 18.0 * h + card.tilt.y * 8.0 + bob + pick_y,
        );
        let s = (0.6 + 0.4 * e) * (1.0 + 0.06 * h) * pick_scale;
        tf.scale = Vec2::new(s * squash, s * (1.0 + card.tilt.y.abs() * 0.02));
        tf.rotation = Rot2::degrees((1.0 - e) * -14.0 + lean);
        let rc = rarity_color(card.rarity);
        if let Some(sh) = shadow.0.first_mut() {
            sh.color = rc.with_alpha((0.25 + 0.6 * h) * (1.0 - pick_fade));
            sh.blur_radius = Val::Px(18.0 + 22.0 * h);
            sh.spread_radius = Val::Px(2.0 + 4.0 * h);
            sh.y_offset = Val::Px(6.0 + 10.0 * h);
        }
        if pick_fade >= 1.0 {
            *vis = Visibility::Hidden;
        }
    }
    // Po vybuchu: vyber do mostu pro addon, okno zavrit.
    if let Some((i, t)) = ui.pending.as_mut() {
        *t += dt;
        if *t >= PICK_SECS {
            let i = *i;
            ui.pending = None;
            if let Some(root) = ui.root.take() {
                commands.entity(root).despawn();
            }
            if let Ok(mut b) = HD_CARDS.lock() {
                b.picked = Some(i as u32);
                b.open = false;
                b.cards.clear();
                b.serial = b.serial.wrapping_add(1);
                ui.serial = b.serial;
            }
        }
    }
}

/// Ikony z `SpellIcon.dbc`, jakmile jsou data klienta a cteni assetu nahore (survivors `fill_icons`).
fn fill_icons(
    mut commands: Commands,
    mut slots: Query<(Entity, &mut ImageNode, &SpellIcon), Without<IconDone>>,
    spells: Option<Res<crate::ui_action::Spells>>,
    mut assets: Option<ResMut<benilla_assets::WorldAssets>>,
    mut images: ResMut<Assets<Image>>,
    mut cache: Local<std::collections::HashMap<u32, Handle<Image>>>,
) {
    let (Some(spells), Some(assets)) = (spells.as_deref(), assets.as_deref_mut()) else {
        return;
    };
    for (e, mut img, icon) in &mut slots {
        let handle = match cache.get(&icon.0) {
            Some(h) => Some(h.clone()),
            None => {
                let path = spells
                    .catalog
                    .get(icon.0)
                    .and_then(|d| d.icon.clone())
                    .unwrap_or_else(|| "Interface\\Icons\\INV_Misc_QuestionMark".into());
                let h = assets.sprite_texture(&format!("{path}.blp"), &mut images);
                if let Some(h) = &h {
                    cache.insert(icon.0, h.clone());
                }
                h
            }
        };
        if let Some(h) = handle {
            img.image = h;
            img.color = Color::WHITE;
        }
        commands.entity(e).insert(IconDone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_text_drops_wow_color_codes() {
        assert_eq!(plain("|cffffffffEach 3 s: 12, total 96 (8x)|r"), "Each 3 s: 12, total 96 (8x)");
        assert_eq!(plain("a |cFF1EFF00+ Tick base: 12|R b"), "a + Tick base: 12 b");
        assert_eq!(plain("5 || 6"), "5 | 6");
        // Co kod barvy neni, zustava: svislitko na konci, kratky nebo nehexadecimalni kod.
        assert_eq!(plain("konec |"), "konec |");
        assert_eq!(plain("|cff12 kratke"), "|cff12 kratke");
        assert_eq!(plain("|czzzzzzzz text"), "|czzzzzzzz text");
        assert_eq!(plain("žluťoučký |cffffd100kůň|r"), "žluťoučký kůň");
    }

    #[test]
    fn card_text_lines_keep_the_rare_mark_and_lose_codes() {
        let lines = text_lines("Popis^^|cffffffffBonus: +2|r^!Cile 1 >> 2");
        assert_eq!(
            lines,
            vec![
                ("Popis".to_string(), false),
                (String::new(), false),
                ("Bonus: +2".to_string(), false),
                ("Cile 1 \u{00bb} 2".to_string(), true),
            ]
        );
    }
}
