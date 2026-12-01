use std::collections::HashMap;
use std::num::NonZeroU16;

use jx2_item::{
    default_profile_rooms, evaluate_equip_requirements, evaluate_equip_requirements_detailed,
    route_to_camp, route_to_faction, ConfirmedInventoryChange, EquipEligibilityContext,
    EquipRejectionReason, EquipRequestDecision, EquipRequirements, EquipSkillLookup, EquipmentSlot,
    EquipmentView, InventoryLocation, InventoryState, ItemCatalog, ItemInstance, ItemKey,
    MijiSkillInfo, PlacementTarget, RawItemDetails, EQUIP_SLOT_COUNT, ROOM_BAG,
};

struct MapSkillLookup(HashMap<u16, MijiSkillInfo>);

impl EquipSkillLookup for MapSkillLookup {
    fn lookup_skill(&self, skill_id: u16) -> Option<MijiSkillInfo> {
        self.0.get(&skill_id).copied()
    }
}

fn make_row(cols: &[&str]) -> Vec<u8> {
    let mut out = Vec::new();
    for (idx, col) in cols.iter().enumerate() {
        if idx > 0 {
            out.push(b'\t');
        }
        out.extend_from_slice(col.as_bytes());
    }
    out.extend_from_slice(b"\r\n");
    out
}

fn make_details(bit_flags: u32, series: u8, cur_durability: u16) -> RawItemDetails {
    let mut fields = [0u8; 0x51];
    fields[0x04] = series;
    fields[0x15..0x19].copy_from_slice(&bit_flags.to_le_bytes());
    fields[0x1c..0x1e].copy_from_slice(&cur_durability.to_le_bytes());
    RawItemDetails {
        fields,
        custom_tail: Vec::new(),
    }
}

fn make_item(
    id: u32,
    genre: u8,
    detail: u8,
    particular: u16,
    details: Option<RawItemDetails>,
) -> ItemInstance {
    ItemInstance::new(
        id,
        ItemKey {
            genre,
            detail,
            particular,
        },
        NonZeroU16::new(1),
        None,
        details,
    )
    .expect("valid item instance")
}

fn identified_details() -> Option<RawItemDetails> {
    Some(make_details(0x01, 0, 100))
}

fn all_equip_slots() -> Vec<EquipmentSlot> {
    (0..EQUIP_SLOT_COUNT as u8)
        .map(EquipmentSlot::new)
        .collect()
}

fn base_ctx() -> EquipEligibilityContext {
    EquipEligibilityContext {
        level: 50,
        reborn_count: Some(0),
        equip_level_reduction: 0,
        sex: 1,
        figure: 0,
        route: 2, // Shaolin Martial: faction=1, camp=1 (branched)
        allowed_weapon_mask: 0,
        pk_mode: Some(0),
        slot_lock_mask: None,
        faction_reputation: None,
        task_6b3_state: None,
        costume_appearance_valid: None,
    }
}

