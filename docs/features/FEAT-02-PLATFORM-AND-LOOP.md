# FEAT-02: Khởi Tạo Cửa Sổ & Vòng Lặp Game Loop Đa Nền Tảng
## Platform Windowing, Event Dispatching & Dual-Rate Game Loop

> **Metadata:**
> - **Mã tính năng:** `FEAT-02`
> - **Mức độ ưu tiên:** `P0 (Critical - Bắt buộc làm trước)`
> - **Độ phức tạp:** `6/10`
> - **Tổng số session ước tính:** `3 sessions (~15 giờ)`
> - **Module gốc Kingsoft:** `z.exe` (`WinMain`, `CreateWindowExA`, `PeekMessageA`, Game Timer)
> - **Crate đích trong Rust:** `crates/jx2-app`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Phân hệ khởi tạo ứng dụng và điều phối vòng lặp (Application Lifecycle & Game Loop) là bộ khung điều khiển toàn bộ thời gian hoạt động của client:

1. **Khởi tạo cửa sổ:** Thay thế các lời gọi API Win32 độc quyền (`RegisterClassEx`, `CreateWindowExA`, `DefWindowProc`) bằng một tầng trừu tượng cửa sổ đa nền tảng (`winit`). Cửa sổ có thể cấu hình độ phân giải (800x600, 1024x768, 1280x720, Fullscreen, Borderless Window) thông qua tệp cấu hình `config.ini`.
2. **Vòng lặp kép (Dual-Rate Game Loop):**
   - **Nhịp mô phỏng logic cố định (Fixed Timestep 18 TPS):** Kế thừa đúng tần số chu kỳ game gốc của Kingsoft (18 nhịp logic/giây, mỗi nhịp cách nhau ~55.55 ms). Toàn bộ tính toán di chuyển, hồi chiêu, suy giảm máu/mana, đạn đạo và kiểm tra sự kiện đều chạy trên nhịp này để đảm bảo đồng bộ hoàn hảo với GameServer.
   - **Nhịp đồ họa linh hoạt (Variable Render Framerate):** Tách rời hoàn toàn khỏi nhịp logic, hỗ trợ 60 FPS, 120 FPS, 144 FPS hoặc Uncapped FPS với VSync để hình ảnh di chuyển mượt mà tuyệt đối mà không làm tua nhanh tốc độ nhân vật.
3. **Bắt và phân phối sự kiện ngoại vi:** Thu thập sự kiện bàn phím (keydown, keyup, char), chuột (move, click trái/phải/giữa, cuộn bánh xe, kéo thả), sự kiện mất tiêu điểm (focus loss) và thay đổi kích thước cửa sổ (resize).

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P0 (Bắt buộc).** Nếu không có cửa sổ và vòng lặp, ứng dụng không thể hiển thị và không thể tương tác.
- **Chiến lược đa nền tảng:**
  - Tệp nhị phân gốc của Kingsoft bị bó chết vào Windows do sử dụng trực tiếp Win32 Message Loop.
  - Sử dụng thư viện `winit` tiêu chuẩn trong hệ sinh thái Rust: Tự động chạy mượt mà trên **Windows (Win32), Linux (X11 & Wayland), và macOS (Cocoa/Metal)**.
  - Tách bạch rõ ràng giữa tầng thu nhận sự kiện OS (`EventPump`) và tầng phân phối logic game (`InputManager`).

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-02.1: Quản Lý Cửa Sổ & Cấu Hình Màn Hình**
   - Đọc cấu hình hiển thị từ `config.ini` (`[Client] FullScreen=1`, `PaintFps=100`, v.v.).
   - Tạo cửa sổ với kích thước tùy biến, chế độ có viền / không viền / toàn màn hình.
   - Xử lý phóng to, thu nhỏ và thay đổi tỷ lệ hiển thị (DPI scaling).
