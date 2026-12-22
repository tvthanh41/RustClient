use std::fs;
use std::path::{Path, PathBuf};

use jx2_vfs::{
    resolve_case_insensitive_rel_path, resolve_or_default_child, resolve_package_ini, FindFileMode,
    VfsConfig, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE,
};

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "jx2_vfs_ci_{name}_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_minimal_pak(path: &Path, virtual_path: &str, payload: &[u8]) {
    let hash = jx2_vfs::hash_virtual_path(virtual_path);
    let u_size = payload.len() as u32;
    let data_offset = PAK_HEADER_SIZE as u32;
    let index_offset = data_offset + u_size;
    let mut buf = Vec::new();
    buf.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    buf.extend_from_slice(&1u32.to_le_bytes());
    buf.extend_from_slice(&index_offset.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&[0u8; 12]);
    buf.extend_from_slice(payload);
    buf.extend_from_slice(&hash.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&u_size.to_le_bytes());
    buf.extend_from_slice(&u_size.to_le_bytes());
    fs::write(path, buf).expect("write minimal pak");
}

#[test]
fn resolve_case_insensitive_rel_path_splits_backslashes_and_matches_mixed_case() {
    let temp = TempDirGuard::new("rel_path");
    let nested = temp.path().join("Data").join("Ui");
    fs::create_dir_all(&nested).expect("create nested dir");
    let file_path = nested.join("MainMenu.ini");
    fs::write(&file_path, b"[Main]\n").expect("write test file");

    let resolved = resolve_case_insensitive_rel_path(temp.path(), r"\data\.\UI\mainmenu.ini")
        .expect("should resolve mixed-case backslash path");
    assert_eq!(resolved, file_path);

    let components: Vec<String> = resolved
        .strip_prefix(temp.path())
        .expect("strip temp prefix")
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    assert_eq!(components, vec!["Data", "Ui", "MainMenu.ini"]);
}

#[test]
fn vfs_init_loads_mixed_case_package_ini_and_pak_entries() {
    let temp = TempDirGuard::new("vfs_init");
    let data_dir = temp.path().join("Data");
    fs::create_dir_all(&data_dir).expect("create Data dir");

    write_minimal_pak(
        &data_dir.join("ui.pak"),
        r"\settings\ui\menu.ini",
        b"PAK_MENU_OK",
    );
    fs::write(
        temp.path().join("package.ini"),
        "[Package]\nPath=\\data\n0=Ui.pak\n",
    )
    .expect("write package.ini");

    let vfs = VirtualFileSystem::init(VfsConfig {
        root_dir: temp.path().to_path_buf(),
        package_ini_name: String::from("Package.INI"),
        find_mode: FindFileMode::DiskFirst,
    })
    .expect("init vfs with mixed-case package.ini and data dir");

    assert_eq!(vfs.package_count(), 1);
    assert_eq!(
        vfs.read_file("settings/ui/menu.ini")
            .expect("read pak entry"),
        b"PAK_MENU_OK"
    );

    // Missing data_dir in package.ini returns Ok with 0 packages.
    let missing_temp = TempDirGuard::new("vfs_missing_data");
    fs::write(
        missing_temp.path().join("package.ini"),
        "[Package]\nPath=\\nonexistent_data\n0=ui.pak\n",
    )
    .expect("write missing data package.ini");

    let empty_vfs = VirtualFileSystem::init(VfsConfig {
        root_dir: missing_temp.path().to_path_buf(),
        package_ini_name: String::from("package.ini"),
        find_mode: FindFileMode::DiskFirst,
    })
    .expect("missing data_dir should not fail VFS init");
    assert_eq!(empty_vfs.package_count(), 0);
}