fn build_fixture_catalog() -> ItemCatalog {
    let mut catalog = ItemCatalog::default();

    // weapon.txt
    let mut weapon = b"Name\tGenre\tDetail\tParticular\r\n".to_vec();
    let mut row = vec![""; 29];
    row[0] = "NoviceSword";
    row[1] = "0";
    row[2] = "0";
    row[3] = "1";
    row[14] = "10";
    row[15] = "0";
    row[16] = "0";
    row[27] = "0";
    weapon.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "Sabre";
    row[1] = "0";
    row[2] = "1";
    row[3] = "1";
    row[14] = "10";
    weapon.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "BranchedBlade";
    row[1] = "0";
    row[2] = "0";
    row[3] = "2";
    row[17] = "branched";
    weapon.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "Route2Blade";
    row[1] = "0";
    row[2] = "0";
    row[3] = "3";
    row[27] = "2";
    weapon.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "Level80Blade";
    row[1] = "0";
    row[2] = "0";
    row[3] = "4";
    row[14] = "80";
    weapon.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "Level120Blade";
    row[1] = "0";
    row[2] = "0";
    row[3] = "5";
    row[14] = "120";
    weapon.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "AnyFigureBlade";
    row[1] = "0";
    row[2] = "0";
    row[3] = "6";
    row[16] = "0";
    weapon.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "Figure1Blade";
    row[1] = "0";
    row[2] = "0";
    row[3] = "7";
    row[16] = "2"; // 2 - 1 = figure 1
    weapon.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "MaleOnlyBlade";
    row[1] = "0";
    row[2] = "0";
    row[3] = "8";
    row[15] = "1";
    weapon.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "Staff8";
    row[1] = "0";
    row[2] = "8";
    row[3] = "1";
    weapon.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "Guqin10";
    row[1] = "0";
    row[2] = "10";
    row[3] = "1";
    weapon.extend_from_slice(&make_row(&row));
    catalog.parse_table_bytes(&weapon);

    // cloth.txt (plus horse & costumes)
    let mut cloth = b"Name\tGenre\tDetail\tParticular\r\n".to_vec();
    let mut row = vec![""; 29];
    row[0] = "CoatSlot6Type1";
    row[1] = "0";
    row[2] = "108";
    row[3] = "1";
    row[13] = "1";
    cloth.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "CostumeSlot7FullSet";
    row[1] = "0";
    row[2] = "109";
    row[3] = "1";
    row[13] = "11";
    cloth.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "CostumeSlot7Type1";
    row[1] = "0";
    row[2] = "109";
    row[3] = "2";
    row[13] = "1";
    cloth.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "CostumeSlot7Faction2";
    row[1] = "0";
    row[2] = "109";
    row[3] = "3";
    row[13] = "2";
    cloth.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "CoatSlot8";
    row[1] = "0";
    row[2] = "110";
    row[3] = "1";
    cloth.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "SpecialMount";
    row[1] = "0";
    row[2] = "105";
    row[3] = "1";
    row[17] = "20";
    cloth.extend_from_slice(&make_row(&row));
    catalog.parse_table_bytes(&cloth);

    // book.txt
    let mut book = b"Name\tGenre\tDetail\tParticular\r\n".to_vec();
    let mut row = vec![""; 29];
    row[0] = "MijiSecretBook";
    row[1] = "0";
    row[2] = "112"; // 0x70
    row[3] = "1";
    row[7] = "42;5";
    row[24] = "65556"; // (65556 as i16) == 20
    book.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "FactionBook";
    row[1] = "0";
    row[2] = "107"; // 0x6b
    row[3] = "1";
    row[7] = "99";
    row[24] = "10";
    book.extend_from_slice(&make_row(&row));
    catalog.parse_table_bytes(&book);

    // left_pearl.txt
    let mut pearl = b"Name\tGenre\tDetail\tParticular\r\n".to_vec();
    let pearl_defs = [
        ("PearlA", "1", "10", "0", "100"),
        ("PearlSameGroup", "2", "10", "0", "101"),
        ("PearlSameType", "3", "11", "0", "100"),
        ("SpecialPearl1", "4", "12", "1", "102"),
        ("SpecialPearl2", "5", "13", "1", "103"),
        ("SpecialPearl3", "6", "14", "1", "104"),
        ("NormalPearl", "7", "15", "0", "105"),
    ];
    for (name, part, group, special, ty) in pearl_defs {
        let mut row = vec![""; 29];
        row[0] = name;
        row[1] = "0";
        row[2] = "122"; // 0x7a
        row[3] = part;
        row[8] = group;
        row[10] = special;
        row[13] = ty;
        pearl.extend_from_slice(&make_row(&row));
    }
    catalog.parse_table_bytes(&pearl);

    // genre 2 route-special ammo/tokens
    let mut genre2 = b"Name\tGenre\tDetail\tParticular\r\n".to_vec();
    let mut row = vec![""; 29];
    row[0] = "Route18Ammo";
    row[1] = "2";
    row[2] = "15"; // 0x0f
    row[3] = "1";
    genre2.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "RouteSpecificToken";
    row[1] = "2";
    row[2] = "6"; // 0x06
    row[3] = "1";
    row[27] = "18";
    genre2.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "Route30Token";
    row[1] = "2";
    row[2] = "20"; // 0x14
    row[3] = "50";
    genre2.extend_from_slice(&make_row(&row));

    let mut row = vec![""; 29];
    row[0] = "Route32Token";
    row[1] = "2";
    row[2] = "20"; // 0x14
    row[3] = "150";
    genre2.extend_from_slice(&make_row(&row));
    catalog.parse_table_bytes(&genre2);

    catalog
}

