use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use jx2_vfs::{
    FindFileMode, PakArchive, VfsConfig, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE,
};

const CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

#[test]
fn test_real_client_vfs_init_and_read() {
    if !Path::new(CLIENT_DIR).exists() {
        eprintln!("Bỏ qua test vì không tìm thấy thư mục: {CLIENT_DIR}");
        return;
    }

    let config = VfsConfig {
        root_dir: PathBuf::from(CLIENT_DIR),
        package_ini_name: String::from("package.ini"),
        find_mode: FindFileMode::DiskFirst,
    };

    let vfs = VirtualFileSystem::init(config).expect("Khởi tạo VFS từ Client thật thất bại");
    assert!(
        vfs.package_count() > 0,
        "VFS phải nạp được ít nhất 1 gói PAK từ package.ini"
    );
    println!(
        "Đã nạp thành công {} gói PAK từ package.ini",
        vfs.package_count()
    );

    // 1. Kiểm tra tồn tại tệp trong PAK
    assert!(vfs.exists(r"\settings\skill\skills.txt"));
    assert!(vfs.exists("settings/skill/skills.txt"));

    // 2. Đọc tệp trong PAK (update_c.pak ghi đè settings.pak, cung cấp bản 768,832 bytes)
    let skills_data = vfs
        .read_file("settings/skill/skills.txt")
        .expect("Đọc skills.txt từ VFS thất bại");
    assert_eq!(skills_data.len(), 768832);

    // 3. Đọc tệp rời ngoài ổ đĩa (ví dụ: package.ini)
    assert!(vfs.exists("package.ini"));
    let ini_str = vfs
        .read_to_string("package.ini")
        .expect("Đọc package.ini thất bại");
    assert!(ini_str.contains("[Package]"));

    // 4. Kiểm tra lấy kích thước tệp
    let size = vfs.get_file_size("settings/skill/skills.txt").unwrap();
    assert_eq!(size, 768832);
}

#[test]
fn test_disk_override_hierarchy() {
    let temp_dir = std::env::temp_dir().join("jx2_vfs_override_test");
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(temp_dir.join("settings")).unwrap();

    // 1. Tạo file rời trên đĩa
    let disk_file_path = temp_dir.join("settings").join("override_target.txt");
    fs::write(&disk_file_path, b"DATA_FROM_DISK").unwrap();

    // 2. Tạo một file PAK giả lập chứa cùng đường dẫn \settings\override_target.txt
    let pak_data = b"DATA_FROM_PAK";
    let hash = jx2_vfs::hash_virtual_path(r"\settings\override_target.txt");

    let u_size = pak_data.len() as u32;
    let data_offset = PAK_HEADER_SIZE as u32;
    let index_offset = data_offset + u_size;

    let mut buf = Vec::new();
    buf.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    buf.extend_from_slice(&1u32.to_le_bytes());
    buf.extend_from_slice(&index_offset.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&[0u8; 12]);
    buf.extend_from_slice(pak_data);
    buf.extend_from_slice(&hash.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&u_size.to_le_bytes());
    buf.extend_from_slice(&u_size.to_le_bytes());

    let archive = PakArchive::from_bytes(buf).unwrap();

    // 3. Kiểm tra chế độ DiskFirst: Ưu tiên đĩa
    let mut vfs_disk_first = VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst);
    vfs_disk_first.add_package(archive);

    let content_disk = vfs_disk_first
        .read_file(r"\settings\override_target.txt")
        .unwrap();
    assert_eq!(content_disk, b"DATA_FROM_DISK");

    // 4. Kiểm tra chế độ PakFirst: Ưu tiên PAK
    vfs_disk_first.set_find_mode(FindFileMode::PakFirst);
    let content_pak = vfs_disk_first
        .read_file(r"\settings\override_target.txt")
        .unwrap();
    assert_eq!(content_pak, b"DATA_FROM_PAK");

    // Dọn dẹp thư mục tạm
    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_multithreaded_concurrent_access() {
    if !Path::new(CLIENT_DIR).exists() {
        return;
    }

    let config = VfsConfig {
        root_dir: PathBuf::from(CLIENT_DIR),
        package_ini_name: String::from("package.ini"),
        find_mode: FindFileMode::DiskFirst,
    };

    let vfs = Arc::new(VirtualFileSystem::init(config).expect("Khởi tạo VFS thất bại"));

    let mut handles = Vec::new();
    for thread_id in 0..8 {
        let vfs_clone = Arc::clone(&vfs);
        let handle = thread::spawn(move || {
            for i in 0..20 {
                let data = vfs_clone
                    .read_file("settings/skill/skills.txt")
                    .expect("Đọc đa luồng skills.txt thất bại");
                assert_eq!(data.len(), 768832);

                let exists = vfs_clone.exists("settings/skill/skills.txt");
                assert!(exists);

                if i == 0 && thread_id == 0 {
                    let _ = vfs_clone.get_file_size("settings/skill/skills.txt");
                }
            }
        });
        handles.push(handle);
    }

    for h in handles {
        h.join().expect("Luồng kiểm thử gặp lỗi");
    }
}

