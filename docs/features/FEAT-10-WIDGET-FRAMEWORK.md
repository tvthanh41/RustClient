# FEAT-10: Hệ Thống Khung Giao Diện Cơ Sở KWnd (DawnUI)
## DawnUI Widget Hierarchy, Event Bubbling, 57 Control Classes & Drag-Drop Engine

> **Metadata:**
> - **Mã tính năng:** `FEAT-10`
> - **Mức độ ưu tiên:** `P1 (Core Gameplay - Cốt lõi trải nghiệm)`
> - **Độ phức tạp:** `8/10`
> - **Tổng số session ước tính:** `6 sessions (~30 giờ)`
> - **Module gốc Kingsoft:** `z.exe` (`DawnUI`, 57 lớp C++ kế thừa `KWndWindow`)
> - **Crate đích trong Rust:** `crates/jx2-ui`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Toàn bộ hệ thống giao diện trong Võ Lâm Truyền Kỳ 2 được xây dựng trên một bộ khung giao diện hướng đối tượng độc quyền mang tên **DawnUI**. Bộ khung này bao gồm 57 lớp điều khiển (Widget Controls) kế thừa từ lớp cơ sở `KWndWindow`:

1. **Cây Phân Cấp Widget (Widget Scene Graph):**
   - Mọi phần tử giao diện (từ một nút bấm nhỏ, ô nhập text, đến cả một cửa sổ lớn như F3 hay F4) đều là một nút trong cây Widget.
   - Mỗi nút quản lý: Tọa độ tương đối ($X, Y$), kích thước ($Width, Height$), trạng thái hiển thị ($Visible$), trạng thái kích hoạt ($Enabled$), con trỏ tới nút cha ($Parent$) và danh sách nút con ($Children$).
2. **57 Lớp Điều Khiển Cơ Sở (Core Primitive Controls):**
   - `KWndWindow`: Lớp cửa sổ cơ sở, quản lý kéo rê tiêu đề, đóng/mở.
   - `KWndButton`: Nút bấm có 4 trạng thái (Bình thường, Di chuột qua - Hover, Bấm xuống - Pressed, Vô hiệu - Disabled) gắn với các khung hình SPR tương ứng và âm thanh click.
   - `KWndImage` / `KWndImage32`: Hiển thị hình ảnh hoặc icon vật phẩm từ file SPR.
   - `KWndText` / `KWndText32`: Nhãn hiển thị văn bản, hỗ trợ đổi màu và căn lề.
   - `KWndEdit` / `KWndEdit32`: Hộp nhập liệu văn bản có con trỏ nhấp nháy, hỗ trợ gõ tiếng Việt có dấu, mặt nạ mật khẩu (cho ô mật khẩu đăng nhập).
   - `KWndScrollBar`: Thanh cuộn dọc/ngang với 2 nút mũi tên và con trượt (Thumb).
   - `KWndList`: Danh sách chọn dòng (dùng cho danh sách server, bảng xếp hạng).
   - `KWndObjMatrix`: Ma trận lưới ô vuông (Linh hồn của hòm đồ F4 và thanh phím tắt), hỗ trợ kéo thả vật phẩm giữa các ô.
   - `KWndPageSet` / `KWndPage`: Khung chuyển tab (Tabbed Container) dùng cho bảng F3 chuyển đổi giữa thông tin nhân vật, danh hiệu, ngũ hành.
3. **Cơ Chế Phân Phối Sự Kiện (Event Bubbling & Hit-Testing):**
   - Khi chuột di chuyển hoặc click, hệ thống duyệt cây từ trên xuống dưới theo thứ tự Z-order (từ cửa sổ nổi trên cùng xuống dưới) để kiểm tra va chạm (`HitTest`).
   - Sự kiện được chuyển cho control đích xử lý; nếu không tiêu thụ sẽ nổi bọt (`Bubble`) lên control cha.
