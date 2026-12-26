# CHỈ MỤC NHIỆM VỤ: FEAT-09 (ÂM THANH SFX & NHẠC NỀN BGM)
## Thư Mục Quản Lý Chi Tiết Các Task Thuộc Feature 09

> **Metadata:**
> - **Mã Feature:** `FEAT-09`
> - **Tên Feature:** Hệ Thống Âm Thanh Hiệu Ứng (SFX) & Nhạc Nền (BGM)
> - **Tài liệu tham chiếu cấp cao:** [`docs/features/FEAT-09-AUDIO-ENGINE.md`](../../features/FEAT-09-AUDIO-ENGINE.md)
> - **Hồ sơ RE bắt buộc đọc kèm:** [`RE-FINDINGS.md`](RE-FINDINGS.md) — toàn bộ hash/VA/định dạng gốc
> - **Crate đích:** `crates/jx2-audio`
> - **Backend âm thanh:** **`kira 0.12.6`** (chốt 2026-11-07; `rodio` là dự phòng) — ẩn sau `trait AudioBackend`
> - **Module gốc Kingsoft:** `sound.dll` (95.744 bytes) — export duy nhất `CreateSoundShell`
> - **Tổng thời lượng ước tính:** `18.5 giờ (4 tasks)`

---

## 📋 Danh Sách Các Task Chi Tiết

| Mã Task | Giai Đoạn (Phase) | Tên Nhiệm Vụ | Thời Lượng | Ưu Tiên | Trạng Thái | File Đặc Tả & Living Log |
| :---: | :--- | :--- | :---: | :---: | :---: | :--- |
| **TASK-09-01** | Phase 1 | Khung crate `jx2-audio` + giải mã WAV/MP3 từ VFS + thiết bị âm thanh + phát nhạc nền | 5.0h | P2 | `[x] Completed` | [Task-09-01.md](Task-09-01.md) |
| **TASK-09-02** | Phase 1 | Kho SFX `SoundBank` + cache LRU + giới hạn voice (3/tên) + phát tức thì | 5.0h | P2 | `[x] Completed` | [Task-09-02.md](Task-09-02.md) |
| **TASK-09-03** | Phase 2 | Bộ trộn Mixer (Master/Music/SFX/Ambient) + thang 0..100 + fade/crossfade + lưu cấu hình | 4.5h | P2 | `[x] Completed` | [Task-09-03.md](Task-09-03.md) |
| **TASK-09-04** | Phase 3 | Không gian hoá 2D (pan + suy giảm theo khoảng cách) + bảng map→nhạc + `AudioSystem` facade | 4.0h | P2 | `[x] Completed` | [Task-09-04.md](Task-09-04.md) |
| **TASK-09-05** | Phase 4 | Positional SFX legacy calibration & live looping voice pan/volume updates | 3.0h | P1 | `[x] Completed` | [Task-09-05.md](Task-09-05.md) |

**Total:** 5 tasks · 21.5 hours · **5/5 completed (0 planned)**.

> **Trạng thái (2026-11-07):** FEAT-09 **đã hoàn tất và merge vào `main`** (merge commit `8b3465d`).
> `kira 0.12.6`; giải mã **876/876** entry `sound.pak`; nhạc nền + crossfade 2 slot; SFX preload **30/30**
> (kể cả GBK), 3 voice/tên + trần 32, cache LRU ghim; **Mixer 4 bus 0..100** + `UserData\audio.ini`;
> **không gian hoá 2D** + **map→nhạc** ([LIST] 54 / [MAP] 207, 0 hash thiếu); độ trễ phát **24,9 µs**.
> **120 test của crate xanh**, clippy sạch, `cargo test --workspace` xanh.

---

## 🧭 Phụ Thuộc & Ranh Giới

