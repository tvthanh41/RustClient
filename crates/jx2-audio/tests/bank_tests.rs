//! Test `SoundBank` (cache LRU + nạp từ VFS) — Task-09-02.
//!
//! Dùng dữ liệu thật của client 2021; tự bỏ qua nếu không có.

use std::{path::Path, sync::Arc};

use jx2_audio::bank::{parse_sound_list, SoundBank};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

const DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";

fn make_vfs() -> Option<(Arc<VirtualFileSystem>, std::path::PathBuf)> {
    let dir = std::path::PathBuf::from(DATA_DIR);
    if !dir.exists() {
        eprintln!("Bỏ qua: không có {DATA_DIR}");
        return None;
    }
    let mut vfs = VirtualFileSystem::new(&dir, FindFileMode::PakFirst);
    for pak in ["sound.pak", "settings.pak"] {
        let path = dir.join(pak);
        if path.exists() {
            vfs.load_package(&path).expect("nạp pak");
        }
    }
    Some((Arc::new(vfs), dir))
}

#[test]
fn loads_real_sound_list_and_preloads_all() {
    let Some((vfs, dir)) = make_vfs() else { return };
    if !dir.join("sound.pak").exists() {
        eprintln!("Bỏ qua: không có sound.pak");
        return;
    }

    let raw = vfs
        .read(r"\settings\sound_list.txt")
        .expect("đọc sound_list.txt");
    let entries = parse_sound_list(&raw);
    assert!(
        entries.len() >= 30,
        "sound_list.txt phải có ít nhất 30 dòng, thực tế {}",
        entries.len()
    );

    let mut bank = SoundBank::new(Arc::clone(&vfs), 256);
    let (selected, report) = bank.load_sound_list(&raw, &["Ui", "Game"]);

    println!(
        "sound_list: {} entry, chọn {} dòng [Ui]+[Game], nạp OK {} / lỗi {}",
        entries.len(),
        selected,
        report.success_count(),
        report.failed.len()
    );
    for (name, err) in &report.failed {
        println!("  LỖI {name}: {err}");
    }

    // AC-2: >= 28/30 tiếng UI+Game phải nạp được (kể cả 7 tiếng tên GBK).
    assert!(selected >= 30, "phải chọn đủ 30 dòng, thực tế {selected}");
    assert!(
        report.success_count() >= 28,
        "chỉ nạp được {}/{}",
        report.success_count(),
        selected
    );
    assert_eq!(bank.stats().loads as usize, report.success_count());
    assert!(bank.estimated_bytes() > 0);
}

#[test]
fn cache_hit_does_not_reload() {
    let Some((vfs, _dir)) = make_vfs() else {
        return;
    };
    let mut bank = SoundBank::new(vfs, 16);
    let name = r"\sound\sound_i008.wav";

    let first = bank.clip(name).expect("nạp lần 1");
    let second = bank.clip(name).expect("nạp lần 2");
    assert!(Arc::ptr_eq(&first, &second), "lần 2 phải lấy từ cache");
    let stats = bank.stats();
    assert_eq!(stats.loads, 1);
    assert_eq!(stats.misses, 1);
    assert_eq!(stats.hits, 1);
}

#[test]
fn lru_evicts_oldest_and_keeps_pinned() {
    let Some((vfs, _dir)) = make_vfs() else {
        return;
    };
    let mut bank = SoundBank::new(Arc::clone(&vfs), 2);

    // Nạp 3 clip khác nhau (mỗi clip là 1 tiếng UI nhỏ).
    let names = [
        r"\sound\sound_i001.wav",
        r"\sound\sound_i002.wav",
        r"\sound\sound_i003.wav",
    ];
    bank.clip(names[0]).expect("nạp 1");
    bank.clip(names[1]).expect("nạp 2");
    assert_eq!(bank.len(), 2);

    // Ghim clip đầu rồi nạp clip thứ 3 ⇒ phải đuổi clip thứ 2 (cũ nhất, không ghim).
    bank.pin(jx2_vfs::hash_virtual_path(names[0]));
    bank.clip(names[2]).expect("nạp 3");

    assert_eq!(bank.len(), 2, "không được vượt hạn mức");
    assert!(bank.contains(names[0]), "clip bị ghim phải còn");
    assert!(bank.contains(names[2]), "clip mới phải còn");
    assert!(!bank.contains(names[1]), "clip cũ không ghim phải bị đuổi");
    assert_eq!(bank.stats().evictions, 1);
    assert_eq!(bank.pinned_count(), 1);

    bank.unpin_all();
    assert_eq!(bank.pinned_count(), 0);
}

#[test]
fn zero_capacity_still_plays() {
    let Some((vfs, _dir)) = make_vfs() else {
        return;
    };
    let mut bank = SoundBank::new(vfs, 0);
    let clip = bank.clip(r"\sound\sound_i008.wav").expect("phải nạp được");
    assert!(clip.bytes > 0);
    // Mỗi lần gọi đều phải nạp lại vì cache hạn mức 0.
    bank.clip(r"\sound\sound_i008.wav").expect("lần 2");
    assert_eq!(bank.stats().loads, 2);
    assert_eq!(bank.len(), 0);
}

#[test]
fn missing_file_returns_not_found() {
    let Some((vfs, _dir)) = make_vfs() else {
        return;
    };
    let mut bank = SoundBank::new(vfs, 8);
    let err = bank
        .clip(r"\sound\khong_ton_tai_xyz.wav")
        .expect_err("phải lỗi");
    assert!(matches!(err, jx2_audio::AudioError::NotFound { .. }));
    assert_eq!(bank.stats().failures, 1);
}

#[test]
fn path_case_and_separators_are_normalised() {
    let Some((vfs, _dir)) = make_vfs() else {
        return;
    };
    let mut bank = SoundBank::new(vfs, 8);
    let a = bank.clip(r"\sound\sound_i008.wav").expect("nạp 1");
    let b = bank
        .clip(r"/SOUND/SOUND_I008.WAV")
        .expect("nạp 2 (khác hoa/thường + dấu /)");
    assert!(Arc::ptr_eq(&a, &b), "phải trùng cache sau chuẩn hoá");
}

#[test]
fn empty_directory_vfs_is_skippable() {
    // Test thuần: VFS rỗng vẫn tạo được bank (không panic).
    let vfs = Arc::new(VirtualFileSystem::new(
        Path::new("."),
        FindFileMode::PakFirst,
    ));
    let bank = SoundBank::new(vfs, 4);
    assert!(bank.is_empty());
    assert_eq!(bank.estimated_bytes(), 0);
}

#[test]
fn pak_entries_are_openable_via_bank_hash_lookup() {
    let Some((_vfs, dir)) = make_vfs() else {
        return;
    };
    let pak = PakArchive::open(dir.join("sound.pak")).expect("mở sound.pak");
    // Hash của \sound\sound_i008.wav phải tồn tại trong gói.
    assert!(pak.contains_hash(jx2_vfs::hash_virtual_path(r"\sound\sound_i008.wav")));
}