4. **Hệ Thống Kéo & Thả (Drag and Drop Manager):**
   - Quản lý trạng thái khi người chơi bấm giữ chuột trái vào một món đồ trong F4: Con trỏ chuột biến thành icon món đồ bay theo chuột, khi thả chuột vào ô trang bị F3 hoặc ô phím tắt sẽ kích hoạt sự kiện trao đổi/mặc đồ.

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P1 (Cốt lõi).** Nếu không có khung DawnUI, chúng ta không thể tái tạo lại bất kỳ màn hình nào trong số 249 màn hình giao diện của game.
- **Chiến lược hiện đại hóa bằng Rust:**
  - Trong mã C++ của Kingsoft, 57 lớp kế thừa đa hình bằng Virtual Table (VTable), phụ thuộc vào con trỏ thô rất dễ gặp lỗi con trỏ rỗng (`NullPointer`) hoặc giải phóng 2 lần (`Use-after-free`).
  - Crate `jx2-ui` xây dựng trên kiến trúc hướng thực thể an toàn của Rust:
    - Định danh Control bằng ID duy nhất (`WidgetId`), lưu trữ trong bộ nhớ phẳng `SlotMap` hoặc `Arena`.
    - Tự động nạp thuộc tính (Left, Top, Width, Height, Image) trực tiếp từ file `Ui/*.ini` gốc của Kingsoft, giữ nguyên vẹn 100% tỷ lệ hình ảnh cổ điển.

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-10.1: Cây Thực Thể Widget & Quản Lý Vùng Nhìn (`WidgetTree & Transform`)**
   - Quản lý cấu trúc cha-con, tính toán tọa độ tuyệt đối trên màn hình.
   - Cơ chế cắt hình chữ nhật (Scissor Rect / Clipping) khi nội dung con vượt khỏi khung cha (như cuộn danh sách).
2. **SUB-10.2: Các Điều Khiển Trực Quan (Image, Button, Text)**
   - Cài đặt `KWndImage`, `KWndButton`, `KWndText` tương thích 100% với file INI của DawnUI.
   - Hỗ trợ đổi ảnh theo trạng thái chuột (Hover, Click) và phát âm thanh.
3. **SUB-10.3: Hộp Nhập Liệu Văn Bản (`KWndEdit`) & Nhập Tiếng Việt**
   - Điều khiển con trỏ nhấp nháy, chọn khối chữ (Selection), xóa ký tự (Backspace, Delete).
   - Tiếp nhận ký tự gõ Unicode từ IME Windows/Linux/macOS.
4. **SUB-10.4: Ma Trận Ô Lưới Vật Phẩm (`KWndObjMatrix`) & Kéo Thả (Drag-Drop)**
   - Quản lý lưới $M \times N$ ô (ví dụ: hòm đồ $6 \times 10$ ô).
   - Tương tác kéo một ô vật phẩm, hiển thị bóng mờ bay theo chuột, thả vào ô đích.
5. **SUB-10.5: Hộp Chuyển Trang & Thanh Cuộn (`KWndPageSet`, `KWndScrollBar`)**
   - Quản lý các trang nội dung chuyển đổi qua lại bằng nút tab.
   - Tính toán tỷ lệ cuộn và dịch chuyển vị trí con.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-10-01: Thiết kế Widget Scene Graph & Cơ chế Hit-Testing
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Tạo crate `jx2-ui`, xây dựng cấu trúc cây Widget cha-con, tính toán tọa độ tuyệt đối và thuật toán Hit-Testing theo Z-order.
- **Tài liệu tham chiếu:** Lớp `KWndWindow` trong `DawnUI`.
- **Đầu vào:** Sự kiện chuột từ `jx2-app`.
- **Đầu ra:** File `crates/jx2-ui/src/widget.rs`, `crates/jx2-ui/src/tree.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Thêm, bớt widget con vào widget cha an toàn.
  - [ ] Tính đúng tọa độ tuyệt đối của widget con: $AbsPos = ParentPos + RelativePos$.
  - [ ] Click chuột chọn đúng widget con nằm trên cùng tại điểm click.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-ui --test tree_tests
  ```

---

