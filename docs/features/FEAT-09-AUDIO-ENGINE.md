# FEAT-09: Hệ Thống Âm Thanh Hiệu Ứng (SFX) & Nhạc Nền (BGM)
## Background Music Streamer, Positional 2D/3D SFX Engine & Audio Mixer

> **Metadata:**
> - **Mã tính năng:** `FEAT-09`
> - **Mức độ ưu tiên:** `P2 (Game Systems - Trải nghiệm người chơi)`
> - **Độ phức tạp:** `5/10`
> - **Tổng số session ước tính:** `3 sessions (~15 giờ)`
> - **Module gốc Kingsoft:** `sound.dll` (`CreateSoundShell`, DirectSound)
> - **Crate đích trong Rust:** `crates/jx2-audio`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Âm nhạc và hiệu ứng thính giác là linh hồn tạo nên không khí hào hùng, kiếm hiệp của Võ Lâm Truyền Kỳ 2:

1. **Bộ Phát Nhạc Nền Bất Đồng Bộ (Background Music - BGM Streamer):**
   - Nạp các bản nhạc `.mp3` hoặc `.ogg` từ `data/music.pak` hoặc thư mục `music/` ngoài đĩa.
   - Mỗi bản đồ gắn liền với một bản nhạc chủ đề (Theme Song) được định nghĩa trong cấu hình bản đồ: Ví dụ Biện Kinh hào hùng, Tương Dương bi tráng, Nga Mi thanh tịnh, chiến trường Tống Kim dồn dập.
   - Cơ chế Fade-in và Fade-out: Khi chuyển map hoặc vào hang động, bản nhạc cũ nhỏ dần trong 1.5 giây và bản nhạc mới to dần lên, tránh hiện tượng âm thanh bị cắt cụt đột ngột.
2. **Hệ Thống Hiệu Ứng Âm Thanh (Sound Effects - SFX Engine):**
   - Nạp các file âm thanh `.wav` từ `data/sound.pak`:
     - Tiếng bước chân (chạy trên cỏ, trên đá, lội nước).
     - Tiếng vũ khí chém vào không khí hoặc va chạm vào áo giáp.
     - Tiếng hú, tiếng thét của quái vật khi xuất hiện hoặc bị tiêu diệt.
     - Tiếng niệm chú, chưởng lực nổ tung của chiêu thức.
     - Tiếng giao diện: Bấm nút UI, mở hòm đồ, tiếng leng keng khi nhặt vàng hoặc ngọc.
3. **Không Gian Hóa Âm Thanh 2D/3D (Spatial Audio Attenuation):**
   - Vị trí phát ra âm thanh (tọa độ thế giới $X, Y$) được tính toán so với vị trí nhân vật chính:
     - Nguồn âm thanh ở bên trái/phải sẽ được phân luồng Stereo (Panning Left/Right) tương ứng.
     - Nguồn âm thanh ở xa sẽ nhỏ dần theo khoảng cách (Distance Attenuation), quá tầm nhìn (Off-screen) sẽ được tắt để tiết kiệm tài nguyên.
4. **Bộ Trộn Âm & Cấu Hình Âm Lượng (Audio Mixer):**
   - Điều chỉnh riêng biệt âm lượng Nhạc nền (Music Volume), Âm thanh hiệu ứng (SFX Volume) và Âm thanh môi trường (Ambient Volume) thông qua menu Tùy chọn (Esc).

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P2 (Trải nghiệm).** Không ảnh hưởng trực tiếp đến logic nhân vật hay mạng, nhưng cực kỳ quan trọng đối với trải nghiệm cảm xúc của game thủ.
- **Chiến lược đa nền tảng:**
  - `sound.dll` nguyên bản của Kingsoft sử dụng DirectSound (`dsound.dll`) của Microsoft Windows.
  - Crate `jx2-audio` sử dụng thư viện âm thanh đa nền tảng hiện đại **`kira`** hoặc **`rodio`**:
    - Chạy hoàn toàn trên luồng âm thanh riêng biệt (Audio Thread độc lập), tuyệt đối không bao giờ làm giật lag vòng lặp game.
    - Chạy native trên Windows (WASAPI), Linux (ALSA/PulseAudio/PipeWire) và macOS (CoreAudio).
    - Bộ nhớ đệm âm thanh (Audio Pool) tải trước các file SFX dùng nhiều để phát tức thì (0ms latency).

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-09.1: Trình Phát Nhạc Nền Bất Đồng Bộ (BGM Streamer & Crossfade)**
   - Giải mã luồng MP3/OGG trực tiếp từ bộ đệm VFS.
   - Lặp vô tận (Looping) mượt mà.
   - Hiệu ứng chuyển bài (Crossfade: giảm âm lượng bài cũ, tăng bài mới).
