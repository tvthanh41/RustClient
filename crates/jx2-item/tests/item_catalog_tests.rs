use jx2_data::{load_tab_bytes_from_vfs, tcvn3_to_utf8, DataError};
use jx2_item::{ItemCatalog, ItemCatalogError, ItemKey};
use jx2_vfs::{FindFileMode, Vfs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), id));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn make_row(cols: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for (idx, col) in cols.iter().enumerate() {
        if idx > 0 {
            out.push(b'\t');
        }
        out.extend_from_slice(col);
    }
    out.extend_from_slice(b"\r\n");
    out
}

#[test]
fn catalog_applies_verified_row_policy() {
    // 1. Missing tables yield an empty catalog without error.
    let empty_dir = TempDirGuard::new("jx2_item_empty");
    let empty_vfs = Vfs::new(&empty_dir.path, FindFileMode::DiskFirst);
    let empty_catalog = ItemCatalog::from_vfs(&empty_vfs).expect("missing tables are optional");
    assert!(empty_catalog.is_empty());

    // 2. Synthetic weapon + usable tables verify skip, first-wins, raw col 19 bytes, and key components.
    let synth_dir = TempDirGuard::new("jx2_item_synth");
    let settings_dir = synth_dir.path.join("settings");
    let item_dir = settings_dir.join("item");
    std::fs::create_dir_all(&item_dir).expect("create item dir");

    let mut weapon_bytes = Vec::new();
    // Header line 1
    weapon_bytes.extend_from_slice(b"Name\tGenre\tDetail\tParticular\r\n");
    // Explanatory row with empty col 1 (skipped)
    weapon_bytes.extend_from_slice(b"\t0\t0\t99\t10\t20\r\n");

    let mut cols_first: Vec<&[u8]> = vec![b""; 20];
    cols_first[0] = b"FirstSword";
    cols_first[1] = b"0";
    cols_first[2] = b"0";
    cols_first[3] = b"1";
    cols_first[4] = b"35";
    cols_first[5] = b"100";
    cols_first[7] = b"40";
    cols_first[14] = b"5";
    // Non-UTF-8 raw bytes in col 19
    cols_first[18] = b"\\spr\\item\\\xff\xfe.spr";
    weapon_bytes.extend_from_slice(&make_row(&cols_first));

    // Duplicate key (0, 0, 1) with different fields — must be ignored (first wins)
    let mut cols_dup: Vec<&[u8]> = vec![b""; 20];
    cols_dup[0] = b"SecondSword";
    cols_dup[1] = b"0";
    cols_dup[2] = b"0";
    cols_dup[3] = b"1";
    cols_dup[4] = b"999";
    cols_dup[5] = b"999";
    cols_dup[7] = b"999";
    cols_dup[14] = b"99";
    weapon_bytes.extend_from_slice(&make_row(&cols_dup));

    // Keys differing in detail and particular must not collide
    let mut cols_detail: Vec<&[u8]> = vec![b""; 20];
    cols_detail[0] = b"DetailSword";
    cols_detail[1] = b"0";
    cols_detail[2] = b"1";
    cols_detail[3] = b"1";
    weapon_bytes.extend_from_slice(&make_row(&cols_detail));

    let mut cols_part: Vec<&[u8]> = vec![b""; 20];
    cols_part[0] = b"PartSword";
    cols_part[1] = b"0";
    cols_part[2] = b"0";
    cols_part[3] = b"2";
    weapon_bytes.extend_from_slice(&make_row(&cols_part));

    std::fs::write(item_dir.join("weapon.txt"), &weapon_bytes).expect("write weapon.txt");

    let mut usable_bytes = Vec::new();
    usable_bytes.extend_from_slice(b"Name\tGenre\tDetail\tParticular\r\n");
    // Same (detail=0, particular=1) but genre=1 must not collide with (0, 0, 1)
    usable_bytes.extend_from_slice(b"UsableHerb\t1\t0\t1\t2\t50\t999\r\n");
    std::fs::write(item_dir.join("usable.txt"), &usable_bytes).expect("write usable.txt");

    let vfs = Vfs::new(&synth_dir.path, FindFileMode::DiskFirst);
    let catalog = ItemCatalog::from_vfs(&vfs).expect("load synthetic catalog");

    assert_eq!(catalog.len(), 4);
    assert!(catalog
        .get(ItemKey {
            genre: 0,
            detail: 0,
            particular: 99,
        })
        .is_none());

    let first = catalog
        .get(ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        })
        .expect("first (0, 0, 1)");
    assert_eq!(first.name(), "FirstSword");
    assert_eq!(first.weight(), Some(35));
    assert_eq!(first.price(), Some(100));
    assert_eq!(first.durability(), Some(40));
    assert_eq!(first.required_level(), Some(5));
    assert_eq!(first.stack_cap(), None);
    assert_eq!(
        first.resource_path(),
        Some(b"\\spr\\item\\\xff\xfe.spr".as_slice())
    );

    let detail_diff = catalog
        .get(ItemKey {
            genre: 0,
            detail: 1,
            particular: 1,
        })
        .expect("distinct detail");
    assert_eq!(detail_diff.name(), "DetailSword");

    let part_diff = catalog
        .get(ItemKey {
            genre: 0,
            detail: 0,
            particular: 2,
        })
        .expect("distinct particular");
    assert_eq!(part_diff.name(), "PartSword");

    let usable = catalog
        .get(ItemKey {
            genre: 1,
            detail: 0,
            particular: 1,
        })
        .expect("distinct genre");
    assert_eq!(usable.name(), "UsableHerb");
    assert_eq!(usable.weight(), Some(2));
    assert_eq!(usable.price(), Some(50));
    assert_eq!(usable.stack_cap(), Some(999));
    assert_eq!(usable.durability(), None);
    assert_eq!(usable.required_level(), None);

    // 3. Corrupted AES-encrypted table propagates DecryptionFailed inside ItemCatalogError::Table
    std::fs::write(
        settings_dir.join("xx_config.ini"),
        "[Main]\r\nSwitch=1\r\n[FilePath_X]\r\nX_1=\\settings\\item\\weapon.txt\r\nCount=1\r\n",
    )
    .expect("write xx_config.ini");
    std::fs::write(item_dir.join("weapon.txt"), b"NOT_VALID_HEX_CIPHERTEXT")
        .expect("write corrupt weapon.txt");

    let err = ItemCatalog::from_vfs(&vfs).expect_err("corrupt AES table must fail");
    match err {
        ItemCatalogError::Table { path, source } => {
            assert_eq!(path, r"\settings\item\weapon.txt");
            assert!(matches!(source, DataError::DecryptionFailed(_)));
        }
        other => panic!("unexpected error variant: {other:?}"),
    }
}