2. **SUB-02.2: Hệ Thống Vòng Lặp Kép (Dual-Rate Game Loop Engine)**
   - Bộ đếm thời gian độ phân giải cao (`std::time::Instant`).
   - Bộ tích lũy thời gian dư (Time Accumulator) để chạy logic cố định 18 TPS.
   - Nội suy vị trí chuyển động giữa 2 nhịp logic để vẽ đồ họa siêu mượt ở FPS cao.
3. **SUB-02.3: Bộ Thu Thập & Chuẩn Hóa Sự Kiện Chuột / Phím**
   - Bắt sự kiện phím ấn và ánh xạ sang mã phím ảo thống nhất (`VirtualKeyCode`).
   - Bắt tọa độ chuột theo pixel cửa sổ và tính toán tỷ lệ co giãn khi phóng to màn hình.
   - Bắt ký tự gõ văn bản tiếng Việt từ bộ gõ gõ ngoài (IME / Unikey).

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-02-01: Tạo cửa sổ ứng dụng đa nền tảng và nạp config.ini
- **Thời lượng ước tính:** `3.5 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Tạo crate `jx2-app`, khởi tạo cửa sổ đồ họa bằng `winit`, đọc thông số độ phân giải và chế độ hiển thị từ `config.ini`.
- **Tài liệu tham chiếu:** `config.ini` trong `Client-2021-Offline-Original`.
- **Đầu vào:** File `config.ini`.
- **Đầu ra:** File `crates/jx2-app/src/window.rs`, `crates/jx2-app/src/config.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Đọc đúng các khóa `FullScreen`, `PaintFps` trong `config.ini`.
  - [ ] Cửa sổ hiển thị lên màn hình với tiêu đề "Võ Lâm Truyền Kỳ 2 - Rust Client".
  - [ ] Bấm nút đóng cửa sổ (X) tắt chương trình an toàn, không rò rỉ tiến trình.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-app --example open_window
  ```

---

### TASK-02-02: Cài đặt Dual-Rate Game Loop (18 TPS Fixed + Variable Render)
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Xây dựng vòng lặp game tách biệt giữa logic tick (18 nhịp/giây) và render frame (uncapped / VSync).
- **Tài liệu tham chiếu:** Đoạn mã tính thời gian vòng lặp trong `z.exe`.
- **Đầu vào:** Struct cấu hình vòng lặp.
- **Đầu ra:** File `crates/jx2-app/src/game_loop.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Kiểm tra số lần gọi hàm `tick()` luôn đạt trung bình 18.0 lần/giây bất kể FPS render là 60 hay 144.
  - [ ] Tính toán chính xác hệ số nội suy thời gian `alpha = remainder / tick_duration` trong khoảng `[0.0, 1.0]`.
  - [ ] Cơ chế bù trễ khi giật lag (Spiral of Death protection: giới hạn tối đa 5 tick logic mỗi frame render).
  - [ ] Unit test đo đạc tần số vòng lặp chạy ổn định qua 10,000 vòng lặp.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-app --test loop_tests
  ```

---

### TASK-02-03: Xây dựng bộ điều phối sự kiện ngoại vi (Input Event Pipeline)
- **Thời lượng ước tính:** `4.0 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Chuẩn hóa toàn bộ sự kiện bàn phím, chuột từ `winit` thành các `AppEvent` gửi vào kênh hàng đợi không khóa để logic game tiêu thụ.
- **Tài liệu tham chiếu:** Bảng mã phím Win32 và cấu trúc thông điệp trong `DawnUI`.
- **Đầu vào:** Sự kiện `winit::event::WindowEvent`.
- **Đầu ra:** File `crates/jx2-app/src/input.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Bắt chính xác tọa độ chuột X, Y và các nút chuột (Trái, Phải, Giữa).
  - [ ] Bắt chính xác phím nhấn, phím nhả, tổ hợp phím `Ctrl`, `Alt`, `Shift`.
  - [ ] Tiếp nhận ký tự gõ Unicode phục vụ gõ tiếng Việt từ Unikey/EVKey.
  - [ ] Viết ví dụ in ra log khi bấm chuột/phím trên cửa sổ đang mở.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-app --example test_input
  ```

