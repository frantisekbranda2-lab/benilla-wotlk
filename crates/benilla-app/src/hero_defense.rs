//! Hero Defense: vlastni modely ve formatu glTF (GLB) misto M2 z klienta.
//!
//! Server posila jednotky s beznym display id, ktere klient zna (napr. hrad 90000 chodi jako
//! Siege Golem). Pro jednotky vyjmenovane v [`MODELS`] se puvodni model postavi jako obvykle
//! (zustava kvuli klikani a kolizim), jen se schova, a pres nej se vykresli GLB.
//!
//! Modely se ctou ze zdroje `hd://`: slozka z promenne prostredi `HD_ASSETS`, jinak `hd_assets`
//! vedle spustitelneho souboru.
//!
//! Ctyri veci, ktere puvodni M2 dostava od klienta zadarmo a GLB ne:
//! - Svetlo: materialy z glTF se prevedou na material modelu WoW (`WowModelMaterial`), takze je
//!   osvetluje slunce, okolni svetlo, mlha a den/noc stejne jako budovy a objekty mapy.
//! - Orezavani: jednotka se kresli, jen kdyz je v zaberu jeji obrys ([`ModelBound`]), ktery by
//!   jinak byl obrys schovaneho M2.
//! - Stin pod jednotkou: velikost podle vlastniho modelu ([`BlobShadowBox`]), ne podle M2.
//! - Kolize: jednotky ve WoW kolize nemaji, vlastni model dostane pevny valec.
//!
//! Znazorneni aren na zemi je v [`grid`], vyber karty z knizky kouzel v [`cards`], vlastni
//! nacitaci obrazovka v [`loading`], ukazatele zivotu nad jednotkami (misto nameplates WoW)
//! v [`bars`], sloup svetla nad mrtvolou s koristi v [`loot_beam`].

use avian3d::prelude::{Collider, RigidBody};
use bevy::asset::io::AssetSourceBuilder;
use bevy::camera::primitives::Aabb;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;

use benilla_assets::materials::WowModelMaterial;
use benilla_formats::{FogPolicy, ModelBlend};
use benilla_world::lighting::SharedLightBuffer;
use benilla_world::model_render::{model_material, MaterialCache, ShadeSel};

use crate::blob_shadow::BlobShadowBox;
use crate::entities::{ModelBound, VisualAttached};
use crate::net::{Guid, NetEntity};

mod bars;
mod cards;
// Klik na ukazatel zivotu = vyber jednotky (target::hover).
pub(crate) use bars::BarHits;
mod grid;
pub(crate) mod item_names;
pub(crate) mod lang;
mod loading;
mod loot_beam;
pub(crate) mod place;
mod remote_log;
pub(crate) mod spell_text;
mod telegraphs;

/// Zdroj assetu s modely Hero Defense.
const HD_SOURCE: &str = "hd";

/// Jednotka, ktera se vykresli vlastnim modelem.
struct CustomModel {
    /// `creature_template.entry` na serveru.
    entry: u32,
    /// Cesta k GLB uvnitr zdroje `hd://`.
    path: &'static str,
    /// Vysledna velikost modelu ve svete (nezavisle na scale jednotky ze serveru).
    scale: f32,
    /// Natoceni modelu kolem svisle osy vuci smeru jednotky, v radianech.
    yaw: f32,
    /// Obrys modelu v jeho vlastnich jednotkach (pred `scale`): polovina sirky a vyska.
    /// Pocatek modelu je uprostred zakladny.
    half_width: f32,
    height: f32,
    /// Polomer kolizniho valce v jednotkach modelu; `None` = bez kolize.
    collision_radius: Option<f32>,
}

const MODELS: &[CustomModel] = &[
    CustomModel {
        entry: 90000, // Hrad
        path: "castle/castle.glb",
        scale: 13.0, // model je ~1.9 jednotky siroky, hrad tak ma kolem 25 yardu
        yaw: 0.0,
        half_width: 0.95,
        height: 1.9,
        collision_radius: Some(0.7), // kousek uvnitr obrysu, at se o hroty nezasekava
    },
    // Veze s vlastnim modelem (assets/towers/*.glb) uz nejsou: misto vezi jsou jednotky s chodicim
    // modelem z klienta (server hero_defense_units.sql, HERO_DEFENSE_UNITS.md). Funkce [`tower`]
    // zustava pro pripadne dalsi staticke modely.
];