#[test]
#[ignore]
fn selected_profile_loads_composite_item_keys() {
    let root = PathBuf::from(
        std::env::var("JX2_ITEM_TEST_CLIENT_ROOT")
            .expect("JX2_ITEM_TEST_CLIENT_ROOT must be set for ignored profile tests"),
    );
    let mut vfs = Vfs::new(&root, FindFileMode::PakFirst);
    vfs.load_package(root.join("data").join("update_c.pak"))
        .expect("load update_c.pak");
    vfs.load_package(root.join("data").join("settings_c.pak"))
        .expect("load settings_c.pak");

    let catalog = ItemCatalog::from_vfs(&vfs).expect("load selected profile catalog");

    let weapon = catalog
        .get(ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        })
        .expect("weapon (0, 0, 1)");
    assert_eq!(weapon.weight(), Some(35));
    assert_eq!(weapon.price(), Some(1));
    assert_eq!(weapon.durability(), Some(40));
    assert_eq!(weapon.required_level(), Some(1));

    let cloth = catalog
        .get(ItemKey {
            genre: 0,
            detail: 100,
            particular: 1,
        })
        .expect("cloth (0, 100, 1)");
    assert_eq!(cloth.weight(), Some(10));
    assert_eq!(cloth.price(), Some(1));
    assert_eq!(cloth.durability(), Some(80));

    assert!(catalog
        .get(ItemKey {
            genre: 0,
            detail: 102,
            particular: 1,
        })
        .is_some());

    let usable_1 = catalog
        .get(ItemKey {
            genre: 1,
            detail: 2,
            particular: 1,
        })
        .expect("usable (1, 2, 1)");
    assert_eq!(usable_1.price(), Some(2));
    assert_eq!(usable_1.stack_cap(), Some(999));

    let usable_2 = catalog
        .get(ItemKey {
            genre: 1,
            detail: 0,
            particular: 125,
        })
        .expect("usable (1, 0, 125)");
    assert_eq!(usable_2.stack_cap(), Some(9999));
}

#[test]
#[ignore]
fn lower_profile_loads_plaintext_weapon() {
    let root = PathBuf::from(
        std::env::var("JX2_ITEM_TEST_CLIENT_ROOT")
            .expect("JX2_ITEM_TEST_CLIENT_ROOT must be set for ignored profile tests"),
    );
    let mut vfs = Vfs::new(&root, FindFileMode::PakFirst);
    vfs.load_package(root.join("data").join("settings.pak"))
        .expect("load settings.pak");
    vfs.load_package(root.join("data").join("settings_c.pak"))
        .expect("load settings_c.pak");

    let catalog = ItemCatalog::from_vfs(&vfs).expect("load lower profile catalog");
    let weapon = catalog
        .get(ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        })
        .expect("weapon (0, 0, 1)");
    assert_eq!(weapon.weight(), Some(35));
    assert_eq!(weapon.price(), Some(1));
    assert_eq!(weapon.durability(), Some(40));
    assert_eq!(weapon.required_level(), Some(1));
}

