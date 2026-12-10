//! Hero Defense: slovnik addonu pro texty, ktere kresli klient mimo Lua (changelog modulu 68).
//!
//! Zdrojove texty hry jsou cesky a do anglictiny je preklada addon pri kresleni (`Lang.lua` obaluje
//! `SetText`, slovnik `HeroDefense_LangEN` z `tools/preklad/en.tsv`). Jmena nad hlavami jednotek
//! a NPC ale kresli klient primo z odpovedi serveru (`nameplates.rs`), takze zustavala cesky, i kdyz
//! tooltip te same jednotky uz byl anglicky. [`Dictionary`] je kopie slovniku addonu, nactena z VM
//! jednou za sezeni, a [`Dictionary::translate`] v ni hleda cele jmeno, kdyz je jazyk hry anglictina
//! (CVar `hdLanguage`).

use std::borrow::Cow;
use std::collections::HashMap;

use bevy::prelude::*;

/// Slovnik addonu (cesky text -> anglicky) a jestli se ma pouzit.
#[derive(Resource, Default)]
pub(crate) struct Dictionary {
    /// Sezeni VM, ze ktereho slovnik je.
    session: Option<u64>,
    en: HashMap<String, String>,
    /// Jazyk hry je anglictina.
    active: bool,
}

impl Dictionary {
    /// Text v jazyce hry, `None` = nechat, jak je (cestina, nebo text ve slovniku neni).
    ///
    /// Hleda se cely text. Kdyz ve slovniku neni, prelozi se aspon zacatek pred prvni cislici,
    /// znakem `+` nebo zavorkou ("Puskar +2", "Mag boure (2x)"); zbytek zustane.
    pub(crate) fn translate(&self, text: &str) -> Option<Cow<'_, str>> {
        if !self.active {
            return None;
        }
        if let Some(whole) = self.en.get(text) {
            return Some(Cow::Borrowed(whole));
        }
        let cut = text.find(|c: char| c.is_ascii_digit() || c == '+' || c == '(')?;
        let head = text[..cut].trim_end();
        let translated = self.en.get(head)?;
        Some(Cow::Owned(format!("{translated}{}", &text[head.len()..])))
    }

    #[cfg(test)]
    pub(crate) fn for_test(pairs: &[(&str, &str)], active: bool) -> Self {
        Self {
            session: None,
            en: pairs
                .iter()
                .map(|&(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            active,
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Dictionary>()
        // Drzi VM, proto az po jeho tahu; pred jmeny nad hlavou, at se novy slovnik i zmena jazyka
        // projevi hned ve snimku, kdy prisly (jako `ui_honor::feed_pvp_name_strings`).
        .add_systems(
            Update,
            feed_dictionary
                .in_set(crate::ui_script::UiDrain)
                .before(crate::nameplates::drive_nameplates),
        );
}

/// Jazyk hry z CVaru kazdy snimek, slovnik z VM v prvnim snimku jeho sezeni. Tabulka se cte syrove
/// (zadny kod Lua se nespousti).
fn feed_dictionary(
    mut script: crate::ui_script::InTurn,
    cvars: Option<Res<crate::cvars::Cvars>>,
    mut dictionary: ResMut<Dictionary>,
) {
    let active = cvars
        .as_deref()
        .and_then(|c| c.get("hdLanguage"))
        .is_some_and(|v| v == "en");
    if dictionary.active != active {
        dictionary.active = active;
    }
    let Some(script) = script.turn() else {
        return;
    };
    if dictionary.session != Some(script.session()) {
        dictionary.en = read_table(script.lua(), "HeroDefense_LangEN");
        dictionary.session = Some(script.session());
        debug!("hd lang: slovnik {} polozek", dictionary.en.len());
    }
}

/// Globalni tabulka retezec -> retezec, prazdna, kdyz ve VM neni (menu pred nactenim addonu).
fn read_table(lua: &mlua::Lua, name: &str) -> HashMap<String, String> {
    let Ok(table) = lua.globals().raw_get::<mlua::Table>(name) else {
        return HashMap::new();
    };
    table
        .pairs::<String, String>()
        .filter_map(Result::ok)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAIRS: &[(&str, &str)] = &[
        ("Vyvolavac elit", "Elite Summoner"),
        ("Elita do pristi vlny", "Elite for the next wave"),
        ("Puskar", "Rifleman"),
    ];

    #[test]
    fn a_whole_name_is_looked_up_only_in_english() {
        let en = Dictionary::for_test(PAIRS, true);
        assert_eq!(en.translate("Vyvolavac elit").as_deref(), Some("Elite Summoner"));
        assert_eq!(
            en.translate("Elita do pristi vlny").as_deref(),
            Some("Elite for the next wave")
        );
        // Co ve slovniku neni (anglicka jmena nepratel, jmena hracu), zustava.
        assert_eq!(en.translate("Scourge Ghoul"), None);
        let cs = Dictionary::for_test(PAIRS, false);
        assert_eq!(cs.translate("Vyvolavac elit"), None);
    }

    #[test]
    fn a_suffix_after_the_name_is_kept() {
        let en = Dictionary::for_test(PAIRS, true);
        assert_eq!(en.translate("Puskar +2").as_deref(), Some("Rifleman +2"));
        assert_eq!(en.translate("Puskar (2x)").as_deref(), Some("Rifleman (2x)"));
        assert_eq!(en.translate("Neznamy +2"), None);
        assert_eq!(en.translate("+2"), None);
    }

    #[test]
    fn the_dictionary_is_read_raw_from_a_lua_table() {
        let lua = mlua::Lua::new();
        lua.load(r#"HeroDefense_LangEN = { ["Puskar"]="Rifleman", ["Hrad"]="Castle", [1]="cislo" }"#)
            .exec()
            .unwrap();
        let table = read_table(&lua, "HeroDefense_LangEN");
        assert_eq!(table.get("Puskar").map(String::as_str), Some("Rifleman"));
        assert_eq!(table.get("Hrad").map(String::as_str), Some("Castle"));
        assert!(read_table(&lua, "Neexistuje").is_empty());
    }
}
