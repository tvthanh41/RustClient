# FEAT-15: Bộ 249 Màn Hình Giao Diện Người Dùng KUi (UI Screens Suite)
## INI Screen Schema Loader, 13 Essential Screens & 249 KUi Windows Architecture

> **Metadata:**
> - **Mã tính năng:** `FEAT-15`
> - **Mức độ ưu tiên:** `P2 (Game Systems - Trải nghiệm người chơi)`
> - **Độ phức tạp:** `9/10`
> - **Tổng số session ước tính:** `10 sessions (~50 giờ)`
> - **Module gốc Kingsoft:** `z.exe` (249 lớp C++ `KUi*`, `Ui/*.ini`)
> - **Crate đích trong Rust:** `crates/jx2-screens`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Trong binary gốc của Kingsoft, có tới **249 lớp C++ riêng biệt mang tiền tố `KUi*`** đại diện cho mọi cửa sổ tương tác trong game. Thay vì code cứng tọa độ từng nút bấm bằng C++, Kingsoft lưu trữ định nghĩa bố cục (Layout Schema) của từng màn hình trong thư mục `\Ui` (hoặc trong gói `Ui.pak`):

1. **Cơ Chế Nạp Màn Hình Động Từ INI (Screen Schema Loader):**
   - Mỗi màn hình gắn liền với một tệp cấu hình INI (ví dụ: F3 gắn với `Ui/ui32/f3_attrib.ini`, F4 gắn với `Ui/ui32/f4_bag.ini`, Đăng nhập gắn với `Ui/ui32/login.ini`).
   - Tệp INI liệt kê: Kích thước cửa sổ, ảnh nền, danh sách các nút bấm con, tọa độ từng ô chữ, âm thanh khi mở/đóng.
   - Khi mở một cửa sổ, hệ thống tự động đọc file INI, khởi tạo cây Widget tương ứng trong `jx2-ui`, và gán dữ liệu thực thể vào các control.
2. **13 Màn Hình Cốt Lõi Bắt Buộc Hoàn Thiện Trước (Top-13 Essential Screens):**
   - `SCR-01: Màn hình Đăng nhập & Chọn Server` (`KUiLogin`, `KUiServerList`).
   - `SCR-02: Màn hình Chọn & Tạo Nhân vật` (`KUiSelPlayer`, `KUiCreatePlayer`).
   - `SCR-03: Bảng Thuộc tính & Trang bị F3` (`KUiAttrib`, `KUiEquipPad`).
   - `SCR-04: Bảng Hành trang Túi đồ F4` (`KUiBag`, `KUiItemPad`).
   - `SCR-05: Cây Kỹ năng Võ công F5` (`KUiSkill`).
   - `SCR-06: Bản đồ nhỏ góc màn hình MiniMap` (`KUiMiniMap`).
   - `SCR-07: Bản đồ lớn toàn cảnh (Phím TAB)` (`KUiWorldMap`).
   - `SCR-08: Nhật ký Nhiệm vụ F11` (`KUiTask`).
   - `SCR-09: Khung Chat Đa Kênh & Nhập Tin Nhắn` (`KUiChat`).
   - `SCR-10: Menu Hệ thống & Bảng Cài đặt Tùy chọn (Phím ESC)` (`KUiSystem`, `KUiOption`).
   - `SCR-11: Bảng Giao dịch 2 Người & Bày Bán Hàng Rong` (`KUiTrade`, `KUiStall`).
   - `SCR-12: Bảng Quản lý Tổ Đội & Bang Hội` (`KUiTeam`, `KUiTong`).
   - `SCR-13: Rương Chứa Đồ Thương Khố & Tiệm Tạp Hóa` (`KUiStoreBox`, `KUiShop`).