#[test]
fn route_tables_and_template_columns_match_binary_spec() {
    assert_eq!(route_to_faction(0), 0);
    assert_eq!(route_to_faction(2), 1);
    assert_eq!(route_to_faction(18), 6);
    assert_eq!(route_to_faction(32), 8);
    assert_eq!(route_to_faction(33), 0);

    assert_eq!(route_to_camp(1), 0);
    assert_eq!(route_to_camp(2), 1);
    assert_eq!(route_to_camp(32), 3);
    assert_eq!(route_to_camp(255), 0);

    let catalog = build_fixture_catalog();
    let miji = catalog
        .get(ItemKey {
            genre: 0,
            detail: 0x70,
            particular: 1,
        })
        .expect("miji book");
    assert_eq!(miji.required_level(), Some(20));
    assert_eq!(miji.required_sex(), Some(0));
    assert_eq!(miji.required_figure(), -1);
    assert_eq!(miji.miji_skill_id(), Some(42));

    let fig1 = catalog
        .get(ItemKey {
            genre: 0,
            detail: 0,
            particular: 7,
        })
        .expect("figure 1 blade");
    assert_eq!(fig1.required_figure(), 1);

    let any_fig = catalog
        .get(ItemKey {
            genre: 0,
            detail: 0,
            particular: 6,
        })
        .expect("any figure blade");
    assert_eq!(any_fig.required_figure(), -1);

    let pearl = catalog
        .get(ItemKey {
            genre: 0,
            detail: 0x7a,
            particular: 4,
        })
        .expect("special pearl");
    assert_eq!(pearl.pearl_group_5c(), Some(12));
    assert_eq!(pearl.pearl_special_64(), Some(1));
    assert_eq!(pearl.pearl_type_60(), Some(102));

    let horse = catalog
        .get(ItemKey {
            genre: 0,
            detail: 0x69,
            particular: 1,
        })
        .expect("special mount");
    assert_eq!(horse.require_non_novice_or_horse_kind(), 0x14);

    let token = catalog
        .get(ItemKey {
            genre: 2,
            detail: 0x06,
            particular: 1,
        })
        .expect("genre 2 detail 6");
    assert_eq!(token.required_route(), Some(18));
}