#[test]
fn t1_branch_schemas_and_surface_exclusion() {
    let synth_dir = TempDirGuard::new("jx2_item_t1_branches");
    let item_dir = synth_dir.path.join("settings").join("item");
    std::fs::create_dir_all(&item_dir).expect("create item dir");

    let mut left_pearl_bytes = Vec::new();
    left_pearl_bytes.extend_from_slice(b"Name\tGenre\tDetail\tParticular\r\n");
    let mut lp_cols: Vec<&[u8]> = vec![b""; 20];
    lp_cols[0] = b"LeftPearl";
    lp_cols[1] = b"0";
    lp_cols[2] = b"122";
    lp_cols[3] = b"1";
    lp_cols[7] = b"999";
    lp_cols[14] = b"80";
    left_pearl_bytes.extend_from_slice(&make_row(&lp_cols));
    std::fs::write(item_dir.join("left_pearl.txt"), &left_pearl_bytes)
        .expect("write left_pearl.txt");

    let mut armory_bytes = Vec::new();
    armory_bytes.extend_from_slice(b"Name\tGenre\tDetail\tParticular\r\n");
    let mut armory_cols: Vec<&[u8]> = vec![b""; 20];
    armory_cols[0] = b"ArmoryPiece";
    armory_cols[1] = b"0";
    armory_cols[2] = b"113";
    armory_cols[3] = b"1";
    armory_cols[7] = b"50";
    armory_cols[14] = b"75";
    armory_bytes.extend_from_slice(&make_row(&armory_cols));
    std::fs::write(item_dir.join("armory.txt"), &armory_bytes).expect("write armory.txt");

    let mut gem_bytes = Vec::new();
    gem_bytes.extend_from_slice(b"Name\tGenre\tDetail\tParticular\r\n");
    let mut gem_cols: Vec<&[u8]> = vec![b""; 10];
    gem_cols[0] = b"RubyGem";
    gem_cols[1] = b"2";
    gem_cols[2] = b"22";
    gem_cols[3] = b"1";
    gem_cols[6] = b"99";
    gem_bytes.extend_from_slice(&make_row(&gem_cols));
    std::fs::write(item_dir.join("gem.txt"), &gem_bytes).expect("write gem.txt");

    let mut surface_bytes = Vec::new();
    surface_bytes.extend_from_slice(b"Name\tGenre\tDetail\tParticular\r\n");
    surface_bytes.extend_from_slice(b"SurfaceRow\t0\t200\t99\r\n");
    std::fs::write(item_dir.join("surface.txt"), &surface_bytes).expect("write surface.txt");

    let vfs = Vfs::new(&synth_dir.path, FindFileMode::DiskFirst);
    let catalog = ItemCatalog::from_vfs(&vfs).expect("load T1 branch fixture");

    assert_eq!(catalog.len(), 3);
    assert!(!catalog.is_empty());

    let left_pearl = catalog
        .get(ItemKey {
            genre: 0,
            detail: 122,
            particular: 1,
        })
        .expect("left_pearl (0, 122, 1)");
    assert_eq!(left_pearl.durability(), Some(100));
    assert_eq!(left_pearl.required_level(), Some(80));
    assert_eq!(left_pearl.stack_cap(), None);

    let armory = catalog
        .get(ItemKey {
            genre: 0,
            detail: 113,
            particular: 1,
        })
        .expect("armory (0, 113, 1)");
    assert_eq!(armory.durability(), None);
    assert_eq!(armory.required_level(), Some(75));
    assert_eq!(armory.stack_cap(), None);

    let gem = catalog
        .get(ItemKey {
            genre: 2,
            detail: 22,
            particular: 1,
        })
        .expect("gem (2, 22, 1)");
    assert_eq!(gem.stack_cap(), Some(99));
    assert_eq!(gem.durability(), None);
    assert_eq!(gem.required_level(), None);

    assert!(catalog
        .get(ItemKey {
            genre: 0,
            detail: 200,
            particular: 99,
        })
        .is_none());
}

