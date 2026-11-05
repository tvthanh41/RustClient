# FEAT-14: Hệ Thống Vật Phẩm, Hành Trang F4 & Trang Bị F3
## Inventory Matrix Engine, Equipment Slots, Magic Affixes & Rich Item Tooltips

> **Metadata:**
> - **Mã tính năng:** `FEAT-14`
> - **Mức độ ưu tiên:** `P1 (Core Gameplay - Cốt lõi trải nghiệm)`
> - **Độ phức tạp:** `8/10`
> - **Tổng số session ước tính:** `6 sessions (~30 giờ)`
> - **Module gốc Kingsoft:** `z.exe` (`KItem`, `KItemSet`, `KUiEquipPad`, `KUiBag`, `settings/item/*.txt`)
> - **Crate đích trong Rust:** `crates/jx2-item`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Hệ thống vật phẩm và trang bị trong Võ Lâm Truyền Kỳ 2 là một cấu trúc dữ liệu đồ sộ, quyết định trực tiếp tới sức mạnh của nhân vật và nền kinh tế trong game:

1. **Phân Loại & Cơ Sở Dữ Liệu Vật Phẩm (`settings/item/*.txt`):**
   - **Trang bị (Equipment):** Vũ khí (Đao, Kiếm, Thương, Bút, Đàn, Cung), Nón, Áo, Quần, Giày, Đai lưng, Nhẫn, Dây chuyền, Bội, Phi phong, Thú cưỡi.
   - **Vật phẩm tiêu hao (Consumables):** Bình máu (Kim Sáng Dược), Bình nội lực (Cửu Chuyển Hoàn Hồn Đan), Thức ăn, Phù về thành (Thổ Địa Phù).
   - **Vật phẩm nâng cấp & Khảm nạm (Enhancement & Gems):** Đá ngũ hành, Bột kim xa, Thiên thạch, Mật tịch võ công.
   - **Vật phẩm nhiệm vụ & Tiền tệ:** Bạc, Vàng, Xu, Ngân phiếu.
2. **Hệ Thống Thuộc Tính Ma Pháp & Độ Bền (Item Attributes & Durability):**
   - Thuộc tính cơ bản: Ngoại công, Nội công, Phòng ngự, Tốc độ xuất chiêu, Kháng ngũ hành.
   - Dòng thuộc tính ngẫu nhiên (Magic Affixes: Dòng xanh, Dòng tím, Dòng hoàng kim).
   - Độ bền (Durability): Hao mòn khi đánh quái hoặc bị đánh, giảm về 0 làm mất tác dụng trang bị, cần sửa chữa tại thợ rèn.
   - Cấp độ cường hóa (+1 đến +15): Tăng chỉ số cơ bản và kích hoạt hiệu ứng phát sáng lấp lánh trên vũ khí.
3. **Quản Lý Túi Đồ & Hòm Đồ (`Inventory Container`):**
   - Túi chính F4: Ma trận $6 \times 10 = 60$ ô.
   - Các túi mở rộng (Extended Bags: Túi 12 ô, Túi 24 ô).
   - Rương chứa đồ thương khố (Storage Chest).
   - Xếp chồng vật phẩm (Stacking): Dược phẩm xếp chồng tối đa 99 hoặc 999 cái/ô; trang bị không xếp chồng.
4. **Hệ Thống Ô Trang Bị Nhân Vật F3 (`Equipment Slots`):**
   - Quản lý chính xác các vị trí mặc đồ trên người. Khi mặc đồ, hệ thống tự động cộng dồn toàn bộ chỉ số vào bảng thuộc tính nhân vật (`KPlayerAttributes`).
