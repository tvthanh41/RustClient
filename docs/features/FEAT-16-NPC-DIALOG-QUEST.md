# FEAT-16: Tương Tác NPC, Hội Thoại & Hệ Thống Nhiệm Vụ (Quests)
## NPC Dialogue Trees, Merchant Shops, Warehouse Storage & Quest Tracker

> **Metadata:**
> - **Mã tính năng:** `FEAT-16`
> - **Mức độ ưu tiên:** `P2 (Game Systems - Nội dung cốt truyện)`
> - **Độ phức tạp:** `6/10`
> - **Tổng số session ước tính:** `4 sessions (~20 giờ)`
> - **Module gốc Kingsoft:** `z.exe` (`KUiNpcDialog`, `KUiShop`, `KUiStoreBox`, `KTask`)
> - **Crate đích trong Rust:** `crates/jx2-quest`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Toàn bộ mạch cốt truyện, hoạt động kinh tế cơ bản và chuỗi nhiệm vụ trong Võ Lâm Truyền Kỳ 2 vận hành thông qua các NPC (Non-Player Characters) phân bố khắp các thành thị và bản đồ dã ngoại:

1. **Quy Trình Tương Tác NPC (NPC Interaction Flow):**
   - Khi người chơi click chuột trái vào một NPC (ví dụ: Chưởng quầy Dược Điếm), client kiểm tra cự ly: Nếu ở quá xa, tự động chạy tới cự ly nói chuyện (< 200 pixels) và gửi gói tin `c2s_talktonpc(npc_id)`.
   - Server thực thi kịch bản Lua tương ứng và gửi về gói tin `s2c_npcdialog` gồm: Chân dung NPC (Avatar SPR ID), tên NPC, đoạn văn bản lời thoại tiếng Việt và danh sách các lựa chọn (Options).
2. **Cửa Sổ Hội Thoại Phân Nhánh (`KUiNpcDialog`):**
   - Hiển thị ảnh chân dung NPC bên trái, khung chữ lời thoại bên phải, và danh sách các câu trả lời đánh số `1.`, `2.`, `3.`...
   - Người chơi có thể bấm chuột vào lựa chọn hoặc bấm phím số tương ứng trên bàn phím để gửi gói tin `c2s_selectdialoganswer(index)` lên server.
3. **Các Dịch Vụ NPC Đặc Thù (NPC Special Services):**
   - **Cửa hàng mua bán (`KUiShop`):** Dược điếm bán máu/mana, Tạp hóa bán thổ địa phù, Thợ rèn bán vũ khí sơ cấp. Hỗ trợ mua nhanh (chuột phải mua 1 cái, Shift + chuột phải mua theo số lượng) và bán đồ từ túi vào tiệm lấy bạc.
   - **Thương khố cất đồ (`KUiStoreBox`):** Rương chứa đồ công cộng, hỗ trợ đặt mật khẩu bảo vệ, cất giữ tiền vạn và trang bị quý hiếm.
   - **Thợ rèn sửa chữa & Cường hóa:** Sửa độ bền trang bị và đập đá nâng cấp trang bị.
   - **Xa phu truyền tống:** Chọn điểm đến thành thị khác và trừ tiền cước xe.
4. **Hệ Thống Theo Dõi Nhiệm Vụ (`KTask` / Quest System):**
   - Nhiệm vụ cốt truyện, nhiệm vụ môn phái, nhiệm vụ hàng ngày (Sư môn, Dã tẩu).
   - Biểu tượng trạng thái nhiệm vụ lơ lửng trên đầu NPC:
     - Dấu chấm than vàng `!`: Có nhiệm vụ mới để nhận.
     - Dấu hỏi xám `?`: Nhiệm vụ đang tiến hành chưa xong (ví dụ: mới đánh được `3/10` con quái).
     - Dấu hỏi vàng `?`: Nhiệm vụ đã hoàn thành, có thể trả để nhận thưởng.

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P2 (Nội dung).** Cung cấp các tiện ích sống còn như mua bình máu, cất đồ và trải nghiệm cốt truyện nhiệm vụ.
- **Chiến lược hiện đại hóa bằng Rust:**
  - Crate `jx2-quest` xử lý an toàn luồng hội thoại phân nhánh: Tự động đóng cửa sổ nếu người chơi chạy ra xa NPC mà không để sót trạng thái treo (Dangling dialog).
  - Tích hợp chặt chẽ với `jx2-screens` và `jx2-item`.

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-16.1: Bộ Xử Lý Cây Hội Thoại NPC (`NpcDialogueController`)**
   - Tiếp nhận gói tin `s2c_npcdialog`, phân tích danh sách câu trả lời.
   - Bắt phím số tắt `1`..`9` để chọn nhanh câu trả lời.