#[test]
#[ignore]
fn selected_profile_loads_all_29_t1_tables() {
    let root = PathBuf::from(
        std::env::var("JX2_ITEM_TEST_CLIENT_ROOT")
            .expect("JX2_ITEM_TEST_CLIENT_ROOT must be set for ignored profile tests"),
    );

    let mut update_vfs = Vfs::new(&root, FindFileMode::PakFirst);
    update_vfs
        .load_package(root.join("data").join("update_c.pak"))
        .expect("load update_c.pak");
    update_vfs
        .load_package(root.join("data").join("settings_c.pak"))
        .expect("load settings_c.pak");
    let update_catalog = ItemCatalog::from_vfs(&update_vfs).expect("load update_c+settings_c");
    assert_eq!(update_catalog.len(), 24_555);

    let mut lower_vfs = Vfs::new(&root, FindFileMode::PakFirst);
    lower_vfs
        .load_package(root.join("data").join("settings.pak"))
        .expect("load settings.pak");
    lower_vfs
        .load_package(root.join("data").join("settings_c.pak"))
        .expect("load settings_c.pak");
    let lower_catalog = ItemCatalog::from_vfs(&lower_vfs).expect("load settings+settings_c");
    assert_eq!(lower_catalog.len(), 23_085);
}

#[test]
#[ignore]
fn selected_profile_col20_headers_and_descriptions() {
    const ALL_29_TABLES: [&str; 29] = [
        r"\settings\item\book.txt",
        r"\settings\item\cloth.txt",
        r"\settings\item\cap.txt",
        r"\settings\item\weapon.txt",
        r"\settings\item\shoe.txt",
        r"\settings\item\horse.txt",
        r"\settings\item\usable.txt",
        r"\settings\item\other.txt",
        r"\settings\item\stone.txt",
        r"\settings\item\ring.txt",
        r"\settings\item\fu.txt",
        r"\settings\item\quest.txt",
        r"\settings\item\jue.txt",
        r"\settings\item\gu_matrix.txt",
        r"\settings\item\gu_insect.txt",
        r"\settings\item\pet_book.txt",
        r"\settings\item\cixiu.txt",
        r"\settings\item\pet.txt",
        r"\settings\item\cape.txt",
        r"\settings\item\foot.txt",
        r"\settings\item\badge.txt",
        r"\settings\item\gem.txt",
        r"\settings\item\skill_app.txt",
        r"\settings\item\gang_tokens.txt",
        r"\settings\item\ornament.txt",
        r"\settings\item\armory.txt",
        r"\settings\item\plate_item.txt",
        r"\settings\item\activity_item.txt",
        r"\settings\item\left_pearl.txt",
    ];

    let root = PathBuf::from(
        std::env::var("JX2_ITEM_TEST_CLIENT_ROOT")
            .expect("JX2_ITEM_TEST_CLIENT_ROOT must be set for ignored profile tests"),
    );
    let mut vfs = Vfs::new(&root, FindFileMode::PakFirst);
    vfs.load_package(root.join("data").join("update_c.pak"))
        .expect("load update_c.pak");
    vfs.load_package(root.join("data").join("settings_c.pak"))
        .expect("load settings_c.pak");

    for path in ALL_29_TABLES {
        let bytes = load_tab_bytes_from_vfs(&vfs, path)
            .unwrap_or_else(|e| panic!("load {path} for col[20] header check: {e}"));
        let first_line = bytes
            .split(|&b| b == b'\n')
            .next()
            .expect("non-empty header line");
        let first_line = first_line.strip_suffix(b"\r").unwrap_or(first_line);
        let cols: Vec<&[u8]> = first_line.split(|&b| b == b'\t').collect();
        let header_20 = cols
            .get(20)
            .map(|c| tcvn3_to_utf8(c).trim().to_string())
            .unwrap_or_default();
        assert_eq!(
            header_20, "Thuyết minh",
            "table {path} col[20] header mismatch"
        );
    }

    let catalog = ItemCatalog::from_vfs(&vfs).expect("load selected profile catalog");

    // Non-empty decoded descriptions across genres (0 equipment/ring/book, 1 usable, 2 jue).
    for (label, key) in [
        (
            "cap (0, 103, 1)",
            ItemKey {
                genre: 0,
                detail: 103,
                particular: 1,
            },
        ),
        (
            "ring (0, 102, 1)",
            ItemKey {
                genre: 0,
                detail: 102,
                particular: 1,
            },
        ),
        (
            "usable (1, 0, 1)",
            ItemKey {
                genre: 1,
                detail: 0,
                particular: 1,
            },
        ),
        (
            "jue (2, 6, 1)",
            ItemKey {
                genre: 2,
                detail: 6,
                particular: 1,
            },
        ),
    ] {
        let desc = catalog
            .get(key)
            .unwrap_or_else(|| panic!("missing {label}"))
            .description()
            .unwrap_or_else(|| panic!("{label} must expose non-empty description"));
        assert!(!desc.is_empty(), "{label} description must be non-empty");
        assert!(
            !desc.contains('?'),
            "{label} description must not contain '?' replacement: {desc:?}"
        );
    }

    // Blank col[20] cells remain None (verified against the first data row of gem.txt).
    let gem_bytes = load_tab_bytes_from_vfs(&vfs, r"\settings\item\gem.txt").expect("load gem.txt");
    let first_gem_key = gem_bytes
        .split(|&b| b == b'\n')
        .skip(1)
        .map(|raw| raw.strip_suffix(b"\r").unwrap_or(raw))
        .find_map(|line| {
            let cols: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
            if cols.len() < 4 || cols[0..4].iter().any(|c| c.is_empty()) {
                return None;
            }
            Some(ItemKey {
                genre: std::str::from_utf8(cols[1]).ok()?.trim().parse().ok()?,
                detail: std::str::from_utf8(cols[2]).ok()?.trim().parse().ok()?,
                particular: std::str::from_utf8(cols[3]).ok()?.trim().parse().ok()?,
            })
        })
        .expect("first valid gem.txt row");
    let gem = catalog
        .get(first_gem_key)
        .expect("first gem.txt row in catalog");
    assert_eq!(gem.description(), None);
}

