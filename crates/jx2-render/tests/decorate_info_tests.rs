use std::path::Path;

use jx2_render::{
    decorate_trans_matrix, parse_decorate_effect_info_ini, read_vfs_gbk,
    DECORATE_EFFECT_INFO_INI_PATH,
};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

#[test]
fn parse_decorate_effect_info_ini_parses_trans_9_floats_and_solt_name() {
    let ini = b"[TestDeco]\r\n\
SoltName=S_HR\r\n\
Trans=2,2,2,0,0.5,0,10,20,30\r\n\
EffectName=\\image\\effect\\sfx\\test.3e\r\n";

    let map = parse_decorate_effect_info_ini(ini);
    assert_eq!(map.len(), 1);
    let entry = map.get("TestDeco").expect("TestDeco entry must exist");
    assert_eq!(entry.section_name, "TestDeco");
    assert_eq!(entry.slot_name, "S_HR");
    assert_eq!(entry.trans_scale, [2.0, 2.0, 2.0]);
    assert_eq!(entry.trans_rot, [0.0, 0.5, 0.0]);
    assert_eq!(entry.trans_translate, [10.0, 20.0, 30.0]);
    assert_eq!(entry.effect_name, r"\image\effect\sfx\test.3e");

    let m = decorate_trans_matrix(entry.trans_scale, entry.trans_rot, entry.trans_translate);
    assert_eq!(m[3], [10.0, 20.0, 30.0, 1.0]);
    // 90-degree Y rotation (rot_180[1] = 0.5 -> PI/2) with scale 2.0:
    // row 0 = [cos(PI/2)*2, 0, -sin(PI/2)*2, 0] = [0, 0, -2, 0]
    // row 2 = [sin(PI/2)*2, 0,  cos(PI/2)*2, 0] = [2, 0,  0, 0]
    assert!(m[0][0].abs() < 1e-5, "m[0][0] = {}", m[0][0]);
    assert!((m[0][2] - (-2.0)).abs() < 1e-5, "m[0][2] = {}", m[0][2]);
    assert!((m[2][0] - 2.0).abs() < 1e-5, "m[2][0] = {}", m[2][0]);
    assert!(m[2][2].abs() < 1e-5, "m[2][2] = {}", m[2][2]);
}

#[test]
fn real_client_decorate_effect_info_ini_loads_non_empty() {
    let client_dir = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    if !client_dir.exists() {
        return;
    }

    let mut vfs = VirtualFileSystem::new(client_dir, FindFileMode::PakFirst);
    vfs.load_package_ini(client_dir.join("package.ini"))
        .expect("package.ini should load");

    let bytes = read_vfs_gbk(&vfs, DECORATE_EFFECT_INFO_INI_PATH)
        .expect("DecorateEffectInfo.ini should exist in shipped PAKs");
    let map = parse_decorate_effect_info_ini(&bytes);
    assert!(
        !map.is_empty(),
        "parsed DecorateEffectInfo.ini should be non-empty"
    );
}