#[test]
fn equip_positive_cases_e_p1_through_e_p6() {
    let catalog = build_fixture_catalog();
    let state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    let verified = all_equip_slots();
    let view = EquipmentView::new(&state, &verified);

    // E-P1: identified, unlocked sword (0, 0, 1), req_level=10, allowed_weapon_mask=0x01, slot 2
    let mut ctx = base_ctx();
    ctx.level = 10;
    ctx.allowed_weapon_mask = 0x01;
    let sword = make_item(1, 0, 0, 1, identified_details());
    assert_eq!(
        evaluate_equip_requirements(
            &sword,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );

    // E-P2: level reduction via S2C 0x34 tag 0x4f (80 - 5 <= 75)
    let mut ctx = base_ctx();
    ctx.level = 75;
    ctx.equip_level_reduction = 5;
    let lv80 = make_item(2, 0, 0, 4, identified_details());
    assert_eq!(
        evaluate_equip_requirements(
            &lv80,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );

    // E-P3: reborn effective level (20 + 1*100 >= 120)
    let mut ctx = base_ctx();
    ctx.level = 20;
    ctx.reborn_count = Some(1);
    let lv120 = make_item(3, 0, 0, 5, identified_details());
    assert_eq!(
        evaluate_equip_requirements(
            &lv120,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );

    // E-P4: genre 2 route-special item (2, 0x0f, 1) on route=18 into slot 12
    let mut ctx = base_ctx();
    ctx.route = 18;
    let ammo = make_item(4, 2, 0x0f, 1, None);
    assert_eq!(
        evaluate_equip_requirements(
            &ammo,
            &catalog,
            EquipmentSlot::new(12),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );

    // Also verify genre 2 detail 0x06 and 0x14 route checks
    let tok6 = make_item(5, 2, 0x06, 1, None);
    assert_eq!(
        evaluate_equip_requirements(
            &tok6,
            &catalog,
            EquipmentSlot::new(12),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );
    ctx.route = 30;
    let tok14_a = make_item(6, 2, 0x14, 50, None);
    assert_eq!(
        evaluate_equip_requirements(
            &tok14_a,
            &catalog,
            EquipmentSlot::new(12),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );
    ctx.route = 32;
    let tok14_b = make_item(8, 2, 0x14, 150, None);
    assert_eq!(
        evaluate_equip_requirements(
            &tok14_b,
            &catalog,
            EquipmentSlot::new(12),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );

    // E-P5: figure unrestricted (Col 17 = 0 -> req_figure = -1), player figure = 3
    let mut ctx = base_ctx();
    ctx.figure = 3;
    let any_fig = make_item(7, 0, 0, 6, identified_details());
    assert_eq!(
        evaluate_equip_requirements(
            &any_fig,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );

    // E-P6: all observed predicates pass while unobserved U-1..U-4 inputs are None
    let ctx = base_ctx();
    assert_eq!(
        ctx.slot_lock_mask, None,
        "U-1 None deferred to server 0x00763f18"
    );
    assert_eq!(ctx.faction_reputation, None);
    assert_eq!(ctx.task_6b3_state, None);
    assert_eq!(ctx.costume_appearance_valid, None);
    assert_eq!(
        evaluate_equip_requirements(
            &sword,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );
}

#[test]
fn equip_rejection_cases_e_r1_through_e_r7() {
    let catalog = build_fixture_catalog();
    let state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    let verified = all_equip_slots();
    let view = EquipmentView::new(&state, &verified);
    let ctx = base_ctx();

    // E-R1: unidentified equip (bit_flags & 0x01 == 0)
    let unid = make_item(1, 0, 0, 1, Some(make_details(0x00, 0, 100)));
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &unid,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::Unidentified)
        )
    );

    // E-R2: locked/disabled item (series & 0x80 != 0)
    let locked = make_item(2, 0, 0, 1, Some(make_details(0x01, 0x80, 100)));
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &locked,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::ItemLocked)
        )
    );

    // E-R3: zero-durability costume (detail in 0x6c..=0x6f, cur_durability == 0)
    let broken_coat = make_item(3, 0, 0x6c, 1, Some(make_details(0x01, 0, 0)));
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &broken_coat,
            &catalog,
            EquipmentSlot::new(6),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::ZeroDurabilityCostume)
        )
    );

    // E-R4: novice/unbranched camp (route=1 -> camp=0) equipping Col 18 != ""
    let mut novice_ctx = base_ctx();
    novice_ctx.route = 1;
    let branched_blade = make_item(4, 0, 0, 2, identified_details());
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &branched_blade,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&novice_ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::NoviceCampRestricted)
        )
    );

    // E-R5: route mismatch (req_route = 2, player route = 3)
    let mut route3_ctx = base_ctx();
    route3_ctx.route = 3;
    let route2_blade = make_item(5, 0, 0, 3, identified_details());
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &route2_blade,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&route3_ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::RouteMismatch)
        )
    );

    // E-R6: hardcoded weapon-detail sex exclusions (detail=8 female, detail=10 male)
    let mut female_ctx = base_ctx();
    female_ctx.sex = 2;
    let staff8 = make_item(6, 0, 8, 1, identified_details());
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &staff8,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&female_ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::SexMismatch)
        )
    );

    let guqin10 = make_item(7, 0, 10, 1, identified_details());
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &guqin10,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::SexMismatch)
        )
    );

    // E-R7: weapon bitmask exclusion (slot=2, detail=1, allowed_weapon_mask=0x01)
    let mut mask_ctx = base_ctx();
    mask_ctx.allowed_weapon_mask = 0x01;
    let sabre = make_item(8, 0, 1, 1, identified_details());
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &sabre,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&mask_ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::WeaponTypeDisallowed)
        )
    );

    // Template required_sex (Col 16) mismatch & match via MaleOnlyBlade (0, 0, 8)
    let male_only = make_item(9, 0, 0, 8, identified_details());
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &male_only,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&female_ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::SexMismatch)
        )
    );
    assert_eq!(
        evaluate_equip_requirements(
            &male_only,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );

    // Template required_figure (Col 17) mismatch & match via Figure1Blade (0, 0, 7)
    let fig1_blade = make_item(10, 0, 0, 7, identified_details());
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &fig1_blade,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::FigureMismatch)
        )
    );
    let mut fig1_ctx = base_ctx();
    fig1_ctx.figure = 1;
    assert_eq!(
        evaluate_equip_requirements(
            &fig1_blade,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&fig1_ctx),
            None
        ),
        EquipRequirements::Met
    );

    // Costume faction mismatch & match via CostumeSlot7Faction2 (0, 0x6d, 3)
    let costume_f2 = make_item(11, 0, 0x6d, 3, identified_details());
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &costume_f2,
            &catalog,
            EquipmentSlot::new(7),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::FactionMismatch)
        )
    );
    let mut faction2_ctx = base_ctx();
    faction2_ctx.route = 13; // route_to_faction(13) == 2
    assert_eq!(
        evaluate_equip_requirements(
            &costume_f2,
            &catalog,
            EquipmentSlot::new(7),
            &view,
            Some(&faction2_ctx),
            None
        ),
        EquipRequirements::Met
    );
}

