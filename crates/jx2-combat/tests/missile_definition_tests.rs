use std::path::PathBuf;

use jx2_combat::{CombatError, MissileTable};
use jx2_vfs::{FindFileMode, VfsConfig, VirtualFileSystem};

#[test]
fn missile_catalog_resolves_legacy_id_and_resource_phase() {
    // 1. Synthetic conflicting duplicate rows prove defs selects last occurrence
    //    and resources selects first occurrence.
    // 2. Blank DamageNumLimit yields -1.
    // 3. Definition 162 loads cleanly even when missle_res.txt has no row 162.
    let defs_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "1\tFirstDef\t0\t10\t20\t30\t0\t0\t1\t1\t2\t2\t0\t0\t0\t0\t5\n",
        "1\tLastDef\t2\t15\t60\t50\t1\t-1\t3\t4\t5\t6\t7\t8\t1\t1\t\n",
        "162\tNoResMissile\t1\t20\t0\t40\t0\t0\t2\t2\t4\t4\t0\t0\t1\t3\t12\n",
    );
    let res_tsv = concat!(
        "ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\t",
        "BlurNum\tBlurInterval\tLightRadius\tLightColor\n",
        "1\tfirst_fly.3e\tfirst_hit.3e\tfirst_vanish.3e\tfirst_fly.wav\tfirst_hit.wav\tfirst_vanish.wav\t2\t3\t50\t4294914560\n",
        "1\tsecond_fly.3e\tsecond_hit.3e\tsecond_vanish.3e\tsecond_fly.wav\tsecond_hit.wav\tsecond_vanish.wav\t9\t9\t99\t0\n",
    );

    let table = MissileTable::parse(defs_tsv.as_bytes(), res_tsv.as_bytes())
        .expect("valid synthetic table");
    assert_eq!(table.len(), 2);
    assert_eq!(table.res_len(), 1);

    let def1 = table.get_def(1).expect("missile 1 def");
    assert_eq!(def1.name_raw, b"LastDef");
    assert_eq!(def1.missile_type, 2);
    assert_eq!(def1.lifetime, 15);
    assert_eq!(def1.height, 60);
    assert_eq!(def1.speed, 50);
    assert_eq!(def1.z_speed, 1);
    assert_eq!(def1.z_acceleration, -1);
    assert_eq!(def1.collid_range_w, 3);
    assert_eq!(def1.collid_range_h, 4);
    assert_eq!(def1.damage_range_w, 5);
    assert_eq!(def1.damage_range_h, 6);
    assert_eq!(def1.param1, 7);
    assert_eq!(def1.param2, 8);
    assert_eq!(def1.auto_explode, 1);
    assert_eq!(def1.move_kind, 1);
    assert_eq!(def1.damage_num_limit, -1);

    let res1 = table.get_res(1).expect("missile 1 res");
    assert_eq!(res1.fly_sfx_raw, b"first_fly.3e");
    assert_eq!(res1.collision_sfx_raw, b"first_hit.3e");
    assert_eq!(res1.vanish_sfx_raw, b"first_vanish.3e");
    assert_eq!(res1.fly_sound_raw, b"first_fly.wav");
    assert_eq!(res1.collision_sound_raw, b"first_hit.wav");
    assert_eq!(res1.vanish_sound_raw, b"first_vanish.wav");
    assert_eq!(res1.blur_num, 2);
    assert_eq!(res1.blur_interval, 3);
    assert_eq!(res1.light_radius, 50);
    assert_eq!(res1.light_color_raw, b"4294914560");

    let def162 = table.get_def(162).expect("missile 162 def");
    assert_eq!(def162.damage_num_limit, 12);
    assert_eq!(table.get_res(162), None);

    // 2b. Invalid definition ID aborts with Err(CombatError::MalformedMissileTable { .. }).
    for bad_id in ["0", "-1", "65536", "not_a_number", ""] {
        let bad_tsv = format!("ID\tName\n{bad_id}\tBad\n");
        let err =
            MissileTable::parse_defs(bad_tsv.as_bytes()).expect_err("invalid missile ID must fail");
        assert!(
            matches!(err, CombatError::MalformedMissileTable { .. }),
            "unexpected error for id '{bad_id}': {err:?}"
        );
    }

    // 4. When ../Client-2021-Offline-Original/data/update_c.pak exists, validate real fixture.
    let client_dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../Client-2021-Offline-Original");
    if client_dir.join("data/update_c.pak").exists() {
        let vfs = VirtualFileSystem::init(VfsConfig {
            root_dir: client_dir,
            package_ini_name: "package.ini".to_string(),
            find_mode: FindFileMode::PakFirst,
        })
        .expect("init real client VFS");

        let real_table = MissileTable::from_vfs(&vfs).expect("load real missile tables from VFS");
        assert_eq!(real_table.len(), 478);
        assert_eq!(real_table.res_len(), 470);

        let m1 = real_table.get_def(1).expect("real missile 1");
        assert_eq!(m1.lifetime, 2);
        assert_eq!(m1.height, 1);
        assert_eq!(m1.speed, 0);
        assert_eq!(m1.move_kind, 0);
        assert_eq!(m1.damage_num_limit, -1);

        let m2 = real_table.get_def(2).expect("real missile 2");
        assert_eq!(m2.lifetime, 15);
        assert_eq!(m2.height, 60);
        assert_eq!(m2.speed, 50);
        assert_eq!(m2.move_kind, 1);
        assert_eq!(m2.damage_num_limit, -1);

        // Definition-only ID 162 has no resource row; resource-only ID 490 has no definition row.
        assert!(real_table.get_def(162).is_some());
        assert!(real_table.get_res(162).is_none());
        assert!(real_table.get_def(490).is_none());
        assert!(real_table.get_res(490).is_some());

        // Real resource row 1 loads and preserves raw non-UTF-8 GBK path bytes (M5).
        let real_res1 = real_table.get_res(1).expect("real missile 1 resource");
        assert_eq!(real_res1.light_radius, 50);
        assert_eq!(real_res1.light_color_raw, b"4294914560");
        assert!(!real_res1.collision_sfx_raw.is_empty());
        assert!(std::str::from_utf8(&real_res1.collision_sfx_raw).is_err());
        assert!(!real_res1.fly_sound_raw.is_empty());
        assert!(std::str::from_utf8(&real_res1.fly_sound_raw).is_err());
    }
}

