//! Hero Defense: nazvy mist herni plochy misto nazvu oblasti WoW (changelog modulu 68).
//!
//! Hrad a areny lezi v terenu Kalimdoru na rozhrani oblasti The Shimmering Flats a Mirage Raceway
//! a klient pri prechodu hranice ukazoval jejich nazvy. Na herni plose se proto text zony a oblasti
//! (`area.rs`, `feed_zone_events`) bere odsud: zona je [`ZONE`], oblast "Okoli hradu" nebo
//! "Arena 1" az "Arena 8" podle toho, kde hrdina stoji. Texty jsou cesky bez diakritiky jako vsechny
//! texty hry; do anglictiny je preklada addon pri kresleni (`Lang.lua` obaluje `SetText`, slovnik
//! `tools/preklad/en.tsv`: "Okoli hradu" = "Castle Area").
//!
//! Geometrie je stejna jako na serveru (`hd_defs.h`, `HdArenaInArea`, a `hd_game.cpp`: arena k lezi
//! na pozici k kruhu o deviti pozicich, pozice 0 je cesta bosse) a jako v `benilla-assets`
//! `hd_terrain.rs`, odkud se sem neda sahnout.

/// Zona herni plochy: nazev hry.
pub(crate) const ZONE: &str = "Argent Stand";
/// Vse, co neni arena: nadvori u hradu, rampy pod arenami, cesta bosse.
pub(crate) const CASTLE_AREA: &str = "Okoli hradu";

/// Cislo zony pro volbu udalosti zony (`area.rs`, `elect_event`): na herni plose jedno, at se pri
/// prechodu mezi oblastmi WoW neohlasi nova zona. V AreaTable.dbc takove cislo neni.
pub(crate) const ZONE_ID: u32 = 0xFFFF_0900;

// Hrad: poloha a natoceni (server HD_CASTLE_X, HD_CASTLE_Y, HD_CASTLE_O).
const CX: f32 = -6180.0;
const CY: f32 = -3710.0;
const CO: f32 = 4.7124;
/// Pozic v kruhu kolem hradu (server HD_RING_SLOTS): cesta bosse a osm aren.
const SLOTS: u8 = 9;
/// Dal od hradu uz herni plocha neni (server HD_HUD_RANGE: tam konci i minimapa aren).
const RANGE: f32 = 400.0;

// Oblast areny (server HD_RAMP_TOP, HD_RAMP_BOTTOM, HD_RAMP_HALF a HD_AREA_*).
const RAMP_TOP: f32 = 97.0;
const RAMP_BOTTOM: f32 = 79.0;
const RAMP_HALF: f32 = 6.0;
const AREA_FAR: f32 = 260.0;
const AREA_TAN: f32 = 0.363_97;
const AREA_FRONT: f32 = 10.0;
const AREA_SIDE_MARGIN: f32 = 4.0;
const AREA_RAMP_MARGIN: f32 = 2.0;

/// Zona WoW, ve ktere herni plocha lezi (Thousand Needles): kdyz teren pod hrdinou cislo oblasti
/// nema, berou se z ni vlastnosti oblasti (PvP, letani), ktere `area.rs` cte z AreaTable.dbc.
pub(crate) const STOCK_ZONE: u32 = 400;

/// Oblasti WoW (AreaTable.dbc), ve kterych herni plocha lezi: Thousand Needles, The Shimmering
/// Flats a Mirage Raceway (stejna trojice jako u hudby zony, `sound/zone.rs`). Server pri prvnim
/// vstupu hrdiny posila jejich objeveni; klient ho neohlasuje (`combat_log/progress.rs`).
pub(crate) fn is_stock_area(area: u32) -> bool {
    matches!(area, 400 | 439 | 2240)
}

/// Bod v mistnich souradnicich pozice `slot` kruhu: (od hradu, doleva).
fn local(x: f32, y: f32, slot: u8) -> (f32, f32) {
    let o = CO + f32::from(slot) * std::f32::consts::TAU / f32::from(SLOTS);
    let (dx, dy) = (x - CX, y - CY);
    (dx * o.cos() + dy * o.sin(), -dx * o.sin() + dy * o.cos())
}