2. **SUB-09.2: Bộ Quản Lý & Phát Âm Thanh Hiệu Ứng (SFX Sound Bank)**
   - Nạp và giải mã file WAV 16-bit PCM.
   - Cơ chế tái sử dụng luồng âm thanh (Voice Stealing / Concurrency Limiting: không phát quá 16 âm thanh cùng 1 lúc để tránh méo tiếng).
3. **SUB-09.3: Không Gian Hóa Âm Thanh Theo Tọa Độ (Spatial 2D Panning)**
   - Tính toán khoảng cách Euclidean giữa nguồn phát âm và Camera.
   - Điều chỉnh tỷ lệ âm lượng Loa Trái / Loa Phải theo góc lệch.
4. **SUB-09.4: Bộ Trộn & Lưu Trữ Cấu Hình Âm Lượng (Audio Mixer & Persistence)**
   - Kênh tổng (Master), Kênh nhạc nền (Music), Kênh hiệu ứng (SFX).
   - Đọc và lưu cấu hình âm lượng vào `config.ini`.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-09-01: Khởi tạo Audio Engine đa nền tảng và phát nhạc nền BGM
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Tạo crate `jx2-audio`, khởi tạo backend âm thanh bằng `kira`, nạp và phát một file nhạc MP3 từ VFS.
- **Tài liệu tham chiếu:** Các file nhạc trong `data/music.pak` hoặc `music/`.
- **Đầu vào:** File nhạc `music/world01.mp3` (nhạc Biện Kinh).
- **Đầu ra:** File `crates/jx2-audio/src/engine.rs`, `crates/jx2-audio/src/bgm.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Khởi tạo thành công thiết bị âm thanh mặc định của hệ điều hành.
  - [ ] Phát nhạc nền trong chế độ stream bất đồng bộ, vòng lặp không bị khựng.
  - [ ] Hỗ trợ tạm dừng (Pause), tiếp tục (Resume) và chỉnh âm lượng.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-audio --example play_bgm
  ```

---

### TASK-09-02: Cài đặt SFX Sound Bank và Bộ Giải Mã WAV từ VFS
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Xây dựng kho lưu trữ âm thanh SFX, nạp trước các file âm thanh hay dùng (tiếng nút bấm, chém kiếm) vào RAM và phát tức thì.
- **Tài liệu tham chiếu:** Các file âm thanh trong `data/sound.pak`.
- **Đầu vào:** File `sound/ui/click.wav`, `sound/skill/sword_hit.wav`.
- **Đầu ra:** File `crates/jx2-audio/src/sfx.rs`, `crates/jx2-audio/src/wav_loader.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Phát đồng thời nhiều âm thanh SFX chồng lên nhau không bị rè hoặc vỡ tiếng.
  - [ ] Thời gian trễ từ khi gọi hàm `play_sfx` đến khi có âm thanh < 10 ms.
  - [ ] Giới hạn tối đa số âm thanh phát cùng lúc tránh tràn bộ đệm.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-audio --example play_sfx
  ```

---

### TASK-09-03: Cài đặt Không gian hóa âm thanh 2D & Bộ trộn Mixer
- **Thời lượng ước tính:** `4.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Tính toán tọa độ nguồn âm so với nhân vật để cân chỉnh âm lượng Stereo Trái/Phải và hoàn thiện Audio Mixer.
- **Tài liệu tham chiếu:** Hàm tính khoảng cách âm thanh trong `sound.dll`.
- **Đầu vào:** Tọa độ nguồn âm `(X, Y)` và tọa độ người nghe `(ListenerX, ListenerY)`.
- **Đầu ra:** File `crates/jx2-audio/src/spatial.rs`, `crates/jx2-audio/src/mixer.rs` và `crates/jx2-audio/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Nguồn âm bên trái phát rõ ở tai trái, nguồn âm bên phải phát rõ ở tai phải.
  - [ ] Đi ra xa nguồn âm thì âm lượng nhỏ dần và im lặng hẳn khi vượt bán kính thiết lập.
  - [ ] Cung cấp API tổng thể `AudioSystem` cho game client.
  - [ ] Xuất bản bản build alpha của crate `jx2-audio`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-audio
  ```