#[test]
fn usable_txt_classifies_hp_vs_mp_and_antidote_medicines() {
    let client_root = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    assert!(
        client_root.exists(),
        "real client folder missing: {}",
        client_root.display()
    );

    let mut vfs = Vfs::new(client_root, FindFileMode::PakFirst);
    vfs.load_package(client_root.join("data").join("update_c.pak"))
        .expect("load update_c.pak");
    vfs.load_package(client_root.join("data").join("settings_c.pak"))
        .expect("load settings_c.pak");

    let catalog = ItemCatalog::from_vfs(&vfs).expect("load real item catalog");

    for particular in [1u16, 12, 32] {
        let tmpl = catalog
            .get(ItemKey {
                genre: 1,
                detail: 0,
                particular,
            })
            .unwrap_or_else(|| panic!("missing HP medicine (1, 0, {particular})"));
        assert!(
            tmpl.restores_life(),
            "(1, 0, {particular}) ({}) should restore life",
            tmpl.name()
        );
    }
    assert!(
        !catalog
            .get(ItemKey {
                genre: 1,
                detail: 0,
                particular: 1,
            })
            .expect("missing HP medicine (1, 0, 1)")
            .restores_mana(),
        "(1, 0, 1) must not restore mana"
    );

    for particular in [7u16, 12, 32] {
        let tmpl = catalog
            .get(ItemKey {
                genre: 1,
                detail: 0,
                particular,
            })
            .unwrap_or_else(|| panic!("missing MP medicine (1, 0, {particular})"));
        assert!(
            tmpl.restores_mana(),
            "(1, 0, {particular}) ({}) should restore mana",
            tmpl.name()
        );
    }

    for particular in [7u16, 17, 27] {
        let tmpl = catalog
            .get(ItemKey {
                genre: 1,
                detail: 0,
                particular,
            })
            .unwrap_or_else(|| panic!("missing non-HP medicine (1, 0, {particular})"));
        assert!(
            !tmpl.restores_life(),
            "(1, 0, {particular}) ({}) must not restore life",
            tmpl.name()
        );
    }

    for particular in [17u16, 27] {
        let tmpl = catalog
            .get(ItemKey {
                genre: 1,
                detail: 0,
                particular,
            })
            .unwrap_or_else(|| panic!("missing non-MP medicine (1, 0, {particular})"));
        assert!(
            !tmpl.restores_mana(),
            "(1, 0, {particular}) ({}) must not restore mana",
            tmpl.name()
        );
    }
}

fn load_original_client_catalog() -> ItemCatalog {
    let client_root = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    assert!(
        client_root.exists(),
        "real client folder missing: {}",
        client_root.display()
    );

    let mut vfs = Vfs::new(client_root, FindFileMode::PakFirst);
    vfs.load_package(client_root.join("data").join("update_c.pak"))
        .expect("load update_c.pak");
    vfs.load_package(client_root.join("data").join("settings_c.pak"))
        .expect("load settings_c.pak");

    ItemCatalog::from_vfs(&vfs).expect("load real item catalog")
}