| Phụ thuộc | Vai trò trong FEAT-09 |
| :--- | :--- |
| **FEAT-01 (`jx2-vfs`)** ✅ | Đọc entry PAK theo hash, giải nén aPLib (`decompress_nrv2b`) và MultiFrame (`decompress_frame`) — FEAT-09 **chỉ tiêu thụ**, không sửa |
| **FEAT-03 (`jx2-data`)** ✅ | Parser INI/TSV để đọc `music_list.ini`, `sound_list.txt` |
| **FEAT-02 (`jx2-app`)** ✅ | Vòng lặp game — nơi gọi `AudioSystem::update(dt)` (Task-09-04 tích hợp) |
| **FEAT-11/13/15** (chưa làm) | Nơi **gọi** `PlaySfx` theo hoạt ảnh nhân vật/quái, UI click, chiến đấu. FEAT-09 chỉ cung cấp API + bảng dữ liệu, không tự phát |
| **FEAT-18** (Lua) | Bọc `AudioSystem` thành binding Lua (`PlaySound`, `PlayMusic`) — **ngoài phạm vi FEAT-09** |

---

## 🔑 Kết Luận RE Cốt Lõi (tóm tắt 1 phút)

1. `sound.dll` chỉ export **một** hàm `CreateSoundShell` trả về interface ảo **`ISoundShell` 12 phương thức** (Init / PlaySfx / StopSfx / SetSfxVolume / IsSfxPlaying / StopAllSfx / PlayMusic / StopMusic / SetMusicVolume / IsMusicPlaying / no-op / dtor).
2. **SFX**: mỗi tên âm thanh = 1 bộ **3 `IDirectSoundBuffer`** preload toàn bộ PCM vào RAM; phát = `SetCurrentPosition(0)` → `SetPan` → `SetVolume` → `Play(loop)`; **bỏ qua nếu volume ≤ -10000**.
3. **BGM**: MP3 giải mã nhúng (`KMp3Music`), stream double-buffer bằng thread riêng + 2 `IDirectSoundNotify`, `Play(LOOPING)`; **không crossfade** trong DLL.
4. **Không gian hoá**: `sound.dll` **không** có toạ độ/3D — chỉ nhận `pan [-10000..10000]` và `volume [-10000..0]`. Công thức khoảng cách nằm trong `z.exe` (bị Enigma) ⇒ **chưa xác định**, FEAT-09 tự thiết kế (ghi rõ `inferred`).
5. **Output gốc**: 22.050 Hz · 16-bit · stereo. Bản Rust dùng 48 kHz f32 (chất lượng cao hơn, tương thích WASAPI/ALSA/CoreAudio hiện đại).
6. **Dữ liệu**: 876 WAV (875 parse được, 644 nén aPLib) + 52 MP3 (19 nén MultiFrame); bảng `map→nhạc` nằm ở `\settings\music_list.ini` (hash `b5e0487a`), bảng SFX UI ở `\settings\sound_list.txt` (hash `dc56e8d3`), thang âm lượng **0..100** với 2 kênh độc lập (Music/Sound).

---

## 💡 Hướng Dẫn Cho AI Agent

- **Tiết kiệm token:** khi thực thi task nào, chỉ đọc duy nhất `Task-XX-YY.md` tương ứng + mục cần thiết trong `RE-FINDINGS.md`.
- **Không chạy lại RE:** mọi địa chỉ/hash/định dạng đã có trong `RE-FINDINGS.md`; nếu cần thêm thì ghi bổ sung vào đó (kèm evidence ID mới).
- **Quy trình bắt buộc:** tuân thủ `AGENTS.md` — hoàn thành AC → `cargo test` + `cargo clippy` → cập nhật mục 6 (bug log) → `[x]` trong file này và `MASTER_TASK_INDEX.md` → **DỪNG LẠI hỏi ý kiến người dùng trước khi sang task kế tiếp**.
- **Nguyên tắc kiểm thử offline:** mọi logic trộn/pan/volume phải test được **không cần card âm thanh** (backend `Null`) — CI không có thiết bị âm thanh.