#[test]
fn equip_rejection_cases_e_r8_through_e_r10() {
    let catalog = build_fixture_catalog();
    let mut state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    let verified = all_equip_slots();

    // E-R8 (a): Left Pearl in non-peace PK mode (pk_mode != 0)
    let mut pk_ctx = base_ctx();
    pk_ctx.pk_mode = Some(1);
    let pearl_a = make_item(10, 0, 0x7a, 1, identified_details());
    let view = EquipmentView::new(&state, &verified);
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &pearl_a,
            &catalog,
            EquipmentSlot::new(29),
            &view,
            Some(&pk_ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::LeftPearlPkMode)
        )
    );

    // E-R8 (b): Duplicate group (Col 9) or type (Col 14) across slots 29..=35; same target slot is ignored
    state
        .apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: make_item(11, 0, 0x7a, 1, identified_details()),
                target: PlacementTarget::Exact(EquipmentSlot::new(29).location()),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(12, 0, 0x7a, 4, identified_details()),
                target: PlacementTarget::Exact(EquipmentSlot::new(30).location()),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(13, 0, 0x7a, 5, identified_details()),
                target: PlacementTarget::Exact(EquipmentSlot::new(31).location()),
            },
        ])
        .expect("equip pearls");

    let view = EquipmentView::new(&state, &verified);
    let ctx = base_ctx();
    let same_group = make_item(14, 0, 0x7a, 2, identified_details());
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &same_group,
            &catalog,
            EquipmentSlot::new(32),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::LeftPearlDuplicate)
        )
    );
    // Replacing slot 29 ignores existing PearlA in slot 29 (nIgnorePearlSlot)
    assert_eq!(
        evaluate_equip_requirements(
            &same_group,
            &catalog,
            EquipmentSlot::new(29),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );

    let same_type = make_item(15, 0, 0x7a, 3, identified_details());
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &same_type,
            &catalog,
            EquipmentSlot::new(32),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::LeftPearlDuplicate)
        )
    );

    // E-R8 (c): 3rd special pearl (Col 11 != 0) rejected when 2 special pearls are already equipped
    let third_special = make_item(16, 0, 0x7a, 6, identified_details());
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &third_special,
            &catalog,
            EquipmentSlot::new(32),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::LeftPearlSpecialCap)
        )
    );
    // Non-special pearl succeeds alongside 2 special pearls
    let normal_pearl = make_item(17, 0, 0x7a, 7, identified_details());
    assert_eq!(
        evaluate_equip_requirements(
            &normal_pearl,
            &catalog,
            EquipmentSlot::new(32),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );

    // E-R9: Miji book (0, 0x70, 1) -> slot 9 (EQUIP_DETAIL_TABLE[9] == 112) with skill style in {3, 7} and level < 10
    let mut skills = MapSkillLookup(HashMap::new());
    skills.0.insert(42, MijiSkillInfo { style: 3, level: 9 });
    let miji = make_item(20, 0, 0x70, 1, None);
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &miji,
            &catalog,
            EquipmentSlot::new(9),
            &view,
            Some(&ctx),
            Some(&skills),
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::MijiSkillLevelTooLow)
        )
    );
    skills.0.insert(
        42,
        MijiSkillInfo {
            style: 7,
            level: 10,
        },
    );
    assert_eq!(
        evaluate_equip_requirements(
            &miji,
            &catalog,
            EquipmentSlot::new(9),
            &view,
            Some(&ctx),
            Some(&skills),
        ),
        EquipRequirements::Met
    );
    let faction_book = make_item(21, 0, 0x6b, 1, None);
    assert_eq!(
        evaluate_equip_requirements(
            &faction_book,
            &catalog,
            EquipmentSlot::new(11),
            &view,
            Some(&ctx),
            None,
        ),
        EquipRequirements::Met
    );

    // E-R10: Costume slot conflict: slot 7 (0x6d) with Col 14 == 11 while slot 6 or slot 8 occupied
    state
        .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
            item: make_item(30, 0, 0x6c, 1, identified_details()),
            target: PlacementTarget::Exact(EquipmentSlot::new(6).location()),
        }])
        .expect("equip slot 6 coat");
    let view = EquipmentView::new(&state, &verified);
    let full_set = make_item(31, 0, 0x6d, 1, identified_details());
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &full_set,
            &catalog,
            EquipmentSlot::new(7),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::CostumeSlotConflict)
        )
    );

    // Paired Col 14 == 1 in slot 7 alongside Col 14 == 1 in slot 6 is allowed
    let paired_slot7 = make_item(32, 0, 0x6d, 2, identified_details());
    assert_eq!(
        evaluate_equip_requirements(
            &paired_slot7,
            &catalog,
            EquipmentSlot::new(7),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );
}