#[test]
fn armor_template_exposes_defense_pair() {
    let catalog = load_original_client_catalog();

    let cloth = catalog
        .get(ItemKey {
            genre: 0,
            detail: 100,
            particular: 1,
        })
        .expect("real cloth (0, 100, 1)");
    let (outer, _inner) = cloth
        .defense()
        .expect("cloth (0, 100, 1) must expose defense pair");
    assert!(
        outer > 0,
        "expected positive outer defense on cloth (0, 100, 1), got {outer}"
    );

    // Synthetic check covering all guarded armor details (100 | 101 | 103), empty col[8],
    // and non-armor tables that must ignore col[8].
    let mut synth = ItemCatalog::default();
    let mut buf = Vec::new();
    buf.extend_from_slice(b"Name\tGenre\tDetail\tParticular\r\n");

    let mut cap_cols: Vec<&[u8]> = vec![b""; 21];
    cap_cols[0] = b"GuardCap";
    cap_cols[1] = b"0";
    cap_cols[2] = b"103";
    cap_cols[3] = b"10";
    cap_cols[8] = b"25;17";
    buf.extend_from_slice(&make_row(&cap_cols));

    let mut shoe_cols: Vec<&[u8]> = vec![b""; 21];
    shoe_cols[0] = b"GuardShoe";
    shoe_cols[1] = b"0";
    shoe_cols[2] = b"101";
    shoe_cols[3] = b"10";
    shoe_cols[8] = b"12;9";
    buf.extend_from_slice(&make_row(&shoe_cols));

    let mut empty_def_cloth: Vec<&[u8]> = vec![b""; 21];
    empty_def_cloth[0] = b"EmptyDefCloth";
    empty_def_cloth[1] = b"0";
    empty_def_cloth[2] = b"100";
    empty_def_cloth[3] = b"11";
    buf.extend_from_slice(&make_row(&empty_def_cloth));

    let mut weapon_cols: Vec<&[u8]> = vec![b""; 21];
    weapon_cols[0] = b"WeaponNotArmor";
    weapon_cols[1] = b"0";
    weapon_cols[2] = b"0";
    weapon_cols[3] = b"10";
    weapon_cols[8] = b"99;88";
    buf.extend_from_slice(&make_row(&weapon_cols));

    let mut ring_cols: Vec<&[u8]> = vec![b""; 21];
    ring_cols[0] = b"RingNotArmor";
    ring_cols[1] = b"0";
    ring_cols[2] = b"102";
    ring_cols[3] = b"10";
    ring_cols[8] = b"50;40";
    buf.extend_from_slice(&make_row(&ring_cols));

    synth.parse_table_bytes(&buf);

    assert_eq!(
        synth
            .get(ItemKey {
                genre: 0,
                detail: 103,
                particular: 10,
            })
            .expect("cap")
            .defense(),
        Some((25, 17))
    );
    assert_eq!(
        synth
            .get(ItemKey {
                genre: 0,
                detail: 101,
                particular: 10,
            })
            .expect("shoe")
            .defense(),
        Some((12, 9))
    );
    assert_eq!(
        synth
            .get(ItemKey {
                genre: 0,
                detail: 100,
                particular: 11,
            })
            .expect("empty defense cloth")
            .defense(),
        None
    );
    assert_eq!(
        synth
            .get(ItemKey {
                genre: 0,
                detail: 0,
                particular: 10,
            })
            .expect("weapon")
            .defense(),
        None
    );
    assert_eq!(
        synth
            .get(ItemKey {
                genre: 0,
                detail: 102,
                particular: 10,
            })
            .expect("ring")
            .defense(),
        None
    );
}

#[test]
fn left_pearl_template_has_no_defense() {
    let mut catalog = ItemCatalog::default();
    let mut buf = Vec::new();
    buf.extend_from_slice(b"Name\tGenre\tDetail\tParticular\r\n");

    let mut lp_cols: Vec<&[u8]> = vec![b""; 21];
    lp_cols[0] = b"LeftPearl";
    lp_cols[1] = b"0";
    lp_cols[2] = b"122";
    lp_cols[3] = b"1";
    lp_cols[8] = b"7";
    lp_cols[10] = b"3";
    lp_cols[13] = b"5";
    lp_cols[20] = b"  Pearl flavor text  ";
    buf.extend_from_slice(&make_row(&lp_cols));

    catalog.parse_table_bytes(&buf);

    let pearl = catalog
        .get(ItemKey {
            genre: 0,
            detail: 0x7a,
            particular: 1,
        })
        .expect("left_pearl (0, 0x7a, 1)");
    assert_eq!(pearl.pearl_group_5c(), Some(7));
    assert_eq!(pearl.pearl_special_64(), Some(3));
    assert_eq!(pearl.pearl_type_60(), Some(5));
    assert_eq!(pearl.defense(), None);
    assert_eq!(pearl.description(), Some("Pearl flavor text"));
}

