use jx2_render::NpcResRegistry;
use jx2_world::{EntityEquipment, WorldEntity};

/// Gives the equipment the former default dual-saber loadout (`单刀1c`, both hands).
#[allow(dead_code)]
pub fn arm_equipment_with_dual_sabers(equipment: &mut EntityEquipment, registry: &NpcResRegistry) {
    let row = registry
        .weapon_rows
        .iter()
        .position(|w| w.weapon_name == "单刀1c")
        .expect("单刀1c row");
    equipment.ids.weapon = row as i16;
    equipment.ids.weapon_hand_mode = 2;
}

/// Gives the entity the former default dual-saber loadout (`单刀1c`, both hands).
#[allow(dead_code)]
pub fn arm_with_dual_sabers(entity: &mut WorldEntity, registry: &NpcResRegistry) {
    arm_equipment_with_dual_sabers(&mut entity.equipment, registry);
}