// Staticke veze s vlastnim GLB modelem se zatim nepouzivaji (misto vezi jsou jednotky,
// HERO_DEFENSE_UNITS.md). Zpet: odkomentovat a pridat zaznamy tower(...) do MODELS.
// /// Vez: obrys a kolize podle modelu (kolize kousek uvnitr obrysu).
// const fn tower(entry: u32, path: &'static str, scale: f32, half_width: f32, height: f32) -> CustomModel {
//     CustomModel {
//         entry,
//         path,
//         scale,
//         yaw: 0.0,
//         half_width,
//         height,
//         collision_radius: Some(half_width * 0.85),
//     }
// }

/// Veze Hero Defense: 90300 + linie * 10 + varianta, 5 ras po 7 liniich a linie 35 The Venture Co.
/// (server `hd_defs.h`).
const TOWER_FIRST: u32 = 90300;
const TOWER_LAST: u32 = 90659;
/// Posledni cislo jednotky vyvolane vezi (90890 az 90899, server `hd_defs.h`).
const TOWER_UNIT_LAST: u32 = 90899;

/// Vez nebo jednotka vyvolana vezi (90300 az 90899: veze do 90659, vyvolane 90890 az 90899, mezi
/// nimi je misto pro dalsi rasy; server `hd_defs.h`), podle cisla zaznamu.
pub(crate) fn is_tower_unit(entry: u32) -> bool {
    (TOWER_FIRST..=TOWER_UNIT_LAST).contains(&entry)
}

/// Dark Frost Wyrm (server `gen_units.js`, linie 27 varianta 2): stejny model jako Chilling Frost Wyrm.
const DARK_FROST_WYRM: u32 = 90572;

/// Stala barva modelu jednotky (nasobi texturu jako tint aury): varianty se stejnym modelem z klienta
/// se tak lisi. `None` = bez tintu. Tint aury (zmrazeni, duch) ma prednost.
pub(crate) fn unit_tint(entry: u32) -> Option<[u8; 3]> {
    match entry {
        DARK_FROST_WYRM => Some([95, 80, 150]), // tmave fialovomodry
        _ => None,
    }
}

/// Index vlastniho modelu jednotky do [`MODELS`]. Vez se vylepsuje zmenou zaznamu na serveru
/// (`UpdateEntry`), guid ale nese cislo, se kterym vznikla; varianty linie proto hledaji model
/// zakladni veze (cislo zaokrouhlene dolu na desitky).
fn model_index(entry: u32) -> Option<usize> {
    let key = if (TOWER_FIRST..=TOWER_LAST).contains(&entry) {
        entry - (entry - TOWER_FIRST) % 10
    } else {
        entry
    };
    MODELS.iter().position(|m| m.entry == key)
}

/// Jednotka, ktere uz byl vlastni model pridan; nese index do [`MODELS`].
#[derive(Component)]
struct HdModelSwapped(usize);

/// Dite jednotky s vlastnim modelem (to jedine se neschovava).
#[derive(Component)]
struct HdModelRoot;

/// Dite jednotky s kolizi vlastniho modelu (take se neschovava).
#[derive(Component)]
struct HdModelCollider;

/// Zaregistruje zdroj `hd://`. Musi probehnout pred `AssetPlugin` (v `DefaultPlugins`).
pub(crate) fn register_source(app: &mut App) {
    // web_client: pres `webenv`; na strance je slozka adresa na serveru (`/hd/assets`) a soubory
    // z ni cte ctecka bevy pres HTTP.
    let dir = crate::webenv::var("HD_ASSETS").unwrap_or_else(|| {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|p| p.join("hd_assets")))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "hd_assets".into())
    });
    info!("hero defense: modely z {dir}");
    app.register_asset_source(HD_SOURCE, AssetSourceBuilder::platform_default(&dir, None));
}