### TASK-10-02: Cài đặt KWndImage và KWndButton có âm thanh & 4 trạng thái
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Viết logic hiển thị hình ảnh từ file SPR và nút bấm có 4 khung hình chuyển đổi theo chuột.
- **Tài liệu tham chiếu:** Cấu trúc nút bấm trong `Ui/ui32/base.ini`.
- **Đầu vào:** File SPR nút bấm từ `Ui.pak`.
- **Đầu ra:** File `crates/jx2-ui/src/widgets/image.rs`, `crates/jx2-ui/src/widgets/button.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Nút bấm tự đổi ảnh khi chuột di vào (Hover) và khi nhấn giữ (Pressed).
  - [ ] Phát âm thanh `click.wav` khi bấm chuột.
  - [ ] Kích hoạt callback sự kiện `on_click`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-ui --example button_demo
  ```

---

### TASK-10-03: Cài đặt KWndText hiển thị văn bản & nhãn thuộc tính
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Kết nối `KWndText` với crate `jx2-text` để hiển thị nhãn chữ tiếng Việt có màu sắc và tự động xuống dòng.
- **Tài liệu tham chiếu:** 26 dòng thuộc tính trong bảng F3 (`KUiAttrib`).
- **Đầu vào:** Chuỗi tiếng Việt có thẻ màu.
- **Đầu ra:** File `crates/jx2-ui/src/widgets/text.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Nạp đúng tọa độ, cỡ chữ và căn lề từ file cấu hình INI.
  - [ ] Hiển thị chữ có viền đen sắc nét.
  - [ ] Cập nhật nội dung văn bản động tức thì khi giá trị thuộc tính thay đổi.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-ui --example text_demo
  ```

---

### TASK-10-04: Cài đặt KWndEdit ô nhập liệu văn bản tiếng Việt
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Xây dựng ô nhập chữ hoàn chỉnh có con trỏ nhấp nháy, hỗ trợ phím mũi tên di chuyển con trỏ và tiếp nhận gõ tiếng Việt.
- **Tài liệu tham chiếu:** Khung chat và ô đăng nhập trong game gốc.
- **Đầu vào:** Ký tự Unicode từ `winit`.
- **Đầu ra:** File `crates/jx2-ui/src/widgets/edit.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Gõ được tiếng Việt có dấu (Unikey Telex/VNI) không bị lỗi mất dấu.
  - [ ] Con trỏ nhấp nháy chu kỳ 500 ms.
  - [ ] Giới hạn độ dài tối đa của chuỗi nhập.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-ui --example edit_demo
  ```

---

### TASK-10-05: Cài đặt KWndObjMatrix ma trận ô vật phẩm và Drag-Drop Engine
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Viết lớp ma trận ô lưới vật phẩm `KWndObjMatrix` và hệ thống kéo thả đồ vật giữa các ô.
- **Tài liệu tham chiếu:** Khung hòm đồ `KUiBag` và thanh phím tắt.
- **Đầu vào:** Lưới kích thước 6 cột x 10 hàng.
- **Đầu ra:** File `crates/jx2-ui/src/widgets/obj_matrix.rs`, `crates/jx2-ui/src/drag_drop.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Nhấp giữ chuột vào 1 ô nhấc được icon vật phẩm bay theo con trỏ chuột.
  - [ ] Thả chuột vào ô hợp lệ di chuyển món đồ sang vị trí mới.
  - [ ] Thả chuột ra ngoài khoảng trống hủy thao tác kéo thả an toàn.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-ui --example drag_drop_demo
  ```

---

### TASK-10-06: Cài đặt KWndScrollBar, KWndPageSet và hoàn thiện Framework UI
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Hoàn thành thanh cuộn và bộ khung chuyển tab, đóng gói toàn bộ crate `jx2-ui` sẵn sàng cho việc dựng các màn hình F3, F4, F5.
- **Tài liệu tham chiếu:** Bảng F3 và bảng cài đặt hệ thống.
- **Đầu vào:** File INI giao diện mẫu.
- **Đầu ra:** File `crates/jx2-ui/src/widgets/scrollbar.rs`, `crates/jx2-ui/src/widgets/pageset.rs` và `crates/jx2-ui/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Kéo thanh cuộn cuộn được nội dung văn bản bên trong khung nhìn.
  - [ ] Bấm các nút tab chuyển đổi qua lại giữa các trang nội dung khác nhau.
  - [ ] Xuất bản bản build alpha của crate `jx2-ui`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-ui
  ```