3. **Cơ Chế Quản Lý Cửa Sổ Độc Quyền (Modal Window & Esc Dispatcher):**
   - Quản lý thứ tự cửa sổ nổi (Z-Order): Cửa sổ nào được click chuột vào sẽ tự động nổi lên trên cùng (`BringToFront`).
   - Phím Esc thông minh (`SmartEsc`): Bấm Esc ưu tiên đóng cửa sổ nổi trên cùng trước; chỉ khi không còn cửa sổ nào mở mới hiển thị Menu Hệ thống. Loại trừ dứt điểm lỗi văng game (crash) lịch sử của Kingsoft.

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P2 (Trải nghiệm).** Cung cấp toàn bộ phương tiện trực quan để người chơi tương tác với mọi phân hệ tính năng.
- **Chiến lược hiện đại hóa bằng Rust:**
  - Viết bộ nạp tự động `ScreenLoader` đọc file INI của Kingsoft: Mọi thay đổi về vị trí nút, màu chữ, ảnh nền chỉ cần sửa file INI mà không cần biên dịch lại mã nguồn!
  - Đối với các logic nghiệp vụ đặc thù (như tính lực tay F3, gộp đồ F4), viết mã Rust sạch trong các struct tương ứng (ví dụ `struct F3AttribScreen`).

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-15.1: Bộ Nạp Layout Màn Hình Tự Động Từ INI (`ScreenLoader`)**
   - Phân tích cú pháp các section điều khiển trong file INI và tạo widget con tương ứng.
   - Hỗ trợ kế thừa giao diện từ file base chung (`Ui/ui32/base.ini`).
2. **SUB-15.2: Nhóm Màn Hình Khởi Động & Đăng Nhập (Login & Character Selection)**
   - Màn hình nhập tài khoản/mật khẩu, danh sách server, chọn nhân vật 3D đứng xoay vòng.
3. **SUB-15.3: Nhóm Màn Hình Nhân Vật, Túi Đồ & Kỹ Năng (F3, F4, F5)**
   - F3 Thuộc tính: 10 ô trang bị, 26 dòng chỉ số, thanh exp.
   - F4 Túi đồ: Ma trận 60 ô, hiển thị số bạc/vàng, các nút sắp xếp đồ.
   - F5 Võ công: Các nhánh chiêu thức chủ động/bị động.
4. **SUB-15.4: Nhóm Màn Hình Bản Đồ & Điều Hướng (MiniMap & TAB Map)**
   - MiniMap tròn góc phải trên: Hiển thị chấm đỏ (quái vật), chấm xanh lá (đồng đội), chấm vàng (NPC).
   - Bản đồ lớn TAB: Hiển thị toàn cảnh thành thị, cho phép click chuột để tự động chạy tới vị trí chỉ định.
5. **SUB-15.5: Nhóm Màn Hình Hệ Thống & Tùy Chọn (Esc Menu & SmartEsc)**
   - Bảng Tùy chọn: Chỉnh âm lượng, độ phân giải, hiển thị tên người chơi, thoát game.
   - Cơ chế điều phối phím Esc an toàn tuyệt đối.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-15-01: Xây dựng Bộ Nạp Layout ScreenLoader từ file INI
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Tạo crate `jx2-screens`, viết struct `ScreenLoader` nạp file INI giao diện và tự động sinh ra cây Widget hoàn chỉnh trong `jx2-ui`.
- **Tài liệu tham chiếu:** File `Ui/ui32/base.ini` và `Ui/ui32/f3_attrib.ini`.
- **Đầu vào:** File INI bố cục giao diện.
- **Đầu ra:** File `crates/jx2-screens/src/loader.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Nạp đúng ảnh nền, nút bấm đóng (X), các nhãn chữ và ô ma trận.
  - [ ] Bắt đúng sự kiện bấm nút đóng thì ẩn cửa sổ.
  - [ ] Unit test nạp thử 3 file INI khác nhau không lỗi.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-screens --test loader_tests
  ```

---

### TASK-15-02: Hoàn thiện Màn hình Đăng nhập (KUiLogin) & Chọn Server
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Xây dựng giao diện đăng nhập: Ô nhập tên đăng nhập, ô mật khẩu (ẩn dấu `*`), danh sách chọn cụm máy chủ và nút "Đăng Nhập".
- **Tài liệu tham chiếu:** File `Ui/ui32/login.ini` và `settings/serverlist.ini`.
- **Đầu vào:** Cấu hình server từ `jx2-data`.
- **Đầu ra:** File `crates/jx2-screens/src/screens/login.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Giao diện hiển thị đúng tỷ lệ ảnh nền kiếm hiệp cổ điển.
  - [ ] Nhập tài khoản/mật khẩu, bấm nút gửi lệnh `c2s_login` qua `jx2-net`.
  - [ ] Hiển thị thông báo khi sai mật khẩu hoặc mất kết nối.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-screens --example login_screen_demo
  ```