#[test]
fn resolve_or_default_child_reuses_existing_directory_casing_for_writes() {
    let temp = TempDirGuard::new("or_default_child");
    let lower_dir = temp.path().join("userdata");
    fs::create_dir_all(&lower_dir).expect("create lowercase userdata");

    let resolved = resolve_or_default_child(temp.path(), "UserData");
    assert_eq!(resolved, lower_dir);
    assert_eq!(
        resolved.file_name().and_then(|n| n.to_str()),
        Some("userdata")
    );

    let fallback = resolve_or_default_child(&lower_dir, "audio.ini");
    assert_eq!(fallback, lower_dir.join("audio.ini"));
}

#[test]
fn resolve_package_ini_prefers_eopivip_and_returns_actual_filename() {
    let temp_both = TempDirGuard::new("ini_both");
    fs::write(temp_both.path().join("package.ini"), "[Package]\n").expect("write package.ini");
    fs::write(temp_both.path().join("eopivip.ini"), "[Package]\n").expect("write eopivip.ini");

    let (path, actual) =
        resolve_package_ini(temp_both.path()).expect("resolve_package_ini should find eopivip.ini");
    assert_eq!(path, temp_both.path().join("eopivip.ini"));
    assert_eq!(actual, "eopivip.ini");

    let temp_fallback = TempDirGuard::new("ini_pkg_only");
    fs::write(temp_fallback.path().join("PACKAGE.INI"), "[Package]\n").expect("write PACKAGE.INI");
    let (pkg_path, pkg_actual) = resolve_package_ini(temp_fallback.path())
        .expect("resolve_package_ini should fall back to PACKAGE.INI");
    assert_eq!(pkg_path, temp_fallback.path().join("PACKAGE.INI"));
    assert_eq!(pkg_actual, "PACKAGE.INI");

    let temp_empty = TempDirGuard::new("ini_empty");
    assert_eq!(resolve_package_ini(temp_empty.path()), None);
}

#[test]
fn package_ini_slot_order_resolves_existing_paks() {
    let temp = TempDirGuard::new("pak_slot_order");
    let data_dir = temp.path().join("Data");
    fs::create_dir_all(&data_dir).expect("create Data dir");
    for name in ["SHIINA.PAK", "Font.pak", "updatep_c.pak"] {
        fs::write(data_dir.join(name), b"pak").expect("write pak stub");
    }
    fs::write(
        temp.path().join("EopiVip.ini"),
        "[Package]\nPath=\\data\n15=UpdateP_c.pak\n2=missing.pak\n0=shiina.pak\n1=font.pak\n",
    )
    .expect("write EopiVip.ini");

    let resolved = jx2_vfs::resolve_pak_paths_from_ini(temp.path());
    let names: Vec<_> = resolved
        .iter()
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()))
        .collect();
    assert_eq!(names, vec!["SHIINA.PAK", "Font.pak", "updatep_c.pak"]);

    let empty = TempDirGuard::new("pak_slot_empty");
    assert!(jx2_vfs::resolve_pak_paths_from_ini(empty.path()).is_empty());

    let bad_dir = TempDirGuard::new("pak_slot_bad_dir");
    fs::write(
        bad_dir.path().join("EopiVip.ini"),
        "[Package]\nPath=\\nonexistent\n0=shiina.pak\n",
    )
    .expect("write bad EopiVip.ini");
    assert!(jx2_vfs::resolve_pak_paths_from_ini(bad_dir.path()).is_empty());
}

#[cfg(unix)]
#[test]
fn resolve_case_insensitive_child_matches_gbk_filename_on_unix() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let temp = TempDirGuard::new("gbk_child");
    let (cow, _, had_errors) = encoding_rs::GBK.encode("武器图形类型表.txt");
    assert!(!had_errors);
    let gbk_path = temp.path().join(OsString::from_vec(cow.into_owned()));
    fs::write(&gbk_path, b"gbk").expect("write gbk filename");

    assert_eq!(
        jx2_vfs::resolve_case_insensitive_child(temp.path(), "武器图形类型表.txt"),
        Some(gbk_path)
    );
    assert_eq!(
        jx2_vfs::resolve_case_insensitive_child(temp.path(), "missing.txt"),
        None
    );
}