#[test]
fn equipment_template_exposes_description() {
    let catalog = load_original_client_catalog();

    for (label, key) in [
        (
            "cap (0, 103, 1)",
            ItemKey {
                genre: 0,
                detail: 103,
                particular: 1,
            },
        ),
        (
            "ring (0, 102, 1)",
            ItemKey {
                genre: 0,
                detail: 102,
                particular: 1,
            },
        ),
        (
            "usable (1, 0, 1)",
            ItemKey {
                genre: 1,
                detail: 0,
                particular: 1,
            },
        ),
        (
            "jue (2, 6, 1)",
            ItemKey {
                genre: 2,
                detail: 6,
                particular: 1,
            },
        ),
    ] {
        let tmpl = catalog.get(key).unwrap_or_else(|| panic!("real {label}"));
        let desc = tmpl
            .description()
            .unwrap_or_else(|| panic!("{label} must expose non-empty description"));
        assert!(!desc.is_empty());
        assert!(
            !desc.contains('?'),
            "decoded {label} description must not contain '?' replacement: {desc:?}"
        );
    }

    // Synthetic checks: col[20] decoded and trimmed across all genres; blank and missing cells stay None.
    let mut synth = ItemCatalog::default();
    let mut buf = Vec::new();
    buf.extend_from_slice(b"Name\tGenre\tDetail\tParticular\r\n");

    let mut weapon_cols: Vec<&[u8]> = vec![b""; 21];
    weapon_cols[0] = b"TestBlade";
    weapon_cols[1] = b"0";
    weapon_cols[2] = b"2";
    weapon_cols[3] = b"1";
    weapon_cols[20] = b"  Sharp blade  ";
    buf.extend_from_slice(&make_row(&weapon_cols));

    let mut blank_cap_cols: Vec<&[u8]> = vec![b""; 21];
    blank_cap_cols[0] = b"BlankDescCap";
    blank_cap_cols[1] = b"0";
    blank_cap_cols[2] = b"103";
    blank_cap_cols[3] = b"2";
    blank_cap_cols[20] = b"   ";
    buf.extend_from_slice(&make_row(&blank_cap_cols));

    let mut short_cols: Vec<&[u8]> = vec![b""; 10];
    short_cols[0] = b"MissingDescItem";
    short_cols[1] = b"0";
    short_cols[2] = b"103";
    short_cols[3] = b"3";
    buf.extend_from_slice(&make_row(&short_cols));

    let mut ring_cols: Vec<&[u8]> = vec![b""; 21];
    ring_cols[0] = b"JadeRing";
    ring_cols[1] = b"0";
    ring_cols[2] = b"102";
    ring_cols[3] = b"1";
    ring_cols[8] = b"50;40";
    ring_cols[20] = b"  Jade ring flavor  ";
    buf.extend_from_slice(&make_row(&ring_cols));

    let mut book_cols: Vec<&[u8]> = vec![b""; 21];
    book_cols[0] = b"SecretBook";
    book_cols[1] = b"0";
    book_cols[2] = b"107";
    book_cols[3] = b"1";
    book_cols[20] = b"  Secret martial manual  ";
    buf.extend_from_slice(&make_row(&book_cols));

    let mut usable_cols: Vec<&[u8]> = vec![b""; 21];
    usable_cols[0] = b"HealingHerb";
    usable_cols[1] = b"1";
    usable_cols[2] = b"0";
    usable_cols[3] = b"1";
    usable_cols[20] = b"  Restores vitality  ";
    buf.extend_from_slice(&make_row(&usable_cols));

    let mut jue_cols: Vec<&[u8]> = vec![b""; 21];
    jue_cols[0] = b"AppendixPage";
    jue_cols[1] = b"2";
    jue_cols[2] = b"6";
    jue_cols[3] = b"1";
    jue_cols[20] = b"  Book appendix note  ";
    buf.extend_from_slice(&make_row(&jue_cols));

    synth.parse_table_bytes(&buf);

    assert_eq!(
        synth
            .get(ItemKey {
                genre: 0,
                detail: 2,
                particular: 1,
            })
            .expect("weapon")
            .description(),
        Some("Sharp blade")
    );
    assert_eq!(
        synth
            .get(ItemKey {
                genre: 0,
                detail: 103,
                particular: 2,
            })
            .expect("blank cap")
            .description(),
        None
    );
    assert_eq!(
        synth
            .get(ItemKey {
                genre: 0,
                detail: 103,
                particular: 3,
            })
            .expect("missing col[20] cap")
            .description(),
        None
    );
    let ring = synth
        .get(ItemKey {
            genre: 0,
            detail: 102,
            particular: 1,
        })
        .expect("ring");
    assert_eq!(ring.description(), Some("Jade ring flavor"));
    assert_eq!(ring.defense(), None);
    assert_eq!(
        synth
            .get(ItemKey {
                genre: 0,
                detail: 0x6b,
                particular: 1,
            })
            .expect("book")
            .description(),
        Some("Secret martial manual")
    );
    assert_eq!(
        synth
            .get(ItemKey {
                genre: 1,
                detail: 0,
                particular: 1,
            })
            .expect("usable")
            .description(),
        Some("Restores vitality")
    );
    assert_eq!(
        synth
            .get(ItemKey {
                genre: 2,
                detail: 6,
                particular: 1,
            })
            .expect("jue")
            .description(),
        Some("Book appendix note")
    );
}