#[test]
fn equip_unknown_cases_e_u1_and_fail_closed_check_equip_request() {
    let catalog = build_fixture_catalog();
    let mut state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    let bag_loc = InventoryLocation {
        room: ROOM_BAG,
        x: 0,
        y: 0,
    };
    let unknown_tpl_sword = make_item(100, 0, 0, 999, identified_details());
    let lv120_sword = make_item(101, 0, 0, 5, identified_details());
    let pearl = make_item(102, 0, 0x7a, 1, identified_details());
    let lv10_sword = make_item(103, 0, 0, 1, identified_details());

    state
        .apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: unknown_tpl_sword.clone(),
                target: PlacementTarget::Exact(bag_loc),
            },
            ConfirmedInventoryChange::Upsert {
                item: lv120_sword.clone(),
                target: PlacementTarget::Exact(InventoryLocation {
                    room: ROOM_BAG,
                    x: 1,
                    y: 0,
                }),
            },
        ])
        .expect("place items");

    let verified = all_equip_slots();
    let view = EquipmentView::new(&state, &verified);
    let ctx = base_ctx();

    // E-U1 (a): missing ItemTemplate in catalog -> Unknown -> fail-closed blocked
    let req_a = evaluate_equip_requirements(
        &unknown_tpl_sword,
        &catalog,
        EquipmentSlot::new(2),
        &view,
        Some(&ctx),
        None,
    );
    assert_eq!(req_a, EquipRequirements::Unknown);
    assert_eq!(
        view.check_equip_request(unknown_tpl_sword.id, EquipmentSlot::new(2), req_a),
        EquipRequestDecision::RequirementsUnknown
    );

    // E-U1 (b): missing local S2C 0x23 context -> Unknown
    assert_eq!(
        evaluate_equip_requirements(
            &lv10_sword,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            None,
            None
        ),
        EquipRequirements::Unknown
    );

    // E-U1 (c): Left Pearl with pk_mode = None -> Unknown
    let mut no_pk = base_ctx();
    no_pk.pk_mode = None;
    assert_eq!(
        evaluate_equip_requirements(
            &pearl,
            &catalog,
            EquipmentSlot::new(29),
            &view,
            Some(&no_pk),
            None
        ),
        EquipRequirements::Unknown
    );

    // E-U1 (d): effective_req > level while reborn_count is None -> Unknown -> fail-closed blocked
    let mut unknown_reborn = base_ctx();
    unknown_reborn.level = 50;
    unknown_reborn.reborn_count = None;
    let req_d = evaluate_equip_requirements(
        &lv120_sword,
        &catalog,
        EquipmentSlot::new(2),
        &view,
        Some(&unknown_reborn),
        None,
    );
    assert_eq!(req_d, EquipRequirements::Unknown);
    assert_eq!(
        view.check_equip_request(lv120_sword.id, EquipmentSlot::new(2), req_d),
        EquipRequestDecision::RequirementsUnknown
    );

    // When base level already meets effective_req, reborn_count = None still passes (Met)
    unknown_reborn.level = 120;
    assert_eq!(
        evaluate_equip_requirements(
            &lv120_sword,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&unknown_reborn),
            None
        ),
        EquipRequirements::Met
    );
}

