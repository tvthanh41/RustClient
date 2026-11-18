//! Test bảng `map → nhạc` từ dữ liệu thật `\settings\music_list.ini` (Task-09-04, AC-6/AC-7).

use std::{collections::HashSet, path::PathBuf, sync::Arc};

use jx2_audio::map_music::{MusicTable, MUSIC_LIST_PATH};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

const DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";

fn vfs() -> Option<Arc<VirtualFileSystem>> {
    let dir = PathBuf::from(DATA_DIR);
    if !dir.exists() {
        eprintln!("Bỏ qua: không có {DATA_DIR}");
        return None;
    }
    let mut vfs = VirtualFileSystem::new(&dir, FindFileMode::PakFirst);
    for pak in ["settings.pak", "settings_c.pak", "music.pak"] {
        let path = dir.join(pak);
        if path.exists() {
            vfs.load_package(&path).expect("nạp pak");
        }
    }
    Some(Arc::new(vfs))
}

#[test]
fn parses_real_music_list() {
    let Some(vfs) = vfs() else { return };
    let table = MusicTable::from_vfs(&vfs).expect("phải đọc được");
    println!(
        "music_list.ini: [LIST] {} bài, [MAP] {} dòng",
        table.list_len(),
        table.map_len()
    );
    assert!(table.list_len() >= 50, "LIST quá ít: {}", table.list_len());
    assert!(table.map_len() >= 180, "MAP quá ít: {}", table.map_len());
    assert!(!table.is_empty());
}

#[test]
fn known_map_to_music_pairs() {
    let Some(vfs) = vfs() else { return };
    let table = MusicTable::from_vfs(&vfs).expect("đọc bảng");

    let cases = [
        (100u32, r"\music\xiangcun22k.mp3"),
        (152, r"\music\mpmingjiao.mp3"),
        (303, r"\music\piaoyi44k.mp3"),
        (851, r"\music\jiehun.mp3"),
        (1100, r"\music\Music340.mp3"),
    ];
    for (map_id, expected) in cases {
        let entry = table
            .music_for_map(map_id)
            .unwrap_or_else(|| panic!("map {map_id} phải có nhạc"));
        assert_eq!(entry.path, expected, "map {map_id}");
    }

    assert!(table.music_for_map(9_999).is_none(), "map lạ ⇒ None");
    assert!(
        table.music_for_map(103).is_some(),
        "map 103 (Đông Hải) có nhạc"
    );
}

#[test]
fn every_distinct_music_hash_exists_in_music_pak_and_every_map_resolves() {
    let Some(vfs) = vfs() else { return };
    let table = MusicTable::from_vfs(&vfs).expect("đọc bảng");
    let pak = PakArchive::open(PathBuf::from(DATA_DIR).join("music.pak")).expect("mở music.pak");

    let mut hashes = HashSet::new();
    let mut missing = Vec::new();
    let mut unresolved = Vec::new();

    for map_id in table.map_ids() {
        match table.music_for_map(map_id) {
            None => unresolved.push((map_id, table.map_index(map_id))),
            Some(entry) => {
                if hashes.insert(entry.hash) && !pak.contains_hash(entry.hash) {
                    missing.push((map_id, entry.path.clone(), entry.hash));
                }
            }
        }
    }

    println!(
        "Số bài khác nhau được tham chiếu: {} / {} map",
        hashes.len(),
        table.map_len()
    );
    assert!(
        missing.is_empty(),
        "hash không có trong music.pak: {missing:?}"
    );
    assert!(
        unresolved.is_empty(),
        "map trỏ tới index không tồn tại: {unresolved:?}"
    );
    assert!(
        hashes.len() >= 15,
        "quá ít bài được tham chiếu: {}",
        hashes.len()
    );
}

#[test]
fn gbk_track_names_hash_correctly() {
    let Some(vfs) = vfs() else { return };
    let table = MusicTable::from_vfs(&vfs).expect("đọc bảng");
    let pak = PakArchive::open(PathBuf::from(DATA_DIR).join("music.pak")).expect("mở music.pak");

    // Các bài có tên CJK (GBK) — phải giữ byte gốc để băm ra hash có trong PAK.
    let mut gbk_found = 0;
    for map_id in 0..10_000u32 {
        let Some(entry) = table.music_for_map(map_id) else {
            continue;
        };
        let is_non_ascii = entry.raw_path.iter().any(|&b| b >= 0x80);
        if is_non_ascii {
            gbk_found += 1;
            assert!(
                pak.contains_hash(entry.hash),
                "hash GBK không khớp: map {map_id} {:?}",
                entry.raw_path
            );
        }
    }
    assert!(gbk_found > 0, "phải có ít nhất một bài tên GBK");
    println!("Số map dùng bài tên GBK: {gbk_found}");
}

#[test]
fn path_is_normalised_with_leading_backslash() {
    let Some(vfs) = vfs() else { return };
    let table = MusicTable::from_vfs(&vfs).expect("đọc bảng");
    for map_id in 0..10_000u32 {
        if let Some(entry) = table.music_for_map(map_id) {
            assert!(
                entry.raw_path.starts_with(b"\\"),
                "đường dẫn phải có '\\' đầu: {:?}",
                entry.raw_path
            );
            assert_eq!(entry.hash, jx2_vfs::hash_bytes(&entry.raw_path));
        }
    }
}

#[test]
fn missing_config_returns_not_found() {
    let vfs = Arc::new(VirtualFileSystem::new(
        std::path::Path::new("."),
        FindFileMode::PakFirst,
    ));
    let err = MusicTable::from_vfs(&vfs).expect_err("phải lỗi");
    assert!(
        matches!(err, jx2_audio::AudioError::NotFound { .. }),
        "kỳ vọng NotFound, nhận {err:?}"
    );
}

#[test]
fn constant_is_the_documented_path() {
    assert_eq!(MUSIC_LIST_PATH, r"\settings\music_list.ini");
}