pub(crate) fn plugin(app: &mut App) {
    use crate::net::NetHandlerApp;
    // Ve verzi 1.12 se tady svet omezoval na oblast hry (TerrainRegion: zmenseny klient a server
    // meli data jen pro ni). WotLK klient i server maji cely svet, omezeni se nezapina.
    grid::plugin(app);
    bars::plugin(app);
    telegraphs::plugin(app);
    cards::plugin(app);
    loading::plugin(app);
    loot_beam::plugin(app);
    remote_log::plugin(app);
    lang::plugin(app);
    app.add_systems(
        Update,
        (forget_rebuilt, swap_models, hide_original, keep_bound, wow_lit_materials).chain(),
    );
    app.net_handler(benilla_protocol::SessionEventKind::HdData, on_hd_data);
    app.add_systems(Startup, mark_auto_login);
    #[cfg(target_arch = "wasm32")]
    app.add_systems(Last, leave_page_on_exit);
}

/// Klient v prohlizeci nema co ukoncit: konec hry (Odhlasit v menu, Exit Game ve hre) preda
/// strance, ktera hrace odhlasi a ukaze sve prihlaseni (`window.__benilla_quit`, web/index.html).
#[cfg(target_arch = "wasm32")]
fn leave_page_on_exit(mut exits: MessageReader<AppExit>) {
    use wasm_bindgen::JsCast;
    if exits.read().next().is_none() {
        return;
    }
    let global = js_sys::global();
    let hook = js_sys::Reflect::get(&global, &"__benilla_quit".into())
        .ok()
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok());
    if let Some(hook) = hook {
        let _ = hook.call0(&global);
    }
}

/// Klient se prihlasuje sam (jmeno a heslo dala stranka nebo prostredi, [`crate::run_mode::env_login`]):
/// CVar `hdAutoLogin` je po dobu behu 1 a menu (HeroDefenseGlue, HdLogin.lua) zakryje prihlasovaci
/// obrazovku oponou, dokud se neukaze vyber hrdiny. Do souboru se neuklada.
fn mark_auto_login(cvars: Option<ResMut<crate::cvars::Cvars>>) {
    if let Some(mut cvars) = cvars {
        if crate::run_mode::env_login() {
            cvars.own_for_session("hdAutoLogin", Some("1"));
        }
    }
}

/// Radek dat Hero Defense ze serveru (`SMSG_DBLOOKUP`: statistiky hrdinu, zebricek) jako Lua
/// udalost `HD_GLUE_DATA` (arg1 = text) v prave bezicim VM: v menu ji cte vrstva
/// `core/glue/HeroDefenseGlue`. Radek `AD` (doba debuffu na nepratelich) a `ER` (role nepratel)
/// si vezmou ukazatele zivotu ([`bars::AuraTimes`], [`bars::EnemyRoles`]), radky `TG`, `TGX`, `TM`
/// a `HFX` (varovani na zemi, sipka nad jednotkou, rotujici gleva) [`telegraphs::Telegraphs`];
/// do Lua nejdou.
fn on_hd_data(
    In(ev): In<benilla_protocol::SessionEvent>,
    script: Option<NonSendMut<benilla_ui::script::UiScript>>,
    mut remote_log: ResMut<remote_log::RemoteLog>,
    time: Res<Time>,
    mut aura_times: ResMut<bars::AuraTimes>,
    mut roles: ResMut<bars::EnemyRoles>,
    mut telegraphs: ResMut<telegraphs::Telegraphs>,
) {
    let benilla_protocol::SessionEvent::HdData(text) = ev else {
        return;
    };
    // Doba debuffu na nepratelich a role nepratel pro ukazatele zivotu (bars.rs).
    if let Some(rest) = text.strip_prefix("AD;") {
        aura_times.read(rest, time.elapsed_secs_f64());
        return;
    }
    if let Some(rest) = text.strip_prefix("ER;") {
        roles.read(rest, time.elapsed_secs_f64());
        return;
    }
    // Bonus k poskozeni hrdiny do popisu kouzel (spell_text.rs).
    if let Some(rest) = text.strip_prefix("HB;") {
        // HB chodi jen ve hre (aspon kazdych 10 s): centralni log muze posilat (remote_log.rs).
        remote_log.last_data = Some(time.elapsed_secs_f64());
        spell_text::read_bonus(rest);
        return;
    }
    // Rozpis poskozeni kouzla hrdiny pod jeho popis (spell_text.rs).
    if let Some(rest) = text.strip_prefix("SD;") {
        spell_text::read_damage(rest);
        return;
    }
    // Varovani na zemi, sipka nad jednotkou a rotujici gleva (telegraphs.rs).
    if telegraphs.read(&text, time.elapsed_secs_f64()) {
        return;
    }
    if let Some(mut script) = script {
        script.fire_event("HD_GLUE_DATA", vec![benilla_ui::script::ScriptValue::Str(text)]);
    }
}