5. **Thẻ Thông Tin Vật Phẩm Đa Màu Sắc (Rich Item Tooltip):**
   - Khi di chuột qua một món đồ, hiển thị thẻ thông tin nổi (Floating Tooltip): Tên trang bị có màu tương ứng với phẩm chất (Trắng, Xanh lá, Xanh lam, Vàng kim), độ bền, yêu cầu môn phái/đẳng cấp, các dòng thuộc tính ẩn (cần kích hoạt ngũ hành) và giá bán lại cho tiệm.

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P1 (Cốt lõi).** Quản lý toàn bộ tài sản, vũ khí và sự gia tăng sức mạnh của nhân vật.
- **Chiến lược an toàn kiểu trong Rust:**
  - Trong mã Kingsoft cũ, struct `KItem` chứa nhiều mảng union phức tạp, việc patch byte trên RAM rất dễ làm hỏng cấu trúc dữ liệu hoặc sinh ra lỗi nhân bản đồ (Dupe item).
  - Crate `jx2-item` thiết kế kiến trúc Item thuần Rust:
    - Sử dụng `Option<ItemStack>` trong mảng ô phẳng 60 phần tử.
    - Logic di chuyển, tách ngăn, mặc/tháo đồ được kiểm tra nghiêm ngặt (Transaction-based: Thao tác chỉ hoàn tất khi cả 2 ô đều hợp lệ, không bao giờ mất đồ).

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-14.1: Bộ Nạp Dữ Liệu Bảng Vật Phẩm (`ItemDatabase`)**
   - Nạp các file `settings/item/melee_weapon.txt`, `armor.txt`, `potion.txt`...
   - Tra cứu template vật phẩm theo ID nguyên mẫu (Template ID).
2. **SUB-14.2: Cấu Trúc Thực Thể Vật Phẩm & Thuộc Tính (`ItemInstance & Affixes`)**
   - Lưu trữ trạng thái cụ thể của 1 món đồ: Độ bền hiện tại, cấp cường hóa, danh sách dòng ma pháp ngẫu nhiên, ID người tạo.
3. **SUB-14.3: Bộ Quản Lý Ngăn Chứa Hành Trang (`InventoryGrid`)**
   - Thao tác ma trận 60 ô: Thêm đồ vào ô trống đầu tiên, di chuyển giữa 2 ô, hoán đổi vị trí, tách chồng (Split stack).
   - Tính toán số ô trống còn lại và tổng khối lượng.
4. **SUB-14.4: Bộ Quản Lý Trang Bị Mặc Trên Người (`EquipmentPaperdoll`)**
   - Ánh xạ các slot trang bị chuẩn (Vũ khí, Đầu, Thân, Chân, Nhẫn...).
   - Kiểm tra điều kiện mặc (Cấp độ $\ge$ Level yêu cầu, Sức mạnh $\ge$ Yêu cầu).
   - Tính toán tổng thuộc tính cộng dồn gửi sang `jx2-world`.
5. **SUB-14.5: Trình Hiển Thị Thẻ Mô Tả Chi Tiết (Rich Item Tooltip Renderer)**
   - Tạo khung Tooltip tự động co giãn theo nội dung mô tả.
   - Hiển thị màu sắc dòng thuộc tính, icon ngũ hành và so sánh chỉ số với trang bị đang mặc.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-14-01: Phân tích và nạp toàn bộ cấu hình vật phẩm từ settings/item/
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Tạo crate `jx2-item`, đọc các file TSV cấu hình vũ khí, áo giáp, dược phẩm và đá khảm.
- **Tài liệu tham chiếu:** Các file `settings/item/*.txt` trong `settings_c.pak`.
- **Đầu vào:** File text cấu hình vật phẩm.
- **Đầu ra:** File `crates/jx2-item/src/data/template.rs`, `crates/jx2-item/src/data/database.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Nạp thành công hơn 3,000 loại vật phẩm trong game.
  - [ ] Tra cứu thông số cơ bản (Icon SPR ID, giá mua, giá bán, yêu cầu đẳng cấp) theo Template ID.
  - [ ] Unit test nạp dữ liệu không lỗi.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-item --test item_data_tests
  ```

---

