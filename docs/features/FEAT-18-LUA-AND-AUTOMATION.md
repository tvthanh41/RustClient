# FEAT-18: Máy Ảo Kịch Bản Lua, Điều Phối Phím Tắt & Tự Động Hóa
## Embedded Lua Scripting Engine, Hotkey Management & Client Automation Hooks

> **Metadata:**
> - **Mã tính năng:** `FEAT-18`
> - **Mức độ ưu tiên:** `P2 (Game Systems - Kịch bản & Tự động hóa)`
> - **Độ phức tạp:** `7/10`
> - **Tổng số session ước tính:** `4 sessions (~20 giờ)`
> - **Module gốc Kingsoft:** `lualibdll.dll`, `z.exe` (`KShortcutKeyCentre`, `Ui/autoexec.lua`)
> - **Crate đích trong Rust:** `crates/jx2-script`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Khả năng tùy biến và mềm dẻo của Game Client Kingsoft xuất phát từ việc nhúng một máy ảo kịch bản ngôn ngữ Lua (`lualibdll.dll` - phiên bản Lua 4.0/5.0):

1. **Kịch Bản Giao Diện & Khởi Động (`Ui/autoexec.lua`):**
   - Khi client vừa khởi động, nó nạp và thực thi tệp kịch bản `Ui/autoexec.lua`.
   - File này đăng ký các lệnh console (`AddCommand`), gán phím tắt mặc định, nạp bố cục giao diện và liên kết các hàm xử lý sự kiện khi bấm nút.
2. **Bộ Quản Lý Phím Tắt Trung Tâm (`KShortcutKeyCentre`):**
   - Bắt các phím chức năng (`F1`..`F12`), phím chữ (`B` mở túi, `C` mở thuộc tính, `V` mở kỹ năng, `M` mở bản đồ) và tổ hợp phím (`Ctrl+A`, `Alt+1`..`Alt+8`).
   - Chuyển tiếp phím bấm tới hàm xử lý tương ứng trong máy ảo Lua hoặc trực tiếp trong engine.
3. **Bài Học Về Lỗi Crash Kinh Điển Phím ESC:**
   - Trong client gốc, `Ui/autoexec.lua` gán phím cứng vô điều kiện: `AddCommand("Esc", "", "Open([[system]])")`. Khi người chơi đang mở bảng Tùy chọn mà bấm Esc, game cố tình mở thêm bảng Menu Hệ thống, dẫn đến 2 cửa sổ độc quyền (Modal) tranh chấp nhau kích hoạt Dumper Unit tắt phụt game.
   - Khi xây dựng lại bằng Rust, chúng ta thay thế cơ chế này bằng **Bộ điều phối phím Esc thông minh (`SmartEsc`)**, ưu tiên kiểm tra trạng thái các cửa sổ con trước khi kích hoạt menu hệ thống.
4. **Hệ Thống Móc Tự Động Hóa (Client Automation / Auto-Play Hooks):**
   - Thay vì phải dùng phần mềm Auto ngoài can thiệp hook bộ nhớ (như `autovl2.exe`), client Rust cung cấp sẵn các hook an toàn được lập trình bậc cao:
     - Tự động uống máu khi HP dưới ngưỡng thiết lập (Auto-Potion).
     - Tự động nhặt vật phẩm rơi quanh nhân vật (Auto-Loot).
     - Tự động chọn mục tiêu quái gần nhất khi bấm phím Space (Auto-Target).

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P2 (Kịch bản).** Cho phép nạp kịch bản tùy biến giao diện của cộng đồng modder mà không cần biên dịch lại mã nguồn C/Rust.
- **Chiến lược an toàn bằng Rust:**
  - `lualibdll.dll` gốc là bản DLL x86 32-bit cũ kỹ của Kingsoft từ năm 2005.
  - Crate `jx2-script` sử dụng thư viện **`mlua`** (chuẩn bindings Lua an toàn hàng đầu của Rust):
    - Chạy được cả trên Windows, Linux và macOS 64-bit.
    - Sandbox bộ nhớ an toàn: Kịch bản Lua lỗi không bao giờ làm sập tiến trình game, chỉ in ra thông báo lỗi đỏ trong cửa sổ debug.

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-18.1: Máy Ảo Lua Nhúng & Cầu Nối API Rust (`LuaEngine & Bindings`)**
   - Khởi tạo máy ảo Lua, nạp các hàm C API tiêu chuẩn.
   - Phơi bày các hàm điều khiển an toàn sang Lua: `OpenWindow`, `CloseWindow`, `PlaySound`, `AddCommand`.
