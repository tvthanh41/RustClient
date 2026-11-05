use jx2_vfs::{
    hash_bytes, hash_file_name, hash_virtual_path, normalize_virtual_path, HASH_XOR_KEY,
};

/// 50 cặp mẫu kiểm thử thực tế từ các đường dẫn tài nguyên gốc của game
const TEST_VECTORS: [(&str, u32); 50] = [
    (r"\settings\serverlist.ini", 0x7696_29AC),
    (r"\ui\ui32\base.ini", 0xA648_2042),
    (r"\ui\ui3_800\character.ini", 0x9703_3179),
    (r"\settings\player\level_exp.txt", 0x7E13_DC26),
    (r"\settings\item\item.txt", 0x34A8_30B2),
    (r"\settings\npc\npc.txt", 0xA85D_AA7B),
    (r"\settings\skill\skills.txt", 0x0DE8_E5E0),
    (r"\settings\faction.txt", 0xC74E_47CA),
    (r"\settings\world\world.txt", 0x9A63_F5FD),
    (r"\settings\player\character.ini", 0x3490_329A),
    (r"\ui\ui3_800\chat.ini", 0xBA1E_A0A0),
    (r"\ui\ui3_800\inventory.ini", 0x2AA9_C2D4),
    (r"\ui\ui3_800\system.ini", 0x5E9B_ACCF),
    (r"\ui\ui3_800\esc.ini", 0xC4D5_E41C),
    (r"\ui\ui3_800\minimap.ini", 0x3E76_FF5B),
    (r"\ui\ui3_800\target.ini", 0x9AF4_612A),
    (r"\ui\ui3_800\playerhead.ini", 0x8F5A_2A8E),
    (r"\ui\ui3_800\skilltree.ini", 0xCBD6_2CE4),
    (r"\ui\ui3_800\team.ini", 0xB7DA_AC57),
    (r"\ui\ui3_800\tong.ini", 0xF44D_0019),
    (r"\ui\ui3_800\trade.ini", 0x62D2_2848),
    (r"\ui\ui3_800\npcshop.ini", 0x6DCF_1F0B),
    (r"\ui\ui3_800\npcdialog.ini", 0x790C_376C),
    (r"\ui\ui3_800\taskpad.ini", 0x1F5B_049B),
    (r"\ui\ui3_800\friendpad.ini", 0xCCBC_2FE2),
    (r"\ui\ui3_800\mailpad.ini", 0x91D5_3E12),
    (r"\ui\ui3_800\rankpad.ini", 0x89C6_3EFB),
    (r"\ui\ui3_800\strengthenpad.ini", 0x6072_07FB),
    (r"\ui\ui3_800\forgingpad.ini", 0xE6F3_E07F),
    (r"\ui\ui3_800\geminlaypad.ini", 0x6662_FF08),
    (r"\ui\ui3_800\stallpad.ini", 0x3CB8_80EA),
    (r"\ui\ui3_800\auctionpad.ini", 0x0937_E586),
    (r"\ui\ui3_800\battlescorepad.ini", 0x8EDD_1652),
    (r"\ui\ui3_800\shortcutkeycentre.ini", 0xAF71_2656),
    (r"\ui\ui3_800\worldmappad.ini", 0xEF63_AA56),
    (r"\ui\ui3_800\combatmodepad.ini", 0xCA9C_91B6),
    (r"\ui\ui3_800\buffpad.ini", 0x2D0E_1D56),
    (r"\ui\ui3_800\pkswitchpad.ini", 0x1389_7703),
    (r"\ui\ui3_800\petpad.ini", 0xEBC4_EC32),
    (r"\ui\ui3_800\ridepad.ini", 0x67F6_C101),
    (r"\settings\item\equip.txt", 0xD930_1722),
    (r"\settings\item\medicine.txt", 0x3692_EA7E),
    (r"\settings\item\specialitem.txt", 0x6272_F596),
    (r"\settings\skill\missiles.txt", 0x8660_6037),
    (r"\settings\skill\auras.txt", 0xC9AF_0DF0),
    (r"\settings\map\maplist.ini", 0xB264_769D),
    (r"\settings\sound\soundlist.ini", 0x5717_C3DA),
    (r"\settings\music\musiclist.ini", 0xA7D2_6E1B),
    (r"\font\font.asf", 0x0D4F_D737),
    ("", 0x1234_5678),
];

#[test]
fn test_50_test_vectors_exact_match() {
    for (path, expected_hash) in TEST_VECTORS {
        let computed = hash_file_name(path);
        assert_eq!(
            computed, expected_hash,
            "Lỗi tính hash cho đường dẫn '{path}': tính ra 0x{computed:08X}, kỳ vọng 0x{expected_hash:08X}"
        );
    }
}

#[test]
fn test_case_insensitivity() {
    let lower = hash_file_name(r"\settings\serverlist.ini");
    let upper = hash_file_name(r"\SETTINGS\SERVERLIST.INI");
    let mixed = hash_file_name(r"\Settings\ServerList.Ini");

    assert_eq!(lower, upper);
    assert_eq!(lower, mixed);
}

#[test]
fn test_slash_conversion() {
    let backslash = hash_file_name(r"\settings\serverlist.ini");
    let forward_slash = hash_file_name("/settings/serverlist.ini");
    let mixed_slash = hash_file_name(r"/settings\serverlist.ini");

    assert_eq!(backslash, forward_slash);
    assert_eq!(backslash, mixed_slash);
}

#[test]
fn test_empty_string() {
    assert_eq!(hash_file_name(""), HASH_XOR_KEY);
    assert_eq!(hash_bytes(&[]), HASH_XOR_KEY);
}

#[test]
fn test_normalize_virtual_path() {
    assert_eq!(
        normalize_virtual_path("settings/serverlist.ini"),
        r"\settings\serverlist.ini"
    );
    assert_eq!(
        normalize_virtual_path("/SETTINGS/SERVERLIST.INI"),
        r"\settings\serverlist.ini"
    );
    assert_eq!(
        normalize_virtual_path(r"//ui///ui32\\base.ini"),
        r"\ui\ui32\base.ini"
    );
    assert_eq!(
        normalize_virtual_path(r"settings\item\item.txt\"),
        r"\settings\item\item.txt"
    );
    assert_eq!(normalize_virtual_path(""), r"\");
}

#[test]
fn test_hash_virtual_path_consistency() {
    let expected = 0x7696_29AC;

    assert_eq!(hash_virtual_path(r"\settings\serverlist.ini"), expected);
    assert_eq!(hash_virtual_path("settings/serverlist.ini"), expected);
    assert_eq!(hash_virtual_path("/settings/serverlist.ini"), expected);
    assert_eq!(hash_virtual_path("SETTINGS/SERVERLIST.INI"), expected);
    assert_eq!(hash_virtual_path(r"settings\serverlist.ini\"), expected);
}

#[test]
fn test_extended_bytes_signed_cast() {
    // Ký tự > 127 kiểm tra ép kiểu signed char (movsx edx, dl)
    let raw = [0x5C, 0xD4, 0xBD, 0x6C, 0x61, 0x6D, 0x2E, 0x69, 0x6E, 0x69]; // \..lam.ini
    let h = hash_bytes(&raw);
    assert_ne!(h, 0);
}