#[test]
fn parse_resources_skips_invalid_ids_and_preserves_raw_gbk_bytes() {
    let mut defs_bytes =
        b"ID\tName\tType\tLifeTime\tHeight\tSpeed\tMoveKind\tDamageNumLimit\n".to_vec();
    let gbk_name = b"\xc4\xa7\xb9\xa5";
    defs_bytes.extend_from_slice(b"7\t");
    defs_bytes.extend_from_slice(gbk_name);
    defs_bytes.extend_from_slice(b"\t1\t10\t0\t20\t0\t\n");

    let mut res_bytes = b"ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\tBlurNum\tBlurInterval\tLightRadius\tLightColor\n".to_vec();
    let gbk_fly = b"\xb1\xbb\xbb\xf7\\fly.3e";
    let gbk_hit = b"\xb1\xbb\xbb\xf7\\hit.3e";
    let gbk_vanish = b"\xb1\xbb\xbb\xf7\\vanish.3e";
    let gbk_fly_snd = b"\xc6\xd5\xcd\xa8\\fly.wav";
    let gbk_hit_snd = b"\xc6\xd5\xcd\xa8\\hit.wav";
    let gbk_vanish_snd = b"\xc6\xd5\xcd\xa8\\vanish.wav";

    res_bytes.extend_from_slice(b"#comment\tignored\n");
    res_bytes.extend_from_slice(b"\tblank_id\n");
    res_bytes.extend_from_slice(b"0\tzero_id.3e\n");
    res_bytes.extend_from_slice(b"-5\tnegative_id.3e\n");
    res_bytes.extend_from_slice(b"65536\toverflow_id.3e\n");
    res_bytes.extend_from_slice(b"not_a_number\tnon_numeric.3e\n");
    res_bytes.extend_from_slice(b"7\t");
    res_bytes.extend_from_slice(gbk_fly);
    res_bytes.push(b'\t');
    res_bytes.extend_from_slice(gbk_hit);
    res_bytes.push(b'\t');
    res_bytes.extend_from_slice(gbk_vanish);
    res_bytes.push(b'\t');
    res_bytes.extend_from_slice(gbk_fly_snd);
    res_bytes.push(b'\t');
    res_bytes.extend_from_slice(gbk_hit_snd);
    res_bytes.push(b'\t');
    res_bytes.extend_from_slice(gbk_vanish_snd);
    res_bytes.extend_from_slice(b"\t4\t2\t120\t4294967295\n");
    res_bytes.extend_from_slice(b"7\tduplicate_ignored.3e\t\t\t\t\t\t99\t99\t999\t0\n");

    let table =
        MissileTable::parse(&defs_bytes, &res_bytes).expect("invalid resource IDs must be skipped");
    assert_eq!(table.len(), 1);
    assert_eq!(table.res_len(), 1);

    let def7 = table.get_def(7).expect("missile 7 def");
    assert_eq!(def7.name_raw, gbk_name);
    assert!(std::str::from_utf8(&def7.name_raw).is_err());

    let res7 = table.get_res(7).expect("missile 7 res");
    assert_eq!(res7.fly_sfx_raw, gbk_fly);
    assert!(std::str::from_utf8(&res7.fly_sfx_raw).is_err());
    assert_eq!(res7.collision_sfx_raw, gbk_hit);
    assert_eq!(res7.vanish_sfx_raw, gbk_vanish);
    assert_eq!(res7.fly_sound_raw, gbk_fly_snd);
    assert_eq!(res7.collision_sound_raw, gbk_hit_snd);
    assert_eq!(res7.vanish_sound_raw, gbk_vanish_snd);
    assert_eq!(res7.blur_num, 4);
    assert_eq!(res7.blur_interval, 2);
    assert_eq!(res7.light_radius, 120);
    assert_eq!(res7.light_color_raw, b"4294967295");
}