#[test]
fn script_column_23_sets_has_script() {
    let catalog = load_original_client_catalog();
    for particular in [40, 39] {
        let row = catalog
            .get(ItemKey {
                genre: 0,
                detail: 200,
                particular,
            })
            .expect("real cloth row");
        assert!(row.has_script());
    }

    let mut synth = ItemCatalog::default();
    let mut buf = Vec::new();
    buf.extend_from_slice(b"Name\tGenre\tDetail\tParticular\r\n");

    let mut scripted_cols: Vec<&[u8]> = vec![b""; 24];
    scripted_cols[0] = b"ScriptedItem";
    scripted_cols[1] = b"0";
    scripted_cols[2] = b"7";
    scripted_cols[3] = b"1";
    scripted_cols[23] = br"\script\x.lua";
    buf.extend_from_slice(&make_row(&scripted_cols));

    let mut blank_cols: Vec<&[u8]> = vec![b""; 24];
    blank_cols[0] = b"BlankScriptItem";
    blank_cols[1] = b"0";
    blank_cols[2] = b"7";
    blank_cols[3] = b"2";
    blank_cols[23] = b"   ";
    buf.extend_from_slice(&make_row(&blank_cols));

    let mut short_cols: Vec<&[u8]> = vec![b""; 10];
    short_cols[0] = b"ShortRowItem";
    short_cols[1] = b"0";
    short_cols[2] = b"7";
    short_cols[3] = b"3";
    buf.extend_from_slice(&make_row(&short_cols));

    synth.parse_table_bytes(&buf);

    assert!(synth
        .get(ItemKey {
            genre: 0,
            detail: 7,
            particular: 1,
        })
        .unwrap()
        .has_script());
    assert!(!synth
        .get(ItemKey {
            genre: 0,
            detail: 7,
            particular: 2,
        })
        .unwrap()
        .has_script());
    assert!(!synth
        .get(ItemKey {
            genre: 0,
            detail: 7,
            particular: 3,
        })
        .unwrap()
        .has_script());
}

#[test]
fn book_table_parses_primary_and_secondary_skill_tokens_positionally() {
    let mut synth = ItemCatalog::default();
    let mut buf = Vec::new();
    buf.extend_from_slice(b"Name\tGenre\tDetail\tParticular\tC4\tC5\tC6\tSkillID\r\n");

    let mut both: Vec<&[u8]> = vec![b""; 10];
    both[0] = b"TwoSkillMain";
    both[1] = b"0";
    both[2] = b"107";
    both[3] = b"1";
    both[7] = b"30235;30236";
    buf.extend_from_slice(&make_row(&both));

    let mut empty_primary: Vec<&[u8]> = vec![b""; 10];
    empty_primary[0] = b"EmptyPrimarySub";
    empty_primary[1] = b"0";
    empty_primary[2] = b"112";
    empty_primary[3] = b"2";
    empty_primary[7] = b";30236";
    buf.extend_from_slice(&make_row(&empty_primary));

    let mut zero_primary: Vec<&[u8]> = vec![b""; 10];
    zero_primary[0] = b"ZeroPrimarySub";
    zero_primary[1] = b"0";
    zero_primary[2] = b"112";
    zero_primary[3] = b"3";
    zero_primary[7] = b"0;30236";
    buf.extend_from_slice(&make_row(&zero_primary));

    synth.parse_table_bytes(&buf);

    let t1 = synth
        .get(ItemKey {
            genre: 0,
            detail: 107,
            particular: 1,
        })
        .unwrap();
    assert_eq!(t1.miji_skill_id(), Some(30235));
    assert_eq!(t1.miji_secondary_skill_id(), Some(30236));

    let t2 = synth
        .get(ItemKey {
            genre: 0,
            detail: 112,
            particular: 2,
        })
        .unwrap();
    assert_eq!(t2.miji_skill_id(), None);
    assert_eq!(t2.miji_secondary_skill_id(), Some(30236));

    let t3 = synth
        .get(ItemKey {
            genre: 0,
            detail: 112,
            particular: 3,
        })
        .unwrap();
    assert_eq!(t3.miji_skill_id(), Some(0));
    assert_eq!(t3.miji_secondary_skill_id(), Some(30236));
}
