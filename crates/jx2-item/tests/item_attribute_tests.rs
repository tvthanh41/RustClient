use jx2_item::{ItemAttributeTableError, ItemAttributeTables, WeaponEnhancementRow};
use jx2_vfs::{FindFileMode, Vfs};
use std::path::{Path, PathBuf};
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

fn write_attribute_fixture(root: &Path, weapon_enhance_tsv: &str) {
    let item_dir = root.join("settings").join("item");
    let enhance_dir = item_dir.join("enhance");
    std::fs::create_dir_all(&enhance_dir).expect("create enhance dir");
    std::fs::write(item_dir.join("item_attribute.txt"), "ID\tName\r\n")
        .expect("write item_attribute.txt");
    std::fs::write(enhance_dir.join("weapon_enhance.txt"), weapon_enhance_tsv)
        .expect("write weapon_enhance.txt");
}

#[test]
fn weapon_enhancement_schema_rejects_bad_rows() {
    // 1. Valid rows [10, 5, 5] and [20, 2, 2] load cleanly; level 20 is capped by the legacy 15-row limit.
    let valid_dir = TempDirGuard::new("jx2_attr_valid");
    write_attribute_fixture(
        &valid_dir.path,
        "EnhanceNum\tOutEnhance\tInterEnhance\r\n10\t5\t5\r\n20\t2\t2\r\n",
    );
    let valid_vfs = Vfs::new(&valid_dir.path, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&valid_vfs).expect("load valid enhancement table");
    assert_eq!(
        tables.weapon_enhancement(10),
        Some(WeaponEnhancementRow {
            out_enhance: 5,
            inter_enhance: 5,
        })
    );
    assert_eq!(tables.weapon_enhancement(20), None);
    assert_eq!(tables.weapon_enhancement(0), None);

    // 2. Missing InterEnhance column -> Schema { row: None, column: "InterEnhance", .. }
    let missing_col_dir = TempDirGuard::new("jx2_attr_missing_col");
    write_attribute_fixture(&missing_col_dir.path, "EnhanceNum\tOutEnhance\r\n10\t5\r\n");
    let missing_col_vfs = Vfs::new(&missing_col_dir.path, FindFileMode::DiskFirst);
    let err = ItemAttributeTables::from_vfs(&missing_col_vfs).expect_err("missing InterEnhance");
    assert!(
        matches!(
            err,
            ItemAttributeTableError::Schema {
                row: None,
                column: "InterEnhance",
                ..
            }
        ),
        "unexpected error: {err:?}"
    );

    // 3. Unparseable OutEnhance in data row 1 -> Schema { row: Some(1), column: "OutEnhance", .. }
    let bad_cell_dir = TempDirGuard::new("jx2_attr_bad_cell");
    write_attribute_fixture(
        &bad_cell_dir.path,
        "EnhanceNum\tOutEnhance\tInterEnhance\r\n10\tinvalid\t5\r\n",
    );
    let bad_cell_vfs = Vfs::new(&bad_cell_dir.path, FindFileMode::DiskFirst);
    let err = ItemAttributeTables::from_vfs(&bad_cell_vfs).expect_err("invalid OutEnhance");
    assert!(
        matches!(
            err,
            ItemAttributeTableError::Schema {
                row: Some(1),
                column: "OutEnhance",
                ..
            }
        ),
        "unexpected error: {err:?}"
    );

    // 4. Duplicate EnhanceNum = 10 in data row 2 -> Schema { row: Some(2), column: "EnhanceNum", .. }
    let dup_dir = TempDirGuard::new("jx2_attr_dup");
    write_attribute_fixture(
        &dup_dir.path,
        "EnhanceNum\tOutEnhance\tInterEnhance\r\n10\t5\t5\r\n10\t6\t6\r\n",
    );
    let dup_vfs = Vfs::new(&dup_dir.path, FindFileMode::DiskFirst);
    let err = ItemAttributeTables::from_vfs(&dup_vfs).expect_err("duplicate EnhanceNum");
    assert!(
        matches!(
            err,
            ItemAttributeTableError::Schema {
                row: Some(2),
                column: "EnhanceNum",
                ..
            }
        ),
        "unexpected error: {err:?}"
    );
}

#[test]
#[ignore]
fn selected_weapon_enhancement_rows_are_raw_terms() {
    let root = PathBuf::from(
        std::env::var("JX2_ITEM_TEST_CLIENT_ROOT")
            .expect("JX2_ITEM_TEST_CLIENT_ROOT must be set for ignored fixture tests"),
    );

    let mut vfs = Vfs::new(&root, FindFileMode::PakFirst);
    vfs.load_package(root.join("data").join("update_c.pak"))
        .expect("load update_c.pak");
    vfs.load_package(root.join("data").join("settings_c.pak"))
        .expect("load settings_c.pak");

    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load client attribute tables");
    assert_eq!(tables.weapon_enhancement(0), None);
    for level in 1..=15 {
        assert!(
            tables.weapon_enhancement(level).is_some(),
            "expected enhancement row for level {level}"
        );
    }
    for level in 16..=20 {
        assert_eq!(
            tables.weapon_enhancement(level),
            None,
            "expected legacy 15-row cap to hide level {level}"
        );
    }
    assert_eq!(
        tables.weapon_enhancement(10),
        Some(WeaponEnhancementRow {
            out_enhance: 5,
            inter_enhance: 5,
        })
    );
}