/// Jednotka, jejiz vizual se prestavuje (zmena display id), dostane vlastni model znovu.
fn forget_rebuilt(mut commands: Commands, mut removed: RemovedComponents<VisualAttached>) {
    for entity in removed.read() {
        if let Ok(mut e) = commands.get_entity(entity) {
            e.remove::<HdModelSwapped>();
        }
    }
}

/// Pomer mezi jednotkami modelu a mistnimi jednotkami jednotky: rodic uz nese scale ze serveru,
/// model ho vyrovna na pozadovanou velikost.
fn local_scale(model: &CustomModel, net: &NetEntity) -> f32 {
    model.scale / net.scale.max(0.01)
}

fn swap_models(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    units: Query<(Entity, &Guid, &NetEntity), (With<VisualAttached>, Without<HdModelSwapped>)>,
    mut collider_epoch: ResMut<benilla_world::collision::ColliderEpoch>,
) {
    for (entity, guid, net) in &units {
        let Some(entry) = benilla_protocol::guid::entry(guid.0) else {
            continue;
        };
        let Some(index) = model_index(entry) else {
            continue;
        };
        let model = &MODELS[index];

        let scale = local_scale(model, net);
        let scene = asset_server.load(GltfAssetLabel::Scene(0).from_asset(format!("{HD_SOURCE}://{}", model.path)));
        commands.entity(entity).insert(HdModelSwapped(index)).with_children(|parent| {
            parent.spawn((
                SceneRoot(scene),
                Transform::from_rotation(Quat::from_rotation_y(model.yaw)).with_scale(Vec3::splat(scale)),
                HdModelRoot,
            ));
            if let Some(radius) = model.collision_radius {
                let height = model.height * scale;
                parent.spawn((
                    RigidBody::Static,
                    Collider::cylinder(radius * scale, height),
                    Transform::from_xyz(0.0, height / 2.0, 0.0),
                    HdModelCollider,
                ));
            }
        });
        if model.collision_radius.is_some() {
            // Mimo frontu stavby kolizi, takze sadu kolideru oznaci sam (jako GameObject v attach).
            collider_epoch.bump();
        }
        info!("hero defense: jednotka {entry} vykreslena modelem {}", model.path);
    }
}

/// Puvodni model schova kazdy snimek: jine systemy (prolinani, LOD) mohou viditelnost vratit.
fn hide_original(
    units: Query<&Children, With<HdModelSwapped>>,
    mut parts: Query<&mut Visibility, (Without<HdModelRoot>, Without<HdModelCollider>)>,
) {
    for children in &units {
        for child in children.iter() {
            if let Ok(mut visibility) = parts.get_mut(child) {
                if *visibility != Visibility::Hidden {
                    *visibility = Visibility::Hidden;
                }
            }
        }
    }
}

