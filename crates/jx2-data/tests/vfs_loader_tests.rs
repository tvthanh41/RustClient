use jx2_data::{decode_text, load_ini_from_vfs, TableCache};
use jx2_vfs::Vfs;
use std::path::Path;
use std::sync::Arc;
use std::thread;

#[test]
fn test_encoding_tcvn3_decoding() {
    // 1. Nhạc (0xb9 là 'ạ' trong TCVN3)
    let b1 = b"Nh\xb9c";
    assert_eq!(decode_text(b1), "Nhạc");

    // 2. Biện Kinh (0xd6 là 'ệ' trong TCVN3)
    let b2 = b"Bi\xd6n Kinh";
    assert_eq!(decode_text(b2), "Biện Kinh");

    // 3. Thiếu Lâm (0xd5 là 'ế', 0xa9 là 'â')
    let b3 = b"Thi\xd5u L\xa9m";
    assert_eq!(decode_text(b3), "Thiếu Lâm");

    // 4. Chủng loại vật phẩm
    let b4 = b"Ch\xf1ng lo\xb9i v\xcbt ph\xc8m";
    assert_eq!(decode_text(b4), "Chủng loại vật phẩm");
}

#[test]
fn test_encoding_utf8_and_bom() {
    let plain_utf8 = "Võ Lâm Truyền Kỳ II - Tái Thiết Lập Bằng Rust";
    assert_eq!(decode_text(plain_utf8.as_bytes()), plain_utf8);

    // Chuỗi có UTF-8 BOM
    let mut with_bom = vec![0xEF, 0xBB, 0xBF];
    with_bom.extend_from_slice(plain_utf8.as_bytes());
    assert_eq!(decode_text(&with_bom), plain_utf8);
}

#[test]
fn test_vfs_load_ini_real_files() {
    let client_path = Path::new(r"D:\Games\Volam\Dev2021\Client2008");
    if !client_path.exists() {
        println!("Bỏ qua test_vfs_load_ini_real_files vì không tìm thấy Client2008");
        return;
    }

    let mut vfs = Vfs::default();
    vfs.set_root_dir(client_path);

    let config = load_ini_from_vfs(&vfs, "config.ini").expect("Nạp config.ini qua VFS");
    assert_eq!(config.get_int("Client", "FullScreen"), Some(0));
    assert_eq!(config.get_int("Client", "PaintFps"), Some(100));

    let package = load_ini_from_vfs(&vfs, "package.ini").expect("Nạp package.ini qua VFS");
    assert_eq!(package.get_str("Package", "Path", ""), r"\data");
}

#[test]
fn test_table_cache_hit_and_double_read() {
    let temp_dir = std::env::temp_dir().join("jx2_test_cache");
    let _ = std::fs::create_dir_all(&temp_dir);

    let tsv_content = "ID\tSkillName\tDamage\r\n\
                       101\tThieu Lam Con Phap\t350\r\n\
                       102\tVo Dang Kiem Phap\t420\r\n";
    let file_path = temp_dir.join("skills.txt");
    std::fs::write(&file_path, tsv_content).expect("Ghi file test skills.txt");

    let mut vfs = Vfs::default();
    vfs.set_root_dir(&temp_dir);

    let cache = TableCache::new();
    assert_eq!(cache.len(), 0);
    assert!(!cache.contains("skills.txt"));

    // Lần 1: Cache Miss -> Đọc từ VFS
    let doc1 = cache
        .get_or_load(&vfs, "skills.txt")
        .expect("Nạp lần 1 skills.txt");
    assert_eq!(doc1.row_count(), 2);
    assert_eq!(doc1.get_int_by_name(0, "Damage"), Some(350));
    assert_eq!(cache.len(), 1);
    assert!(cache.contains("skills.txt"));

    // Lần 2: Cache Hit -> Trả về con trỏ Arc có sẵn
    let doc2 = cache
        .get_or_load(&vfs, "skills.txt")
        .expect("Nạp lần 2 skills.txt");

    // Khẳng định con trỏ Arc trỏ tới cùng 1 vùng nhớ trên RAM
    assert!(
        Arc::ptr_eq(&doc1, &doc2),
        "Lần đọc thứ 2 phải trả về cùng 1 Arc instance từ bộ đệm!"
    );

    // Dọn dẹp
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_multithreaded_concurrent_table_cache() {
    let temp_dir = std::env::temp_dir().join("jx2_test_mt_cache");
    let _ = std::fs::create_dir_all(&temp_dir);

    let tsv_content = "Code\tValue\r\n\
                       Alpha\t100\r\n\
                       Beta\t200\r\n";
    let file_path = temp_dir.join("data_table.txt");
    std::fs::write(&file_path, tsv_content).expect("Ghi file data_table.txt");

    let mut vfs = Vfs::default();
    vfs.set_root_dir(&temp_dir);
    let shared_vfs = Arc::new(vfs);
    let shared_cache = Arc::new(TableCache::new());

    let mut handles = Vec::new();

    // Khởi chạy 8 threads cùng truy xuất bảng đồng thời
    for _ in 0..8 {
        let vfs_clone = shared_vfs.clone();
        let cache_clone = shared_cache.clone();

        let handle = thread::spawn(move || {
            for _ in 0..10 {
                let doc = cache_clone
                    .get_or_load(&vfs_clone, "data_table.txt")
                    .expect("Thread nạp table");
                assert_eq!(doc.get_int_by_name(1, "Value"), Some(200));
            }
        });
        handles.push(handle);
    }

    for h in handles {
        h.join().expect("Thread hoàn thành không panic");
    }

    assert_eq!(shared_cache.len(), 1);

    // Dọn dẹp
    let _ = std::fs::remove_dir_all(&temp_dir);
}