### TASK-14-02: Thiết kế Struct ItemInstance & Bộ Tính Toán Thuộc Tính Ma Pháp
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Xây dựng struct biểu diễn 1 món đồ cụ thể trong túi, hỗ trợ 6 dòng thuộc tính ma pháp ngẫu nhiên và cấp độ cường hóa +1..+15.
- **Tài liệu tham chiếu:** Cấu trúc `tagItemData` trong `z.exe`.
- **Đầu vào:** Dữ liệu gói tin vật phẩm từ server.
- **Đầu ra:** File `crates/jx2-item/src/instance.rs`, `crates/jx2-item/src/affixes.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Tính toán đúng chỉ số cuối cùng: $Stat = BaseStat \times (1 + RefineBonus) + MagicBonus$.
  - [ ] Xử lý hao mòn độ bền và kiểm tra hỏng hóc.
  - [ ] Unit test kiểm tra công thức tính lực tay của vũ khí +10.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-item --test item_calc_tests
  ```

---

### TASK-14-03: Cài đặt Ma Trận Ngăn Chứa Hành Trang F4 (InventoryGrid)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Xây dựng struct `InventoryGrid` quản lý 60 ô đồ, hỗ trợ thêm, bớt, gộp chồng và hoán đổi vị trí.
- **Tài liệu tham chiếu:** Lớp `KItemSet` trong `z.exe`.
- **Đầu vào:** Thao tác di chuyển ô từ UI.
- **Đầu ra:** File `crates/jx2-item/src/inventory.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Thêm đồ tự động tìm ô trống đầu tiên hoặc gộp vào ô cùng loại chưa đầy chồng.
  - [ ] Hoán đổi vị trí 2 ô trong túi an toàn tuyệt đối.
  - [ ] Tách 1 chồng 50 bình máu thành 2 chồng 25 bình.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-item --test inventory_tests
  ```

---

### TASK-14-04: Cài đặt Hệ thống Trang Bị Mặc Trên Người F3 (EquipmentSlots)
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Quản lý các slot mặc đồ trên người, logic mặc/tháo trang bị và tổng hợp chỉ số cộng dồn.
- **Tài liệu tham chiếu:** Class `KUiEquipPad` và các slot mặc đồ trong binary gốc.
- **Đầu vào:** Lệnh mặc đồ từ túi vào slot chỉ định.
- **Đầu ra:** File `crates/jx2-item/src/equipment.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Ngăn chặn mặc kiếm vào ô áo giáp hoặc mặc đồ vượt quá cấp độ nhân vật.
  - [ ] Khi tháo đồ, tự động tìm ô trống trong túi để cất.
  - [ ] Hàm `calculate_total_stats() -> PlayerStatModifiers` tổng hợp chỉ số chính xác 100%.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-item --test equipment_tests
  ```

---

### TASK-14-05: Xây dựng Bộ Dựng Hình Thẻ Mô Tả Vật Phẩm (Rich Item Tooltip)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Kết nối `jx2-item` với `jx2-ui` và `jx2-text` để vẽ thẻ Tooltip nổi màu mè khi di chuột vào ô đồ.
- **Tài liệu tham chiếu:** Giao diện tooltip vật phẩm của VNG/Kingsoft.
- **Đầu vào:** `ItemInstance` đang được hover chuột.
- **Đầu ra:** File `crates/jx2-item/src/tooltip.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Khung nền Tooltip tự động co giãn theo số dòng thuộc tính.
  - [ ] Tên đồ hiển thị đúng màu phẩm chất (Hoàng kim, Tử quang, Lam).
  - [ ] Hiển thị độ bền, yêu cầu môn phái và các dòng thuộc tính sáng/tối.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-item --example tooltip_demo
  ```

---

### TASK-14-06: Tích hợp Gói tin Đồng bộ Vật phẩm & Đóng gói Crate
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Tiếp nhận các gói tin `s2c_syncinventory` và gửi lệnh `c2s_itemmove`, `c2s_equipitem` lên server, xuất bản crate `jx2-item`.
- **Tài liệu tham chiếu:** Giao thức vật phẩm trong `jx2-protocol`.
- **Đầu vào:** Gói tin nhị phân từ GameServer.
- **Đầu ra:** File `crates/jx2-item/src/sync.rs` và `crates/jx2-item/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Khi server gửi danh sách hòm đồ, giao diện F4 tự động cập nhật đúng từng ô.
  - [ ] Kéo thả đồ gửi đúng gói tin lên server để lưu vào database.
  - [ ] Xuất bản bản build alpha của crate `jx2-item`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-item
  ```