2. **SUB-16.2: Giao Diện & Logic Cửa Hàng Thương Nhân (`MerchantShop`)**
   - Nạp danh mục hàng hóa bày bán của NPC từ server.
   - Tính toán giá tiền, kiểm tra túi đồ có đủ tiền và còn ô trống hay không.
3. **SUB-16.3: Rương Chứa Đồ Thương Khố (`WarehouseStorage`)**
   - Đồng bộ lưới ô chứa đồ của kho cá nhân với server.
   - Giao diện nhập mật khẩu mở khóa rương an toàn.
4. **SUB-16.4: Bộ Quản Lý & Theo Dõi Nhiệm Vụ (`QuestTracker`)**
   - Lưu trữ danh sách nhiệm vụ đang làm và mục tiêu (Số lượng quái đã tiêu diệt, vật phẩm cần tìm).
   - Cập nhật icon nhiệm vụ `!` hoặc `?` trên đầu NPC trong tầng đồ họa.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-16-01: Cài đặt Bộ Điều Khiển Hội Thoại NpcDialogueController
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Tạo crate `jx2-quest`, viết struct `DialogueSession` quản lý đoạn hội thoại hiện tại, ảnh chân dung và danh sách câu trả lời.
- **Tài liệu tham chiếu:** Gói tin `s2c_npcdialog` trong `jx2-protocol` và `Ui/ui32/npcdialog.ini`.
- **Đầu vào:** Gói tin hội thoại mẫu từ NPC Dược Điếm.
- **Đầu ra:** File `crates/jx2-quest/src/dialogue.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Hiển thị đúng chân dung NPC và nội dung lời thoại tiếng Việt.
  - [ ] Chọn câu trả lời gửi đúng gói tin `c2s_selectdialoganswer` lên server.
  - [ ] Bấm phím Esc hoặc phím số tương ứng kích hoạt đúng lựa chọn.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-quest --test dialogue_tests
  ```

---

### TASK-16-02: Cài đặt Giao diện & Giao thức Cửa hàng Thương nhân (MerchantShop)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Xây dựng cửa sổ mua bán thuốc và tạp hóa `KUiShop`, hỗ trợ mua hàng bằng chuột phải và bán đồ từ túi F4.
- **Tài liệu tham chiếu:** `Ui/ui32/shop.ini`.
- **Đầu vào:** Danh sách hàng hóa từ gói tin `s2c_openshop`.
- **Đầu ra:** File `crates/jx2-quest/src/shop.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Hiển thị danh mục hàng hóa cùng giá bạc tương ứng.
  - [ ] Nhấp chuột phải vào món đồ trong tiệm mua thành công và trừ tiền chính xác.
  - [ ] Kéo món đồ từ túi thả vào tiệm mở popup xác nhận bán đồ.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-quest --example shop_demo
  ```

---

### TASK-16-03: Cài đặt Thương Khố Cất Đồ (WarehouseStorage) & Mật khẩu
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Hoàn thiện cửa sổ rương chứa đồ thương khố, hỗ trợ chuyển đồ qua lại giữa túi F4 và hòm đồ, cùng cơ chế gửi/rút bạc.
- **Tài liệu tham chiếu:** `Ui/ui32/storebox.ini`.
- **Đầu vào:** Dữ liệu kho đồ từ server.
- **Đầu ra:** File `crates/jx2-quest/src/warehouse.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Kéo thả đồ từ túi F4 sang kho và ngược lại hoạt động trơn tru.
  - [ ] Hộp nhập số lượng tiền gửi/rút cập nhật đúng số dư.
  - [ ] Giao diện khóa rương bằng mã pin an toàn.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-quest --example warehouse_demo
  ```

---

### TASK-16-04: Cài đặt Bộ Theo Dõi Nhiệm Vụ QuestTracker & Icon trên đầu NPC
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Xây dựng bộ theo dõi nhiệm vụ F11, hiển thị biểu tượng `!` và `?` trên đầu NPC và đóng gói crate `jx2-quest`.
- **Tài liệu tham chiếu:** Bảng nhiệm vụ `settings/task.txt`.
- **Đầu vào:** Gói tin cập nhật nhiệm vụ từ server.
- **Đầu ra:** File `crates/jx2-quest/src/tracker.rs` và `crates/jx2-quest/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Bảng F11 liệt kê đúng tên nhiệm vụ, mô tả và mục tiêu cần hoàn thành.
  - [ ] NPC có nhiệm vụ hiển thị đúng dấu `!` vàng xoay lấp lánh trên đầu.
  - [ ] Xuất bản bản build alpha của crate `jx2-quest`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-quest
  ```

