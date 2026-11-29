//! Hero Defense: kouzla hrdinu z knizek (nazvy, popisy, cena, cas, dosah, hodnoty efektu, bit rodiny).
//!
//! VYGENEROVANO z `tools/data/spells.csv` modulu mod-hero-defense (`node tools/data/gen_spells.js` a pak
//! `node tools/prevod/gen_hero_spells.js`, ktery dosadi masku rodiny), rucne neupravovat.
//! Server ma stejna cisla v `core/sql/hero_defense/hero_defense_hero_spells.sql`.

use std::collections::HashMap;

use super::SpellDisplay;

fn set_effect(s: &mut SpellDisplay, i: usize, base_points: i32, die_sides: i32) {
    s.effect_base_points[i] = base_points;
    s.effect_die_sides[i] = die_sides;
    s.effect_base_dice[i] = 1;
}

fn set_radius(s: &mut SpellDisplay, radius_index: u32) {
    for r in s.effect_radius_index.iter_mut() {
        if *r > 0 {
            *r = radius_index;
        }
    }
}

pub(super) fn apply(spells: &mut HashMap<u32, SpellDisplay>) {
    // Heroic Strike (single)
    if let Some(s) = spells.get_mut(&78) {
        s.name = "Heroic Strike".to_string();
        s.rank = None;
        s.description = Some("Uder zbrani: {dmgw:8} poskozeni.".to_string());
        s.aura_description = Some("Uder zbrani: {dmgw:8} poskozeni.".to_string());
        s.power_type = 1;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 4;
        s.spell_family_flags = 0x100000040;
        s.mana_cost = 30;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 1000;
        s.category_recovery_ms = 0;
        s.category = 0;
        set_effect(s, 0, 7, 1);
        s.attributes = 327696;
    }
    // Rend (single)
    if let Some(s) = spells.get_mut(&772) {
        s.name = "Rend".to_string();
        s.rank = None;
        s.description = Some("Krvaceni: {dmg:4} poskozeni kazde 3 s po 15 s.".to_string());
        s.aura_description = Some("Krvaceni: {dmg:4} poskozeni kazde 3 s po 15 s.".to_string());
        s.power_type = 1;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 4;
        s.spell_family_flags = 0x200000020;
        s.mana_cost = 60;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 3000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 8;
        set_effect(s, 0, 3, 1);
    }
    // Mortal Strike (single)
    if let Some(s) = spells.get_mut(&12294) {
        s.name = "Mortal Strike".to_string();
        s.rank = None;
        s.description = Some("Silny uder zbrani: {dmgw:20} poskozeni.".to_string());
        s.aura_description = Some("Silny uder zbrani: {dmgw:20} poskozeni.".to_string());
        s.power_type = 1;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 4;
        s.spell_family_flags = 0x402000000;
        s.mana_cost = 120;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 6000;
        s.category_recovery_ms = 0;
        s.category = 0;
        set_effect(s, 1, 19, 1);
    }
    // Cleave (aoe)
    if let Some(s) = spells.get_mut(&845) {
        s.name = "Cleave".to_string();
        s.rank = None;
        s.description = Some("Uder zasahne az 3 nepratele pred tebou, kazdemu {dmgw:15} poskozeni.".to_string());
        s.aura_description = Some("Uder zasahne az 3 nepratele pred tebou, kazdemu {dmgw:15} poskozeni.".to_string());
        s.power_type = 1;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 4;
        s.spell_family_flags = 0x800400000;
        s.mana_cost = 80;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 3000;
        s.category_recovery_ms = 0;
        s.category = 0;
        set_effect(s, 0, 14, 1);
        s.attributes = 327696;
    }
    // Whirlwind (aoe)
    if let Some(s) = spells.get_mut(&1680) {
        s.name = "Whirlwind".to_string();
        s.rank = None;
        s.description = Some("Vir: zasahne vsechny nepratele do 8 yd, kazdemu {dmgw:20} poskozeni.".to_string());
        s.aura_description = Some("Vir: zasahne vsechny nepratele do 8 yd, kazdemu {dmgw:20} poskozeni.".to_string());
        s.power_type = 1;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 4;
        s.spell_family_flags = 0x1080000000;
        s.mana_cost = 150;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 8000;
        s.category_recovery_ms = 0;
        s.category = 0;
        set_radius(s, 14);
        set_effect(s, 0, 19, 1);
    }
    // Thunder Clap (aoe)
    if let Some(s) = spells.get_mut(&6343) {
        s.name = "Thunder Clap".to_string();
        s.rank = None;
        s.description = Some("Uder do zeme: {dmg:10} poskozeni vsem do 8 yd a zpomali je o 30 % na 4 s.".to_string());
        s.aura_description = Some("Uder do zeme: {dmg:10} poskozeni vsem do 8 yd a zpomali je o 30 % na 4 s.".to_string());
        s.power_type = 1;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 4;
        s.spell_family_flags = 0x2000000080;
        s.mana_cost = 100;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 6000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 35;
        set_radius(s, 14);
        set_effect(s, 0, 9, 1);
    }
    // Battle Shout (support)
    if let Some(s) = spells.get_mut(&6673) {
        s.name = "Battle Shout".to_string();
        s.rank = None;
        s.description = Some("Tve jednotky do 20 yd davaji o 15 % vic poskozeni po 20 s.".to_string());
        s.aura_description = Some("Tve jednotky do 20 yd davaji o 15 % vic poskozeni po 20 s.".to_string());
        s.power_type = 1;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 4;
        s.spell_family_flags = 0x4000010000;
        s.mana_cost = 100;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 20000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 18;
        set_radius(s, 9);
    }
    // Demoralizing Shout (support)
    if let Some(s) = spells.get_mut(&1160) {
        s.name = "Demoralizing Shout".to_string();
        s.rank = None;
        s.description = Some("Nepratele do 10 yd davaji o 20 % mene poskozeni po 15 s.".to_string());
        s.aura_description = Some("Nepratele do 10 yd davaji o 20 % mene poskozeni po 15 s.".to_string());
        s.power_type = 1;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 4;
        s.spell_family_flags = 0x8000020000;
        s.mana_cost = 100;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 15000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 8;
        set_radius(s, 13);
    }
    // Challenging Shout (support)
    if let Some(s) = spells.get_mut(&1161) {
        s.name = "Challenging Shout".to_string();
        s.rank = None;
        s.description = Some("Nepratele do 10 yd utoci 6 s jen na tebe (chrani jednotky).".to_string());
        s.aura_description = Some("Nepratele do 10 yd utoci 6 s jen na tebe (chrani jednotky).".to_string());
        s.power_type = 1;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 4;
        s.spell_family_flags = 0x10000080000;
        s.mana_cost = 0;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 20000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 32;
        set_radius(s, 13);
    }
    // Shield Wall (defense)
    if let Some(s) = spells.get_mut(&871) {
        s.name = "Shield Wall".to_string();
        s.rank = None;
        s.description = Some("Dostavas o 50 % mene poskozeni po 10 s.".to_string());
        s.aura_description = Some("Dostavas o 50 % mene poskozeni po 10 s.".to_string());
        s.power_type = 1;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 4;
        s.spell_family_flags = 0x20000002000;
        s.mana_cost = 0;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 30000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 1;
        set_effect(s, 0, -51, 1);
    }
    // Last Stand (defense)
    if let Some(s) = spells.get_mut(&12975) {
        s.name = "Last Stand".to_string();
        s.rank = None;
        s.description = Some("Okamzite ti vrati 30 % maximalniho zivota.".to_string());
        s.aura_description = Some("Okamzite ti vrati 30 % maximalniho zivota.".to_string());
        s.power_type = 1;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 4;
        s.spell_family_flags = 0x40000000000;
        s.mana_cost = 0;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 45000;
        s.category_recovery_ms = 0;
        s.category = 0;
    }
    // Retaliation (defense)
    if let Some(s) = spells.get_mut(&20230) {
        s.name = "Retaliation".to_string();
        s.rank = None;
        s.description = Some("Po 10 s vracis uder kazdemu, kdo te zasahne nablizko.".to_string());
        s.aura_description = Some("Po 10 s vracis uder kazdemu, kdo te zasahne nablizko.".to_string());
        s.power_type = 1;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 4;
        s.spell_family_flags = 0x80000000000;
        s.mana_cost = 0;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 30000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 1;
    }
    // Arcane Shot (single)
    if let Some(s) = spells.get_mut(&3044) {
        s.name = "Arcane Shot".to_string();
        s.rank = None;
        s.description = Some("Rychla arkanni strela: poskozeni zbrane ({zbran}) + 7 arkanniho poskozeni navic.".to_string());
        s.aura_description = Some("Rychla arkanni strela: poskozeni zbrane ({zbran}) + 7 arkanniho poskozeni navic.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 9;
        s.spell_family_flags = 0x100000800;
        s.mana_cost = 3;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 1000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 35;
        set_effect(s, 0, 6, 1);
        s.effects[0] = 121;
    }
    // Serpent Sting (single)
    if let Some(s) = spells.get_mut(&1978) {
        s.name = "Serpent Sting".to_string();
        s.rank = None;
        s.description = Some("Jed: 4 poskozeni kazde 3 s po 15 s. Sili s DPS zbrane ({dps}).".to_string());
        s.aura_description = Some("Jed: 4 poskozeni kazde 3 s po 15 s. Sili s DPS zbrane ({dps}).".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 9;
        s.spell_family_flags = 0x200004000;
        s.mana_cost = 6;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 3000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 35;
        s.duration_index = 8;
        set_effect(s, 0, 3, 1);
    }
    // Aimed Shot (single)
    if let Some(s) = spells.get_mut(&19434) {
        s.name = "Aimed Shot".to_string();
        s.rank = None;
        s.description = Some("Mirena strela: poskozeni zbrane ({zbran}) + 155 poskozeni navic.".to_string());
        s.aura_description = Some("Mirena strela: poskozeni zbrane ({zbran}) + 155 poskozeni navic.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 9;
        s.spell_family_flags = 0x400020000;
        s.mana_cost = 15;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 8000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 35;
        set_effect(s, 0, 154, 1);
    }
    // Multi-Shot (aoe)
    if let Some(s) = spells.get_mut(&2643) {
        s.name = "Multi-Shot".to_string();
        s.rank = None;
        s.description = Some("Strela zasahne 3 nepratele, kazdemu poskozeni zbrane ({zbran}) + 25 poskozeni navic.".to_string());
        s.aura_description = Some("Strela zasahne 3 nepratele, kazdemu poskozeni zbrane ({zbran}) + 25 poskozeni navic.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 9;
        s.spell_family_flags = 0x800001000;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 4000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 35;
        set_effect(s, 0, 24, 1);
    }
    // Volley (aoe)
    if let Some(s) = spells.get_mut(&1510) {
        s.name = "Volley".to_string();
        s.rank = None;
        s.description = Some("Dest sipu na zem: 10 poskozeni kazdou sekundu vsem do 8 yd po 4 s. Sili s DPS zbrane ({dps}). Hrdina muze dal bojovat.".to_string());
        s.aura_description = Some("Dest sipu na zem: 10 poskozeni kazdou sekundu vsem do 8 yd po 4 s. Sili s DPS zbrane ({dps}). Hrdina muze dal bojovat.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 9;
        s.spell_family_flags = 0x1000002000;
        s.mana_cost = 20;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 10000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 35;
        s.duration_index = 35;
        set_radius(s, 14);
        set_effect(s, 0, 9, 1);
        s.attributes_ex = 268435456;
        s.channel_interrupt_flags = 0;
    }
    // Explosive Trap (aoe)
    if let Some(s) = spells.get_mut(&13813) {
        s.name = "Explosive Trap".to_string();
        s.rank = None;
        s.description = Some("Vybusna past pod nejblizsiho nepritele do 30 yd: vybuch za 24 az 32 ohniveho poskozeni vsem do 6 yd a horici zem na 6 s, ktera kazdou sekundu pali za 6 (20 % vybuchu). Sili se silou utoku z predmetu, DPS zbrane ji nesili.".to_string());
        s.aura_description = Some("Vybusna past pod nejblizsiho nepritele do 30 yd: vybuch za 24 az 32 ohniveho poskozeni vsem do 6 yd a horici zem na 6 s, ktera kazdou sekundu pali za 6 (20 % vybuchu). Sili se silou utoku z predmetu, DPS zbrane ji nesili.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 9;
        s.spell_family_flags = 0x2000000080;
        s.mana_cost = 12;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 15000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 4;
        s.effects[0] = 3;
        s.effect_implicit_target_a[0] = 1;
        s.attributes = 65536;
    }
    // Explosive Trap: ucinek (13812)
    if let Some(s) = spells.get_mut(&13812) {
        s.spell_family = 9;
        s.spell_family_flags = 0x2000000004;
        s.effect_dice_per_level = [0; 3];
        s.duration_index = 32;
        set_radius(s, 29);
        set_effect(s, 0, 23, 9);
        set_effect(s, 1, 5, 1);
        s.effect_implicit_target_a[0] = 16;
    }
    // Frost Trap (aoe)
    if let Some(s) = spells.get_mut(&13809) {
        s.name = "Frost Trap".to_string();
        s.rank = None;
        s.description = Some("Mraziva past pod nejblizsiho nepritele do 30 yd: zamrzla zem 10 yd na 30 s, kdo v ni je, zpomali se o 60 %.".to_string());
        s.aura_description = Some("Mraziva past pod nejblizsiho nepritele do 30 yd: zamrzla zem 10 yd na 30 s, kdo v ni je, zpomali se o 60 %.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 9;
        s.spell_family_flags = 0x4000000080;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 15000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 4;
        s.effects[0] = 3;
        s.effect_implicit_target_a[0] = 1;
        s.attributes = 65536;
    }
    // Frost Trap: ucinek (13810)
    if let Some(s) = spells.get_mut(&13810) {
        s.spell_family = 9;
        s.spell_family_flags = 0x4000000010;
        s.effect_dice_per_level = [0; 3];
        s.duration_index = 9;
        set_radius(s, 13);
        s.effect_apply_aura[0] = 4;
        s.effects[1] = 0;
        s.effect_apply_aura[1] = 0;
    }
    // Hunter's Mark (support)
    if let Some(s) = spells.get_mut(&1130) {
        s.name = "Hunter's Mark".to_string();
        s.rank = None;
        s.description = Some("Oznaceny nepritel dostava o 20 % vic poskozeni od vseho (hrdinove i jednotky) po 20 s.".to_string());
        s.aura_description = Some("Oznaceny nepritel dostava o 20 % vic poskozeni od vseho (hrdinove i jednotky) po 20 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 9;
        s.spell_family_flags = 0x8000000400;
        s.mana_cost = 6;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 5000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 35;
        s.duration_index = 18;
    }
    // Trueshot Aura (support)
    if let Some(s) = spells.get_mut(&19506) {
        s.name = "Trueshot Aura".to_string();
        s.rank = None;
        s.description = Some("Tve jednotky do 25 yd davaji o 10 % vic poskozeni po 30 s.".to_string());
        s.aura_description = Some("Tve jednotky do 25 yd davaji o 10 % vic poskozeni po 30 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 9;
        s.spell_family_flags = 0x10000000000;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 30000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 9;
        set_radius(s, 20);
    }
    // Rychle utoky (support)
    if let Some(s) = spells.get_mut(&3045) {
        s.name = "Rychle utoky".to_string();
        s.rank = None;
        s.description = Some("Na 5 s maji schopnosti, ktere v te dobe pouzijes, o 40 % kratsi cooldown (vylepseni Sila zkracuje vic, cooldown celkem nejvys o 80 %).".to_string());
        s.aura_description = Some("Na 5 s maji schopnosti, ktere v te dobe pouzijes, o 40 % kratsi cooldown (vylepseni Sila zkracuje vic, cooldown celkem nejvys o 80 %).".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 9;
        s.spell_family_flags = 0x20000000020;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 20000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 28;
        set_effect(s, 1, -41, 1);
        s.effects[0] = 0;
        s.effect_apply_aura[0] = 0;
        s.effects[1] = 6;
        s.effect_apply_aura[1] = 108;
        s.effect_implicit_target_a[1] = 1;
    }
    // Aspect of the Eagle (support)
    if let Some(s) = spells.get_mut(&13165) {
        s.name = "Aspect of the Eagle".to_string();
        s.rank = None;
        s.description = Some("Aspekt orla: kriticky zasah vsech tvych schopnosti +10 %. Trva, dokud nepadnes.".to_string());
        s.aura_description = Some("Aspekt orla: kriticky zasah vsech tvych schopnosti +10 %. Trva, dokud nepadnes.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 9;
        s.spell_family_flags = 0x40000100000;
        s.mana_cost = 6;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 10000;
        s.category_recovery_ms = 0;
        s.category = 0;
        set_effect(s, 0, 9, 1);
        s.effect_apply_aura[0] = 4;
        s.effects[1] = 0;
        s.effect_apply_aura[1] = 0;
    }
    // Jedova strela (single)
    if let Some(s) = spells.get_mut(&3043) {
        s.name = "Jedova strela".to_string();
        s.rank = None;
        s.description = Some("Strela spotrebuje tvuj Serpent Sting na cili a hned da poskozeni vsech jeho zbylych tiku + 10 jedoveho poskozeni navic. Kdyz cil Serpent Sting nema, strela nic neudela.".to_string());
        s.aura_description = Some("Strela spotrebuje tvuj Serpent Sting na cili a hned da poskozeni vsech jeho zbylych tiku + 10 jedoveho poskozeni navic. Kdyz cil Serpent Sting nema, strela nic neudela.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 9;
        s.spell_family_flags = 0x80000008000;
        s.mana_cost = 8;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 6000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 35;
        set_effect(s, 0, 9, 1);
        s.effects[0] = 3;
        s.effect_apply_aura[0] = 0;
        s.mechanic = 0;
        s.effect_mechanic[0] = 0;
    }
    // Fireball (single)
    if let Some(s) = spells.get_mut(&133) {
        s.name = "Fireball".to_string();
        s.rank = None;
        s.description = Some("Ohniva koule za {dmg:10-14} poskozeni.".to_string());
        s.aura_description = Some("Ohniva koule za {dmg:10-14} poskozeni.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 3;
        s.spell_family_flags = 0x140000001;
        s.mana_cost = 3;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 1000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 35;
        set_effect(s, 0, 9, 5);
    }
    // Frostbolt (single)
    if let Some(s) = spells.get_mut(&116) {
        s.name = "Frostbolt".to_string();
        s.rank = None;
        s.description = Some("Ledova strela za {dmg:8-11} poskozeni, zpomali nepritele o 40 % na 4 s.".to_string());
        s.aura_description = Some("Ledova strela za {dmg:8-11} poskozeni, zpomali nepritele o 40 % na 4 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 3;
        s.spell_family_flags = 0x240180020;
        s.mana_cost = 3;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 1000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 35;
        set_effect(s, 1, 7, 4);
        s.effect_apply_aura[0] = 4;
    }
    // Pyroblast (single)
    if let Some(s) = spells.get_mut(&11366) {
        s.name = "Pyroblast".to_string();
        s.rank = None;
        s.description = Some("Obri ohniva koule za {dmg:70-85} poskozeni.".to_string());
        s.aura_description = Some("Obri ohniva koule za {dmg:70-85} poskozeni.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 3;
        s.spell_family_flags = 0x440400000;
        s.mana_cost = 15;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 8000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 35;
        set_effect(s, 0, 69, 16);
    }
    // Arcane Explosion (aoe)
    if let Some(s) = spells.get_mut(&1449) {
        s.name = "Arcane Explosion".to_string();
        s.rank = None;
        s.description = Some("Vybuch arkanni sily: {dmg:14-16} poskozeni vsem do 10 yd.".to_string());
        s.aura_description = Some("Vybuch arkanni sily: {dmg:14-16} poskozeni vsem do 10 yd.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 3;
        s.spell_family_flags = 0x800041000;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 3000;
        s.category_recovery_ms = 0;
        s.category = 0;
        set_radius(s, 13);
        set_effect(s, 0, 13, 3);
    }
    // Blizzard (aoe)
    if let Some(s) = spells.get_mut(&10) {
        s.name = "Blizzard".to_string();
        s.rank = None;
        s.description = Some("Ledova boure na zem: {dmg:13-14} poskozeni kazdou sekundu vsem do 8 yd po 6 s. Hrdina muze dal bojovat.".to_string());
        s.aura_description = Some("Ledova boure na zem: {dmg:13-14} poskozeni kazdou sekundu vsem do 8 yd po 6 s. Hrdina muze dal bojovat.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 3;
        s.spell_family_flags = 0x1000080080;
        s.mana_cost = 25;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 6000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 4;
        s.duration_index = 32;
        set_radius(s, 14);
        set_effect(s, 0, 12, 2);
        s.attributes_ex = 268435592;
        s.channel_interrupt_flags = 0;
    }
    // Flamestrike (aoe)
    if let Some(s) = spells.get_mut(&2120) {
        s.name = "Flamestrike".to_string();
        s.rank = None;
        s.description = Some("Ohen na zem: {dmg:15-20} poskozeni vsem do 8 yd a pak {dmg:3} za kazde 2 s po 8 s.".to_string());
        s.aura_description = Some("Ohen na zem: {dmg:15-20} poskozeni vsem do 8 yd a pak {dmg:3} za kazde 2 s po 8 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 3;
        s.spell_family_flags = 0x2040000004;
        s.mana_cost = 15;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 8000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 4;
        s.duration_index = 31;
        set_radius(s, 14);
        set_effect(s, 0, 14, 6);
        set_effect(s, 1, 2, 1);
    }
    // Arcane Brilliance (support)
    if let Some(s) = spells.get_mut(&23028) {
        s.name = "Arcane Brilliance".to_string();
        s.rank = None;
        s.description = Some("Tve jednotky do 20 yd davaji o 15 % vic poskozeni po 20 s.".to_string());
        s.aura_description = Some("Tve jednotky do 20 yd davaji o 15 % vic poskozeni po 20 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 3;
        s.spell_family_flags = 0x4000000400;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 20000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 18;
        set_radius(s, 9);
    }
    // Dampen Magic (support)
    if let Some(s) = spells.get_mut(&604) {
        s.name = "Dampen Magic".to_string();
        s.rank = None;
        s.description = Some("Tve jednotky do 20 yd dostavaji o 20 % mene poskozeni po 20 s.".to_string());
        s.aura_description = Some("Tve jednotky do 20 yd dostavaji o 20 % mene poskozeni po 20 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 3;
        s.spell_family_flags = 0x8000002000;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 20000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 18;
        set_radius(s, 9);
        s.effect_implicit_target_a[0] = 1;
        s.effect_implicit_target_a[1] = 1;
    }
    // Evocation (support)
    if let Some(s) = spells.get_mut(&12051) {
        s.name = "Evocation".to_string();
        s.rank = None;
        s.description = Some("Obnovi 15 % many kazde 2 s po 8 s. Okamzite, hrdina muze dal bojovat.".to_string());
        s.aura_description = Some("Obnovi 15 % many kazde 2 s po 8 s. Okamzite, hrdina muze dal bojovat.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 3;
        s.spell_family_flags = 0x10004000000;
        s.mana_cost = 0;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 60000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 31;
        s.attributes_ex = 0;
        s.channel_interrupt_flags = 0;
    }
    // Ice Barrier (defense)
    if let Some(s) = spells.get_mut(&11426) {
        s.name = "Ice Barrier".to_string();
        s.rank = None;
        s.description = Some("Ledovy stit pohlti 200 poskozeni. Vydrzi 30 s.".to_string());
        s.aura_description = Some("Ledovy stit pohlti 200 poskozeni. Vydrzi 30 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 3;
        s.spell_family_flags = 0x20000080000;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 20000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 9;
        set_effect(s, 0, 199, 1);
    }
    // Mana Shield (defense)
    if let Some(s) = spells.get_mut(&1463) {
        s.name = "Mana Shield".to_string();
        s.rank = None;
        s.description = Some("Stit z many pohlti 150 poskozeni. Vydrzi 30 s.".to_string());
        s.aura_description = Some("Stit z many pohlti 150 poskozeni. Vydrzi 30 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 3;
        s.spell_family_flags = 0x40000008000;
        s.mana_cost = 8;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 10000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 9;
        set_effect(s, 0, 149, 1);
    }
    // Frost Nova (defense)
    if let Some(s) = spells.get_mut(&122) {
        s.name = "Frost Nova".to_string();
        s.rank = None;
        s.description = Some("Zmrazi nepratele do 10 yd na miste na 4 s a da jim {dmg:8-10} poskozeni.".to_string());
        s.aura_description = Some("Zmrazi nepratele do 10 yd na miste na 4 s a da jim {dmg:8-10} poskozeni.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 3;
        s.spell_family_flags = 0x80000080040;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 15000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 35;
        set_radius(s, 13);
        set_effect(s, 0, 7, 3);
        s.aura_interrupt_flags = 0;
    }
    // Corruption (single)
    if let Some(s) = spells.get_mut(&172) {
        s.name = "Corruption".to_string();
        s.rank = None;
        s.description = Some("Okamzite: {dmg:12} poskozeni kazde 3 s po 24 s (celkem {dmg:96}), bez uvodniho zasahu.".to_string());
        s.aura_description = Some("Okamzite: {dmg:12} poskozeni kazde 3 s po 24 s (celkem {dmg:96}), bez uvodniho zasahu.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 5;
        s.spell_family_flags = 0x100000002;
        s.mana_cost = 5;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 3000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 4;
        s.duration_index = 106;
        set_effect(s, 0, 11, 1);
    }
    // Shadow Bolt (single)
    if let Some(s) = spells.get_mut(&686) {
        s.name = "Shadow Bolt".to_string();
        s.rank = None;
        s.description = Some("Stinova strela za {dmg:15-19} poskozeni.".to_string());
        s.aura_description = Some("Stinova strela za {dmg:15-19} poskozeni.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 5;
        s.spell_family_flags = 0x200000001;
        s.mana_cost = 3;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 1000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 4;
        set_effect(s, 0, 14, 5);
    }
    // Immolate (single)
    if let Some(s) = spells.get_mut(&348) {
        s.name = "Immolate".to_string();
        s.rank = None;
        s.description = Some("Ohen: {dmg:8-10} poskozeni a pak {dmg:3} kazde 3 s po 15 s.".to_string());
        s.aura_description = Some("Ohen: {dmg:8-10} poskozeni a pak {dmg:3} kazde 3 s po 15 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 5;
        s.spell_family_flags = 0x400000004;
        s.mana_cost = 6;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 3000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 4;
        s.duration_index = 8;
        set_effect(s, 0, 2, 1);
        set_effect(s, 1, 7, 3);
    }
    // Rain of Fire (aoe)
    if let Some(s) = spells.get_mut(&5740) {
        s.name = "Rain of Fire".to_string();
        s.rank = None;
        s.description = Some("Ohnivy dest na zem: {dmg:13} poskozeni kazde 2 s vsem do 8 yd po 6 s. Hrdina muze dal bojovat.".to_string());
        s.aura_description = Some("Ohnivy dest na zem: {dmg:13} poskozeni kazde 2 s vsem do 8 yd po 6 s. Hrdina muze dal bojovat.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 5;
        s.spell_family_flags = 0x800000020;
        s.mana_cost = 20;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 6000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 4;
        s.duration_index = 32;
        set_radius(s, 14);
        set_effect(s, 0, 12, 1);
        s.attributes_ex = 268435592;
        s.channel_interrupt_flags = 0;
    }
    // Epidemic (aoe)
    if let Some(s) = spells.get_mut(&6789) {
        s.name = "Epidemic".to_string();
        s.rank = None;
        s.description = Some("{dmg:15-20} poskozeni a tve DoTy a kletby z cile preskoci na az 6 nepratel do 10 yd.".to_string());
        s.aura_description = Some("{dmg:15-20} poskozeni a tve DoTy a kletby z cile preskoci na az 6 nepratel do 10 yd.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 5;
        s.spell_family_flags = 0x1000080000;
        s.mana_cost = 15;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 10000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 4;
        set_effect(s, 0, 14, 6);
        s.effects[0] = 2;
        s.effect_apply_aura[0] = 0;
        s.effects[1] = 0;
        s.effect_apply_aura[1] = 0;
        s.effect_implicit_target_a[1] = 0;
        s.mechanic = 0;
        s.effect_mechanic[0] = 0;
        s.effect_mechanic[1] = 0;
    }
    // Curse of Weakness (support)
    if let Some(s) = spells.get_mut(&702) {
        s.name = "Curse of Weakness".to_string();
        s.rank = None;
        s.description = Some("Kletba: nepritel dava o 25 % mene poskozeni a u hradu ubere o 50 % mene. Trva 20 s.".to_string());
        s.aura_description = Some("Kletba: nepritel dava o 25 % mene poskozeni a u hradu ubere o 50 % mene. Trva 20 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 5;
        s.spell_family_flags = 0x2000008000;
        s.mana_cost = 6;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 5000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 4;
        s.duration_index = 18;
    }
    // Curse of the Elements (support)
    if let Some(s) = spells.get_mut(&1490) {
        s.name = "Curse of the Elements".to_string();
        s.rank = None;
        s.description = Some("Kletba: nepritel dostava o 15 % vic poskozeni od vseho po 20 s.".to_string());
        s.aura_description = Some("Kletba: nepritel dostava o 15 % vic poskozeni od vseho po 20 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 5;
        s.spell_family_flags = 0x4080000000;
        s.mana_cost = 6;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 5000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 4;
        s.duration_index = 18;
        s.effect_apply_aura[0] = 4;
        s.effect_apply_aura[1] = 4;
    }
    // Blood Pact (support)
    if let Some(s) = spells.get_mut(&6307) {
        s.name = "Blood Pact".to_string();
        s.rank = None;
        s.description = Some("Tve jednotky do 20 yd dostavaji o 20 % mene poskozeni po 20 s.".to_string());
        s.aura_description = Some("Tve jednotky do 20 yd dostavaji o 20 % mene poskozeni po 20 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 5;
        s.spell_family_flags = 0x8000800000;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 20000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 18;
        set_radius(s, 9);
    }
    // Demon Skin (defense)
    if let Some(s) = spells.get_mut(&687) {
        s.name = "Demon Skin".to_string();
        s.rank = None;
        s.description = Some("Brneni +40 a obnova 3 zivota kazde 5 s po 30 s.".to_string());
        s.aura_description = Some("Brneni +40 a obnova 3 zivota kazde 5 s po 30 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 5;
        s.spell_family_flags = 0x10000000000;
        s.mana_cost = 8;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 30000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 9;
        set_effect(s, 0, 39, 1);
        set_effect(s, 1, 2, 1);
    }
    // Shadow Ward (defense)
    if let Some(s) = spells.get_mut(&6229) {
        s.name = "Shadow Ward".to_string();
        s.rank = None;
        s.description = Some("Stit pohlti 200 poskozeni. Vydrzi 30 s.".to_string());
        s.aura_description = Some("Stit pohlti 200 poskozeni. Vydrzi 30 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 5;
        s.spell_family_flags = 0x20000000000;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 20000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 9;
        set_effect(s, 0, 199, 1);
    }
    // Drain Life (defense)
    if let Some(s) = spells.get_mut(&689) {
        s.name = "Drain Life".to_string();
        s.rank = None;
        s.description = Some("Vysava {dmg:5} zivota kazdou sekundu po 5 s a leci te o ne. Hrdina muze dal bojovat.".to_string());
        s.aura_description = Some("Vysava {dmg:5} zivota kazdou sekundu po 5 s a leci te o ne. Hrdina muze dal bojovat.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 5;
        s.spell_family_flags = 0x40000000008;
        s.mana_cost = 6;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 5000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 4;
        s.duration_index = 28;
        set_effect(s, 0, 4, 1);
        s.attributes_ex = 16384;
        s.channel_interrupt_flags = 0;
    }
    // Quick Strike (single)
    if let Some(s) = spells.get_mut(&17364) {
        s.name = "Quick Strike".to_string();
        s.rank = None;
        s.description = Some("Dva udery sekerami: hlavni rukou do cile za {dmgw:8} poskozeni a vedlejsi rukou do nejblizsiho dalsiho nepritele na dosah (50 % poskozeni te sekery + 8). Kdyz tam dalsi nepritel neni, jdou oba udery do cile. Kazdy uder spousti ocarovani seker. Cooldown zkracuje jen rychlost utoku (Flurry, Windfury Totem, Bloodlust). Jen se sekerou do jedne ruky v hlavni ruce.".to_string());
        s.aura_description = Some("Dva udery sekerami: hlavni rukou do cile za {dmgw:8} poskozeni a vedlejsi rukou do nejblizsiho dalsiho nepritele na dosah (50 % poskozeni te sekery + 8). Kdyz tam dalsi nepritel neni, jdou oba udery do cile. Kazdy uder spousti ocarovani seker. Cooldown zkracuje jen rychlost utoku (Flurry, Windfury Totem, Bloodlust). Jen se sekerou do jedne ruky v hlavni ruce.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 11;
        s.spell_family_flags = 0x100000000;
        s.mana_cost = 3;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 1000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 2;
        set_effect(s, 0, 7, 1);
        s.effects[1] = 0;
        s.effect_apply_aura[1] = 0;
        s.equipped_item_class = 2;
        s.equipped_item_subclass_mask = 1;
    }
    // Fiery Weapon (support)
    if let Some(s) = spells.get_mut(&8024) {
        s.name = "Fiery Weapon".to_string();
        s.rank = None;
        s.description = Some("Ocaruje obe tve sekery ohnem. Ocarovat jde jen sekery do jedne ruky, hul ne. Kazdy uder Quick Strike da 5 ohniveho poskozeni navic a zapali nepritele: 15 % zasahu behem 5 s. S Windfury Weapon se scita: sekery maji obe ocarovani naraz.".to_string());
        s.aura_description = Some("Ocaruje obe tve sekery ohnem. Ocarovat jde jen sekery do jedne ruky, hul ne. Kazdy uder Quick Strike da 5 ohniveho poskozeni navic a zapali nepritele: 15 % zasahu behem 5 s. S Windfury Weapon se scita: sekery maji obe ocarovani naraz.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 11;
        s.spell_family_flags = 0x200000000;
        s.mana_cost = 5;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 10000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 5;
        set_effect(s, 0, 4, 1);
        s.effects[0] = 6;
        s.effect_apply_aura[0] = 4;
        s.effect_implicit_target_a[0] = 1;
        s.attributes = 327680;
        s.equipped_item_class = 2;
        s.equipped_item_subclass_mask = 1;
    }
    // Windfury Weapon (aoe)
    if let Some(s) = spells.get_mut(&8232) {
        s.name = "Windfury Weapon".to_string();
        s.rank = None;
        s.description = Some("Ocaruje obe tve sekery vetrem. Ocarovat jde jen sekery do jedne ruky, hul ne. Kazdy uder Quick Strike ma 16 % sanci na vir: az 5 nepratel do 5 yd dostane poskozeni uderu + 10. S Fiery Weapon se scita: sekery maji obe ocarovani naraz.".to_string());
        s.aura_description = Some("Ocaruje obe tve sekery vetrem. Ocarovat jde jen sekery do jedne ruky, hul ne. Kazdy uder Quick Strike ma 16 % sanci na vir: az 5 nepratel do 5 yd dostane poskozeni uderu + 10. S Fiery Weapon se scita: sekery maji obe ocarovani naraz.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 11;
        s.spell_family_flags = 0x400000000;
        s.mana_cost = 5;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 10000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 5;
        set_radius(s, 8);
        set_effect(s, 0, 9, 1);
        s.effects[0] = 6;
        s.effect_apply_aura[0] = 4;
        s.effect_implicit_target_a[0] = 1;
        s.attributes = 327680;
        s.equipped_item_class = 2;
        s.equipped_item_subclass_mask = 1;
    }
    // Ice Shock (single)
    if let Some(s) = spells.get_mut(&8056) {
        s.name = "Ice Shock".to_string();
        s.rank = None;
        s.description = Some("Ledovy sok za {dmg:28-34} poskozeni, zpomali pohyb nepritele o 30 % na 3 s.".to_string());
        s.aura_description = Some("Ledovy sok za {dmg:28-34} poskozeni, zpomali pohyb nepritele o 30 % na 3 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 11;
        s.spell_family_flags = 0x880000000;
        s.mana_cost = 8;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 4000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 3;
        s.duration_index = 27;
        set_effect(s, 1, 27, 7);
        s.effect_apply_aura[0] = 4;
    }
    // Earth Shock (single)
    if let Some(s) = spells.get_mut(&8042) {
        s.name = "Earth Shock".to_string();
        s.rank = None;
        s.description = Some("Zemni sok za {dmg:32-38} poskozeni, nepritel utoci o 30 % pomaleji 3 s.".to_string());
        s.aura_description = Some("Zemni sok za {dmg:32-38} poskozeni, nepritel utoci o 30 % pomaleji 3 s.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 11;
        s.spell_family_flags = 0x1000100000;
        s.mana_cost = 8;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 4000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.range_index = 3;
        s.duration_index = 27;
        set_effect(s, 0, 31, 7);
        s.effects[1] = 6;
        s.effect_apply_aura[1] = 4;
        s.effect_implicit_target_a[1] = 6;
    }
    // Healing Wave (support)
    if let Some(s) = spells.get_mut(&331) {
        s.name = "Healing Wave".to_string();
        s.rank = None;
        s.description = Some("Vlna leceni vyleci 3 nejvic zranene jednotky nebo hrdiny do 30 yd, kazdemu 50 zivotu. Sili se silou kouzel a s levelem.".to_string());
        s.aura_description = Some("Vlna leceni vyleci 3 nejvic zranene jednotky nebo hrdiny do 30 yd, kazdemu 50 zivotu. Sili se silou kouzel a s levelem.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 11;
        s.spell_family_flags = 0x2000000040;
        s.mana_cost = 8;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 5000;
        s.category_recovery_ms = 0;
        s.category = 0;
        set_radius(s, 10);
        set_effect(s, 0, 49, 1);
        s.effects[0] = 3;
        s.effect_implicit_target_a[0] = 1;
    }
    // Totem of Power (support)
    if let Some(s) = spells.get_mut(&8075) {
        s.name = "Totem of Power".to_string();
        s.rank = None;
        s.description = Some("Totem vedle tebe stoji 30 s: tve jednotky a hrdinove do 20 yd davaji o 15 % vic poskozeni.".to_string());
        s.aura_description = Some("Totem vedle tebe stoji 30 s: tve jednotky a hrdinove do 20 yd davaji o 15 % vic poskozeni.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 11;
        s.spell_family_flags = 0x4020000000;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 30000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 9;
        set_radius(s, 9);
        set_effect(s, 0, 14, 1);
        s.effects[0] = 3;
        s.effect_implicit_target_a[0] = 1;
    }
    // Windfury Totem (support)
    if let Some(s) = spells.get_mut(&8512) {
        s.name = "Windfury Totem".to_string();
        s.rank = None;
        s.description = Some("Totem vedle tebe stoji 30 s: tve jednotky a hrdinove do 20 yd utoci o 15 % rychleji a maji o 15 % kratsi cooldown schopnosti.".to_string());
        s.aura_description = Some("Totem vedle tebe stoji 30 s: tve jednotky a hrdinove do 20 yd utoci o 15 % rychleji a maji o 15 % kratsi cooldown schopnosti.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 11;
        s.spell_family_flags = 0x8020000000;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 30000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 9;
        set_radius(s, 9);
        set_effect(s, 0, 14, 1);
        s.effects[0] = 3;
        s.effect_implicit_target_a[0] = 1;
    }
    // Lightning Shield (defense)
    if let Some(s) = spells.get_mut(&324) {
        s.name = "Lightning Shield".to_string();
        s.rank = None;
        s.description = Some("Stit z blesku na 15 s pro jednotku nebo hrdinu, na ktereho utoci nejvic nepratel (do 30 yd). Kdyz na nikoho nikdo neutoci, dostane ho tva jednotka s nejvic zivoty. V boss kole ho dostane spoluhrac s nejvic zivoty. Kazdy utok na nej vrati utocnikovi 25 poskozeni, nejvys jednou za sekundu. Sili se silou kouzel.".to_string());
        s.aura_description = Some("Stit z blesku na 15 s pro jednotku nebo hrdinu, na ktereho utoci nejvic nepratel (do 30 yd). Kdyz na nikoho nikdo neutoci, dostane ho tva jednotka s nejvic zivoty. V boss kole ho dostane spoluhrac s nejvic zivoty. Kazdy utok na nej vrati utocnikovi 25 poskozeni, nejvys jednou za sekundu. Sili se silou kouzel.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 11;
        s.spell_family_flags = 0x10000000400;
        s.mana_cost = 8;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 10000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 8;
        set_radius(s, 10);
        set_effect(s, 0, 24, 1);
        s.effects[0] = 3;
        s.effect_apply_aura[0] = 0;
    }
    // Earth Shield (defense)
    if let Some(s) = spells.get_mut(&8017) {
        s.name = "Earth Shield".to_string();
        s.rank = None;
        s.description = Some("Stit ze zeme na 15 s pro jednotku nebo hrdinu, na ktereho utoci nejvic nepratel (do 30 yd). Kdyz na nikoho nikdo neutoci, dostane ho tva jednotka s nejvic zivoty. V boss kole ho dostane spoluhrac s nejvic zivoty. Pohlti 100 poskozeni. Sili se silou kouzel a s levelem.".to_string());
        s.aura_description = Some("Stit ze zeme na 15 s pro jednotku nebo hrdinu, na ktereho utoci nejvic nepratel (do 30 yd). Kdyz na nikoho nikdo neutoci, dostane ho tva jednotka s nejvic zivoty. V boss kole ho dostane spoluhrac s nejvic zivoty. Pohlti 100 poskozeni. Sili se silou kouzel a s levelem.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 11;
        s.spell_family_flags = 0x20000000000;
        s.mana_cost = 8;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 10000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 8;
        set_radius(s, 10);
        set_effect(s, 0, 99, 1);
        s.effects[0] = 3;
        s.effect_implicit_target_a[0] = 1;
        s.attributes = 327680;
    }
    // Bloodlust (support)
    if let Some(s) = spells.get_mut(&21049) {
        s.name = "Bloodlust".to_string();
        s.rank = None;
        s.description = Some("Na 10 s zrychli tvou nejsilnejsi jednotku do 30 yd (bez jednotek nejblizsiho spoluhrace, jinak tebe): utoci o 30 % rychleji a ma o 30 % kratsi cooldown schopnosti.".to_string());
        s.aura_description = Some("Na 10 s zrychli tvou nejsilnejsi jednotku do 30 yd (bez jednotek nejblizsiho spoluhrace, jinak tebe): utoci o 30 % rychleji a ma o 30 % kratsi cooldown schopnosti.".to_string());
        s.power_type = 0;
        s.stances = 0;
        s.stances_not = 0;
        s.base_level = 1;
        s.spell_level = 1;
        s.max_level = 0;
        s.effect_dice_per_level = [0; 3];
        s.reagents = [(0, 0); 8];
        s.totems = [0; 2];
        s.totem_categories = [0; 2];
        s.equipped_item_class = -1;
        s.equipped_item_subclass_mask = 0;
        s.equipped_item_inventory_type_mask = 0;
        s.spell_family = 11;
        s.spell_family_flags = 0x40000000000;
        s.mana_cost = 10;
        s.casting_time_index = 1;
        s.start_recovery_category = 0;
        s.start_recovery_ms = 0;
        s.recovery_ms = 20000;
        s.category_recovery_ms = 0;
        s.category = 0;
        s.duration_index = 1;
        set_radius(s, 10);
        set_effect(s, 0, 29, 1);
        s.effects[0] = 3;
        s.effect_apply_aura[0] = 0;
        s.effect_implicit_target_a[0] = 1;
    }
    if let Some(s) = spells.get_mut(&23605) {
        s.effect_apply_aura[0] = 4;
    }
    if let Some(s) = spells.get_mut(&325) {
        s.effect_apply_aura[0] = 4;
    }
    if let Some(s) = spells.get_mut(&17) {
        s.effect_apply_aura[0] = 4;
        s.effect_implicit_target_a[0] = 1;
    }
}