---

### TASK-15-03: Hoàn thiện Màn hình Chọn & Tạo Nhân Vật (KUiSelPlayer)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Xây dựng màn hình chọn nhân vật: Danh sách tối đa 3 nhân vật đã tạo, hiển thị mô hình 3D đứng thở, nút "Vào Trò Chơi", "Tạo Mới", "Xóa".
- **Tài liệu tham chiếu:** File `Ui/ui32/selplayer.ini`.
- **Đầu vào:** Danh sách nhân vật từ gói tin `s2c_rolelist`.
- **Đầu ra:** File `crates/jx2-screens/src/screens/sel_player.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Chọn nhân vật nào thì mô hình 3D nhân vật đó xuất hiện ở vị trí trung tâm.
  - [ ] Bấm nút "Vào Trò Chơi" kích hoạt chuyển cảnh vào thế giới game.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-screens --example sel_player_demo
  ```

---

### TASK-15-04: Hoàn thiện Bảng Thuộc Tính & Trang Bị F3 (KUiAttrib) bằng Rust
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Tái tạo hoàn chỉnh màn hình F3 bằng Rust: 10 ô trang bị cổ điển, 26 dòng thuộc tính, nút cộng/trừ điểm tiềm năng (Sức mạnh, Thân pháp, Nội công...).
- **Tài liệu tham chiếu:** Tài liệu 28 (`28-phase3-case-study-rewriting-f3-kuiequippad-in-rust.md`).
- **Đầu vào:** Cấu hình `Ui/ui32/f3_attrib.ini` và dữ liệu từ `jx2-item`.
- **Đầu ra:** File `crates/jx2-screens/src/screens/f3_attrib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Kéo thả trang bị từ túi F4 vào F3 mặc đồ thành công.
  - [ ] Các dòng chỉ số sinh lực, nội lực, kháng né cập nhật tức thì khi thay đổi trang bị.
  - [ ] Bấm nút cộng điểm tiềm năng gửi lệnh lên server.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-screens --example f3_screen_demo
  ```

---

### TASK-15-05: Hoàn thiện Bảng Hành Trang Túi Đồ F4 (KUiBag)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Dựng giao diện hòm đồ F4: Ma trận 60 ô, ô tiền lượng (Bạc, Vàng), nút phân loại đồ và nút khóa an toàn.
- **Tài liệu tham chiếu:** `Ui/ui32/f4_bag.ini`.
- **Đầu vào:** `InventoryGrid` từ `jx2-item`.
- **Đầu ra:** File `crates/jx2-screens/src/screens/f4_bag.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Hiển thị đầy đủ icon các món đồ trong túi.
  - [ ] Nhấp đúp chuột phải vào bình máu lập tức sử dụng thuốc.
  - [ ] Di chuột qua món đồ hiển thị đúng Rich Item Tooltip đã làm ở FEAT-14.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-screens --example f4_screen_demo
  ```

---

### TASK-15-06: Hoàn thiện Bảng Cây Kỹ Năng Võ Công F5 (KUiSkill)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Dựng bảng kỹ năng F5 theo các nhánh môn phái, hiển thị icon chiêu thức, cấp độ hiện tại (ví dụ: `15/20`) và nút cộng điểm kỹ năng.
- **Tài liệu tham chiếu:** `Ui/ui32/f5_skill.ini`.
- **Đầu vào:** Dữ liệu kỹ năng từ `jx2-combat`.
- **Đầu ra:** File `crates/jx2-screens/src/screens/f5_skill.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Kéo icon kỹ năng từ F5 thả vào thanh phím tắt QuickSlot bên dưới.
  - [ ] Di chuột vào icon kỹ năng hiển thị mô tả chiêu thức và chỉ số sát thương.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-screens --example f5_skill_demo
  ```