2. **SUB-18.2: Bộ Nạp & Thực Thi Kịch Bản `Ui/autoexec.lua`**
   - Nạp và chạy script khởi động từ VFS.
   - Quản lý bảng tra cứu lệnh gõ tắt (Command Registry).
3. **SUB-18.3: Bộ Điều Phối Phím Tắt Thông Minh (`SmartHotkeyRouter`)**
   - Xử lý phím `Esc` thông minh (SmartEsc).
   - Cho phép người chơi thay đổi phím tắt tùy thích và lưu vào `config.ini`.
4. **SUB-18.4: Các Móc Hỗ Trợ Tự Động Hóa An Toàn (Built-in Automation Hooks)**
   - Logic tự động uống máu/nội lực khi chiến đấu.
   - Logic tự động gom đồ rơi xung quanh.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-18-01: Nhúng Máy Ảo Lua và Phơi Bày API Cơ Sở
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Tạo crate `jx2-script`, nhúng máy ảo Lua bằng `mlua`, tạo các bindings gọi sang `jx2-ui` và `jx2-audio`.
- **Tài liệu tham chiếu:** Danh sách 27 hàm trong `lualibdll.dll`.
- **Đầu vào:** Chuỗi kịch bản Lua thử nghiệm.
- **Đầu ra:** File `crates/jx2-script/src/engine.rs`, `crates/jx2-script/src/bindings/ui.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Thực thi thành công đoạn code Lua gọi hàm Rust `OpenWindow("f3")`.
  - [ ] Gọi hàm `PlaySound("click.wav")` từ bên trong Lua.
  - [ ] Bắt lỗi cú pháp kịch bản Lua một cách êm ái, trả về `Result<(), ScriptError>`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-script --test lua_binding_tests
  ```

---

### TASK-18-02: Nạp và Chạy Kịch Bản Ui/autoexec.lua từ VFS
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Đọc tệp `Ui/autoexec.lua` từ VFS và chạy toàn bộ quá trình khởi tạo phím tắt của client gốc.
- **Tài liệu tham chiếu:** File `Ui/autoexec.lua` trích xuất trong `Jx2_2017_Research`.
- **Đầu vào:** File kịch bản `Ui/autoexec.lua`.
- **Đầu ra:** File `crates/jx2-script/src/loader.rs`, `crates/jx2-script/src/command.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Đăng ký đầy đủ danh sách các lệnh `AddCommand` của game gốc.
  - [ ] Gõ lệnh trên thanh console gọi đúng hàm tương ứng.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-script --test autoexec_tests
  ```

---

### TASK-18-03: Cài đặt Bộ Điều Phối Phím Tắt SmartEsc & Phím Nóng F1-F12
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Xây dựng router phím tắt trung tâm, cài đặt logic `SmartEsc` xóa sổ vĩnh viễn lỗi văng game.
- **Tài liệu tham chiếu:** Báo cáo lỗi ESC trong `docs/05_ESC_CRASH_ANALYSIS_AND_FIX.md`.
- **Đầu vào:** Sự kiện bàn phím từ `jx2-app`.
- **Đầu ra:** File `crates/jx2-script/src/hotkey/router.rs`, `crates/jx2-script/src/hotkey/smart_esc.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Phím Esc tự động đóng cửa sổ phụ trước, không bao giờ mở đè menu hệ thống gây xung đột modal window.
  - [ ] Bấm các phím F1-F12 mở/đóng đúng các cửa sổ chức năng tương ứng.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-script --test hotkey_tests
  ```

---

### TASK-18-04: Cài đặt Các Móc Tự Động Hóa Hỗ Trợ Người Chơi (Auto-Play Hooks)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Viết các tính năng tự động tiện ích tích hợp sẵn: Tự động bơm máu/mana, tự động nhặt đồ rơi và xuất bản crate `jx2-script`.
- **Tài liệu tham chiếu:** Logic trong `autovl2.exe`.
- **Đầu vào:** Trạng thái HP/MP từ `jx2-world`.
- **Đầu ra:** File `crates/jx2-script/src/automation/auto_potion.rs`, `crates/jx2-script/src/automation/auto_loot.rs` và `crates/jx2-script/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Khi HP tụt xuống dưới 60%, tự động kích hoạt dùng bình máu trong túi F4.
  - [ ] Tự động gom vật phẩm rơi dưới chân mà không cần người chơi phải click từng món.
  - [ ] Xuất bản bản build alpha của crate `jx2-script`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-script
  ```