#[test]
fn test_non_existent_file_returns_not_found() {
    let vfs = VirtualFileSystem::new(".", FindFileMode::DiskFirst);
    let res = vfs.read_file("settings/this_file_does_not_exist_at_all.ini");
    assert!(res.is_err());
}

#[test]
fn read_file_by_hash_honors_disk_first_and_pak_first() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let temp_dir = std::env::temp_dir().join(format!(
        "jx2_vfs_hash_index_test_{}_{}",
        std::process::id(),
        nonce
    ));
    let empty_temp_dir = std::env::temp_dir().join(format!(
        "jx2_vfs_hash_index_empty_{}_{}",
        std::process::id(),
        nonce
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    let _ = fs::remove_dir_all(&empty_temp_dir);

    fs::create_dir_all(temp_dir.join("settings")).unwrap();
    fs::create_dir_all(temp_dir.join("data")).unwrap();
    fs::create_dir_all(&empty_temp_dir).unwrap();

    fs::write(
        temp_dir.join("settings/override_hash.txt"),
        b"DATA_FROM_DISK",
    )
    .unwrap();
    fs::write(temp_dir.join("settings/disk_only.txt"), b"DISK_ONLY").unwrap();
    fs::write(temp_dir.join("settings/武器.txt"), b"GBK_DISK").unwrap();
    fs::write(temp_dir.join("data/ignored.txt"), b"IGNORED_DIR").unwrap();
    fs::write(temp_dir.join("settings/ignored.tmp"), b"IGNORED_TMP").unwrap();

    let hash_override = jx2_vfs::hash_virtual_path(r"\settings\override_hash.txt");
    let hash_disk_only = jx2_vfs::hash_virtual_path(r"\settings\disk_only.txt");
    let hash_ignored_dir = jx2_vfs::hash_virtual_path(r"\data\ignored.txt");
    let hash_ignored_tmp = jx2_vfs::hash_virtual_path(r"\settings\ignored.tmp");

    let pak_data = b"DATA_FROM_PAK";
    let u_size = pak_data.len() as u32;
    let data_offset = PAK_HEADER_SIZE as u32;
    let index_offset = data_offset + u_size;

    let mut buf = Vec::new();
    buf.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    buf.extend_from_slice(&1u32.to_le_bytes());
    buf.extend_from_slice(&index_offset.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&[0u8; 12]);
    buf.extend_from_slice(pak_data);
    buf.extend_from_slice(&hash_override.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&u_size.to_le_bytes());
    buf.extend_from_slice(&u_size.to_le_bytes());

    let archive = PakArchive::from_bytes(buf).unwrap();

    let mut vfs = VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst);
    vfs.add_package(archive);

    assert_eq!(
        vfs.read_file_by_hash(hash_override).unwrap(),
        b"DATA_FROM_DISK"
    );
    assert!(vfs.contains_hash(hash_override));
    assert_eq!(vfs.read_file_by_hash(hash_disk_only).unwrap(), b"DISK_ONLY");
    assert!(vfs.contains_hash(hash_disk_only));

    let norm_gbk = jx2_vfs::normalize_virtual_path(r"\settings\武器.txt");
    let (gbk_bytes, _, _) = encoding_rs::GBK.encode(&norm_gbk);
    let gbk_hash = jx2_vfs::hash_bytes(&gbk_bytes);
    assert_ne!(gbk_hash, jx2_vfs::hash_virtual_path(r"\settings\武器.txt"));
    assert!(vfs.contains_hash(gbk_hash));
    assert_eq!(vfs.read_file_by_hash(gbk_hash).unwrap(), b"GBK_DISK");

    assert!(!vfs.contains_hash(hash_ignored_dir));
    assert!(!vfs.contains_hash(hash_ignored_tmp));

    vfs.set_find_mode(FindFileMode::PakFirst);
    assert_eq!(
        vfs.read_file_by_hash(hash_override).unwrap(),
        b"DATA_FROM_PAK"
    );
    assert_eq!(vfs.read_file_by_hash(hash_disk_only).unwrap(), b"DISK_ONLY");

    vfs.set_root_dir(&empty_temp_dir);
    assert!(!vfs.contains_hash(hash_disk_only));

    let _ = fs::remove_dir_all(&temp_dir);
    let _ = fs::remove_dir_all(&empty_temp_dir);
}