---

### TASK-15-07: Hoàn thiện Bản Đồ Nhỏ MiniMap & Bản Đồ Lớn TAB
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Xây dựng Radar MiniMap góc màn hình và bản đồ toàn cảnh bán trong suốt khi bấm phím TAB.
- **Tài liệu tham chiếu:** `Ui/ui32/minimap.ini`.
- **Đầu vào:** Tọa độ nhân vật và thực thể từ `jx2-world`.
- **Đầu ra:** File `crates/jx2-screens/src/screens/minimap.rs`, `crates/jx2-screens/src/screens/world_map.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Radar hiển thị đúng vị trí chấm xanh (nhân vật) và chấm đỏ (quái vật xung quanh).
  - [ ] Bấm phím TAB bật/tắt bản đồ lớn; click chuột vào điểm trên bản đồ lớn tự động kích hoạt tìm đường chạy tới đó.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-screens --example map_screens_demo
  ```

---

### TASK-15-08: Hoàn thiện Bảng Chat Đa Kênh & Bảng Nhật Ký Nhiệm Vụ F11
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Dựng khung chat đa tab (Thế giới, Môn phái, Đội, Bang, Mật) và bảng theo dõi tiến độ nhiệm vụ F11.
- **Tài liệu tham chiếu:** `Ui/ui32/chat.ini`, `Ui/ui32/task.ini`.
- **Đầu vào:** Dữ liệu chat và nhiệm vụ.
- **Đầu ra:** File `crates/jx2-screens/src/screens/chat_box.rs`, `crates/jx2-screens/src/screens/quest_log.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Đọc nội dung chat mượt mà, cuộn lịch sử chat bằng bánh xe chuột.
  - [ ] Gõ Enter mở ô chat, gõ xong Enter gửi tin nhắn.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-screens --example chat_screen_demo
  ```

---

### TASK-15-09: Hoàn thiện Menu Hệ Thống (Esc), Tùy Chọn & Bộ Điều Phối SmartEsc
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Xây dựng bảng menu phím Esc, bảng Tùy chọn cài đặt đồ họa/âm thanh, và cài đặt logic `SmartEsc` loại trừ dứt điểm lỗi crash game.
- **Tài liệu tham chiếu:** `docs/05_ESC_CRASH_ANALYSIS_AND_FIX.md` trong `Jx2_2017_Research`.
- **Đầu vào:** Sự kiện phím Esc.
- **Đầu ra:** File `crates/jx2-screens/src/screens/system_menu.rs`, `crates/jx2-screens/src/screens/smart_esc.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Đang mở F3 hoặc F4 mà bấm Esc thì chỉ đóng cửa sổ F3/F4, không mở menu Hệ thống.
  - [ ] Không bao giờ có hiện tượng 2 cửa sổ Modal tranh chấp tiêu điểm.
  - [ ] Bấm nút "Thoát Trò Chơi" gửi lệnh đăng xuất an toàn lên server.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-screens --test esc_tests
  ```

---

### TASK-15-10: Hoàn thiện Bảng Giao Dịch, Bày Bán & Đóng Gói Crate Screens
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Dựng bảng giao dịch 2 bên (Khóa / Xác nhận), bảng mở tiệm bày bán hàng rong và xuất bản crate `jx2-screens`.
- **Tài liệu tham chiếu:** `Ui/ui32/trade.ini`, `Ui/ui32/stall.ini`.
- **Đầu vào:** Toàn bộ các màn hình đã phát triển.
- **Đầu ra:** File `crates/jx2-screens/src/screens/trade.rs`, `crates/jx2-screens/src/screens/stall.rs` và `crates/jx2-screens/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Quy trình giao dịch 2 bước khóa và đồng ý hiển thị chính xác.
  - [ ] Cung cấp struct `ScreenManager` quản lý vòng đời toàn bộ 249 màn hình trong game.
  - [ ] Xuất bản bản build alpha của crate `jx2-screens`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-screens
  ```