/// Server `HdArenaInArea`: plosina s okolnimi skalami (vysec mezi osami k sousednim arenam) a rampa.
fn in_area(forward: f32, left: f32) -> bool {
    let side = left.abs();
    if forward >= RAMP_TOP - AREA_FRONT {
        return forward <= AREA_FAR && side <= forward.max(RAMP_TOP) * AREA_TAN + AREA_SIDE_MARGIN;
    }
    forward >= RAMP_BOTTOM && side <= RAMP_HALF + AREA_RAMP_MARGIN
}

/// Cislo areny (1 az 8), ve ktere bod lezi. Oblasti sousednich aren se u osy mezi nimi prekryvaji,
/// vyhrava ta, k jejiz ose je bod bliz.
pub(crate) fn arena_at(x: f32, y: f32) -> Option<u8> {
    (1..SLOTS)
        .filter_map(|k| {
            let (forward, left) = local(x, y, k);
            in_area(forward, left).then_some((k, left.abs()))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

/// Text zony a oblasti pro bod sveta (souradnice WoW), `None` mimo herni plochu.
pub(crate) fn names(x: f32, y: f32) -> Option<(&'static str, String)> {
    if (x - CX).hypot(y - CY) > RANGE {
        return None;
    }
    let place = match arena_at(x, y) {
        Some(k) => format!("Arena {k}"),
        None => CASTLE_AREA.to_string(),
    };
    Some((ZONE, place))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bod pozice `slot`: `forward` od hradu po ose, `left` doleva.
    fn at(slot: u8, forward: f32, left: f32) -> (f32, f32) {
        let o = CO + f32::from(slot) * std::f32::consts::TAU / f32::from(SLOTS);
        (
            CX + forward * o.cos() - left * o.sin(),
            CY + forward * o.sin() + left * o.cos(),
        )
    }

    #[test]
    fn every_arena_names_its_own_grid_and_ramp() {
        for k in 1..SLOTS {
            // Stred mrizky, jeji rohy, Cerny trh u vychodu a rampa.
            for (forward, left) in [
                (150.0, 0.0),
                (101.0, 29.0),
                (199.0, -29.0),
                (98.5, 20.0),
                (85.0, 0.0),
            ] {
                let (x, y) = at(k, forward, left);
                assert_eq!(arena_at(x, y), Some(k), "arena {k} ({forward}, {left})");
                assert_eq!(names(x, y), Some((ZONE, format!("Arena {k}"))));
            }
        }
    }

    #[test]
    fn the_court_and_the_boss_lane_are_the_castle_area() {
        // Hrad, nadvori pod rampou kazde areny a cesta bosse (pozice 0).
        let mut points = vec![(CX, CY), at(0, 150.0, 0.0), at(0, 240.0, 10.0)];
        points.extend((1..SLOTS).map(|k| at(k, 60.0, 0.0)));
        for (x, y) in points {
            assert_eq!(arena_at(x, y), None, "({x}, {y})");
            assert_eq!(names(x, y), Some((ZONE, CASTLE_AREA.to_string())));
        }
    }

    #[test]
    fn a_point_between_two_arenas_goes_to_the_nearer_axis() {
        // Osa mezi arenami 3 a 4 je 20 stupnu od obou; krok k jedne z nich rozhodne.
        let (f, l) = (150.0 * 20f32.to_radians().cos(), 150.0 * 20f32.to_radians().sin());
        let (x, y) = at(3, f, l - 1.0);
        assert_eq!(arena_at(x, y), Some(3));
        let (x, y) = at(3, f, l + 1.0);
        assert_eq!(arena_at(x, y), Some(4));
    }

    #[test]
    fn only_the_areas_under_the_play_field_are_silenced() {
        assert!(is_stock_area(400) && is_stock_area(439) && is_stock_area(2240));
        // Elwynn Forest, Durotar: jinde se objeveni hlasi dal.
        assert!(!is_stock_area(12) && !is_stock_area(14) && !is_stock_area(0));
    }

    #[test]
    fn far_from_the_castle_the_stock_names_stay() {
        assert_eq!(names(CX + 500.0, CY), None);
        assert_eq!(names(0.0, 0.0), None);
    }
}