#[test]
fn explicit_some_enforcement_for_u1_through_u4() {
    let catalog = build_fixture_catalog();
    let state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    let verified = all_equip_slots();
    let view = EquipmentView::new(&state, &verified);

    let sword = make_item(1, 0, 0, 1, identified_details());
    let mount = make_item(2, 0, 0x69, 1, identified_details());
    let coat6 = make_item(3, 0, 0x6c, 1, identified_details());
    let coat8 = make_item(4, 0, 0x6e, 1, identified_details());

    // U-1: slot_lock_mask Some(1 << 2) locks slot 2; slots 32..=35 ignore lock mask
    let mut ctx = base_ctx();
    ctx.slot_lock_mask = Some(1 << 2);
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &sword,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::SlotLocked)
        )
    );
    ctx.slot_lock_mask = Some(u32::MAX);
    let pearl = make_item(5, 0, 0x7a, 1, identified_details());
    assert_eq!(
        evaluate_equip_requirements(
            &pearl,
            &catalog,
            EquipmentSlot::new(32),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );

    // U-2: task_6b3_state Some(2) allows only special mount on slot 10; Some(0) blocks special mount
    let mut ctx = base_ctx();
    ctx.task_6b3_state = Some(2);
    assert_eq!(
        evaluate_equip_requirements(
            &mount,
            &catalog,
            EquipmentSlot::new(10),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &sword,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::SpecialMountRule)
        )
    );
    ctx.task_6b3_state = Some(0);
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &mount,
            &catalog,
            EquipmentSlot::new(10),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::SpecialMountRule)
        )
    );

    // U-2: faction_reputation Some(-1) rejects, Some(0) passes
    let mut ctx = base_ctx();
    ctx.faction_reputation = Some(-1);
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &sword,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::FactionReputationInsufficient)
        )
    );
    ctx.faction_reputation = Some(0);
    assert_eq!(
        evaluate_equip_requirements(
            &sword,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        EquipRequirements::Met
    );

    // U-3: reborn_count Some(0) rejects lv120 sword when level=50
    let mut ctx = base_ctx();
    ctx.level = 50;
    ctx.reborn_count = Some(0);
    let lv120 = make_item(6, 0, 0, 5, identified_details());
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &lv120,
            &catalog,
            EquipmentSlot::new(2),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::LevelTooLow)
        )
    );

    // U-4: costume_appearance_valid Some((false, true)) / Some((true, false))
    let mut ctx = base_ctx();
    ctx.costume_appearance_valid = Some((false, true));
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &coat6,
            &catalog,
            EquipmentSlot::new(6),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::CostumeAppearanceInvalid)
        )
    );
    ctx.costume_appearance_valid = Some((true, false));
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &coat8,
            &catalog,
            EquipmentSlot::new(8),
            &view,
            Some(&ctx),
            None
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::CostumeAppearanceInvalid)
        )
    );
}

#[test]
fn book_cols17_tier_does_not_block_novice_camp() {
    let mut catalog = ItemCatalog::default();
    let mut books = b"Name\tGenre\tDetail\tParticular\r\n".to_vec();

    let cases: [(&str, &str, u8, u8); 4] = [
        ("FactionBookTier10", "107", 0x6b, 11),
        ("MijiBookTier10", "112", 0x70, 9),
        ("Book71Tier10", "113", 0x71, 25),
        ("Book77Tier10", "119", 0x77, 21),
    ];

    for (name, detail_str, _, _) in cases {
        let mut row = vec![""; 29];
        row[0] = name;
        row[1] = "0";
        row[2] = detail_str;
        row[3] = "99";
        row[17] = "10";
        books.extend_from_slice(&make_row(&row));
    }
    catalog.parse_table_bytes(&books);

    let state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    let verified = all_equip_slots();
    let view = EquipmentView::new(&state, &verified);

    let mut novice_ctx = base_ctx();
    novice_ctx.route = 1; // camp == 0 (novice / unbranched)
    assert_eq!(route_to_camp(novice_ctx.route), 0);

    for (idx, (_, _, detail, slot_idx)) in cases.iter().enumerate() {
        let key = ItemKey {
            genre: 0,
            detail: *detail,
            particular: 99,
        };
        let tpl = catalog.get(key).expect("book template");
        assert_eq!(
            tpl.require_non_novice_or_horse_kind(),
            0,
            "detail 0x{detail:02x} must leave require_non_novice_or_horse_kind == 0"
        );

        let item = make_item(200 + idx as u32, 0, *detail, 99, identified_details());
        assert_eq!(
            evaluate_equip_requirements(
                &item,
                &catalog,
                EquipmentSlot::new(*slot_idx),
                &view,
                Some(&novice_ctx),
                None,
            ),
            EquipRequirements::Met,
            "book detail 0x{detail:02x} with cols[17]=\"10\" must pass for novice"
        );
    }
}