/// Obrys pro orezavani a stin pod jednotkou podle vlastniho modelu, ne podle schovaneho M2.
/// Prepisuje se, kdykoli ho klient vrati na obrys M2 (pri stavbe vizualu).
fn keep_bound(
    mut commands: Commands,
    units: Query<(
        Entity,
        &HdModelSwapped,
        &NetEntity,
        Option<&ModelBound>,
        Option<&BlobShadowBox>,
    )>,
) {
    for (entity, swapped, net, current, shadow) in &units {
        let model = &MODELS[swapped.0];
        let s = local_scale(model, net);
        let (min, max) = (
            Vec3::new(-model.half_width * s, 0.0, -model.half_width * s),
            Vec3::new(model.half_width * s, model.height * s, model.half_width * s),
        );
        let want = Aabb::from_min_max(min, max);
        if current.is_none_or(|b| b.0 != want) {
            commands.entity(entity).insert(ModelBound(want));
        }
        let want_shadow = BlobShadowBox { min, max };
        if shadow != Some(&want_shadow) {
            commands.entity(entity).insert(want_shadow);
        }
    }
}

/// Materialy vlastnich modelu prevede na material modelu WoW (`WowModelMaterial`): slunce,
/// okolni svetlo, mlha a den/noc jako u budov a objektu mapy (stinovani `Matte`). Textura zustava
/// z glTF. Ceka, nez je sdileny buffer svetla k dispozici.
fn wow_lit_materials(
    mut commands: Commands,
    meshes: Query<(Entity, &MeshMaterial3d<StandardMaterial>)>,
    parents: Query<&ChildOf>,
    roots: Query<(), With<HdModelRoot>>,
    standard: Res<Assets<StandardMaterial>>,
    mut wow: ResMut<Assets<WowModelMaterial>>,
    mut images: ResMut<Assets<Image>>,
    light: Option<Res<SharedLightBuffer>>,
    mut cache: Local<MaterialCache>,
) {
    let Some(light) = light else {
        return;
    };
    for (entity, handle) in &meshes {
        if !parents.iter_ancestors(entity).any(|a| roots.contains(a)) {
            continue;
        }
        let texture = standard
            .get(&handle.0)
            .and_then(|m| m.base_color_texture.clone());
        // Shader modelu WoW pocita v gamma prostoru a textury WoW nahrava jako surove bajty
        // (`Rgba8Unorm`). glTF nahrava zakladni barvu jako sRGB, ktere GPU pri cteni prevede do
        // linearniho prostoru, a model by vysel o hodne tmavsi. Stejna data, jen bez prevodu.
        if let Some(image) = texture.as_ref().and_then(|t| images.get_mut(t)) {
            let format = image.texture_descriptor.format;
            if format.is_srgb() {
                image.texture_descriptor.format = format.remove_srgb_suffix();
                image.texture_view_descriptor = None;
            }
        }
        let material = model_material(
            &mut cache,
            &mut wow,
            texture,
            ModelBlend::Opaque,
            false, // two_sided
            false, // is_wmo
            false, // is_interior
            false, // is_emissive
            false, // is_additive
            false, // fade_variant
            false, // no_depth_write
            false, // no_depth_test
            FogPolicy::Scene,
            false, // env_map
            ShadeSel::Matte,
            0,    // batch_order
            None, // uv_anim
            None, // rgb_anim
            None, // wmo_class
            None, // sidn
            false, // window
            None, // wmo_unified
            false, // sky_depth
            &light.0,
            None, // instance
            None, // stage2
        );
        commands
            .entity(entity)
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .insert(MeshMaterial3d(material));
    }
}

/// Cislo mapy instance hry na serveru (modul `hd_defs.h`, `HD_INSTANCE_MAP`).
pub(crate) const HD_INSTANCE_MAP: u32 = 900;
/// Mapa, jejiz data instance pouziva: Kalimdor.
const HD_INSTANCE_DATA_MAP: u32 = 1;

/// Mapa, podle ktere klient hleda data (teren, oblohu, minimapu, hudbu), pro cislo mapy ze
/// serveru. Kazda hra Hero Defense bezi ve vlastni instanci mapy [`HD_INSTANCE_MAP`], ktera je
/// vyrez Kalimdoru kolem hradu se stejnymi souradnicemi; v datech klienta takova mapa neni.
pub(crate) fn data_map(server_map: u32) -> u32 {
    if server_map == HD_INSTANCE_MAP {
        HD_INSTANCE_DATA_MAP
    } else {
        server_map
    }
}
