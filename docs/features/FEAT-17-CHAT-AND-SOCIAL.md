# FEAT-17: Kênh Chat, Bang Hội, Tổ Đội & Giao Dịch / Bày Bán (Social)
## Multi-Channel Chat Pipeline, Party System, Guild (Tong) & 1-on-1 Secure Trading

> **Metadata:**
> - **Mã tính năng:** `FEAT-17`
> - **Mức độ ưu tiên:** `P2 (Game Systems - Kết nối cộng đồng)`
> - **Độ phức tạp:** `6/10`
> - **Tổng số session ước tính:** `4 sessions (~20 giờ)`
> - **Module gốc Kingsoft:** `z.exe` (`KUiChat`, `KTeam`, `KTong`, `KUiTrade`, `KUiStall`)
> - **Crate đích trong Rust:** `crates/jx2-social`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Tính năng tương tác cộng đồng là yếu tố giữ chân người chơi lâu dài trong Võ Lâm Truyền Kỳ 2:

1. **Hệ Thống Chat Đa Kênh (Multi-Channel Chat System):**
   - **Kênh Lân cận (Nearby):** Mọi người chơi đứng trong cùng màn hình đều đọc được.
   - **Kênh Đội ngũ (Team):** Chỉ các thành viên trong cùng tổ đội mới đọc được.
   - **Kênh Môn phái (Faction):** Toàn bộ đệ tử cùng môn phái (Thiếu Lâm, Võ Đang...) trao đổi với nhau.
   - **Kênh Bang hội (Guild):** Dành riêng cho anh em trong cùng Bang.
   - **Kênh Thế giới (World):** Phát thanh toàn server (có giới hạn cấp độ hoặc tiêu hao đạo cụ).
   - **Kênh Mật (Whisper):** Trò chuyện riêng tư 1-1 giữa 2 người chơi.
   - **Thông báo Hệ thống (System Broadcast):** Chữ chạy ngang màn hình màu đỏ/vàng khi có người chơi đập đồ thành công +15 hoặc Boss thế giới xuất hiện.
   - Hỗ trợ gửi kèm liên kết vật phẩm (`Item Link`) trong câu chat để người khác bấm vào xem thông số.
2. **Hệ Thống Tổ Đội (Party / Team Management):**
   - Mời vào đội, chấp nhận, từ chối, rời đội, trục xuất thành viên, nhường chức Đội trưởng.
   - Khung tổ đội trên màn hình (HUD Team List): Hiển thị thanh máu, mana, cấp độ và môn phái của từng đồng đội.
   - Cơ chế chia sẻ điểm kinh nghiệm (EXP Share) khi các thành viên đứng trong cùng phạm vi bản đồ.
3. **Hệ Thống Bang Hội (Guild / Tong Engine):**
   - Danh sách thành viên Bang, chức danh (Bang chủ, Phó bang chủ, Trưởng lão, Đường chủ, Bang chúng).
   - Bảng cáo thị Bang hội (Notice Board), điểm cống hiến bang, và quản lý tham gia Công Thành Chiến.
4. **Hệ Thống Giao Dịch & Bày Bán Hàng Rong (Trading & Stalls):**
   - **Giao dịch an toàn 1-1 (`KUiTrade`):** Quy trình 2 bước:
     1. Bước Đặt đồ & Tiền $\rightarrow$ Bấm nút "Khóa" (Lock): Sau khi khóa, không ai được phép sửa đổi vật phẩm nữa.
     2. Bước Xác nhận $\rightarrow$ Cả 2 bên cùng bấm "Giao dịch" (Confirm) thì hệ thống mới hoán đổi tài sản.
   - **Bày bán hàng rong (`KUiStall`):** Đặt biển hiệu cửa hàng lơ lửng trên đầu nhân vật tại các khu chợ sầm uất (như Biện Kinh, Tương Dương), thiết lập giá bán từng món đồ và tự động giao dịch khi người khác mua.

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P2 (Xã hội).** Kết nối người chơi, tạo dựng tình huynh đệ và dòng chảy giao thương kinh tế.
- **Chiến lược an toàn bằng Rust:**
  - Quy trình giao dịch (Trade Transaction) trong Rust được mô hình hóa thành một máy trạng thái bất biến (`State Machine` có bảo vệ kiểu): Không bao giờ có kịch bản bị tráo đồ hay mất tiền trong quá trình giao dịch.

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-17.1: Bộ Xử Lý Kênh Chat & Siêu Liên Kết (`ChatPipeline`)**
   - Phân luồng tin nhắn theo kênh, lưu trữ lịch sử 100 tin nhắn gần nhất.
   - Nhấp chuột vào tên người chat để tự động điền lệnh chat mật `/tên`.
2. **SUB-17.2: Quản Lý Tổ Đội & Đồng Đội HUD (`TeamManager & HUD`)**
   - Đồng bộ danh sách tối đa 8 thành viên trong đội.
   - Cập nhật liên tục thanh máu đồng đội trên giao diện chính.
3. **SUB-17.3: Quản Lý Bang Hội & Bảng Cáo Thị (`TongManager`)**
   - Hiển thị danh sách thành viên online/offline, cấp độ, vị trí bản đồ hiện tại.
4. **SUB-17.4: Giao Dịch An Toàn 2 Bước & Bày Bán Chợ Đen (`Trade & Stall`)**
   - Máy trạng thái giao dịch: `Idle` $\rightarrow$ `Negotiating` $\rightarrow$ `Locked` $\rightarrow$ `Confirmed`.
   - Hiển thị biển hiệu sạp hàng rong trên đầu nhân vật.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-17-01: Cài đặt Bộ Xử lý Kênh Chat ChatPipeline & Lọc Tin Nhắn
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Tạo crate `jx2-social`, xây dựng struct `ChatManager` phân loại tin nhắn theo 6 kênh chat chính và lưu bộ đệm lịch sử.
- **Tài liệu tham chiếu:** Gói tin `c2s_sendchat`, `s2c_recvchat` trong `jx2-protocol`.
- **Đầu vào:** Gói tin chat từ server.
- **Đầu ra:** File `crates/jx2-social/src/chat/manager.rs`, `crates/jx2-social/src/chat/channel.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Phân loại chính xác tin nhắn thuộc kênh nào và định dạng màu sắc tương ứng.
  - [ ] Hỗ trợ lệnh tắt gõ nhanh: `/tên` (chat mật), `#nội dung` (chat đội), `!nội dung` (chat bang).
  - [ ] Unit test với 200 tin nhắn liên tiếp ở các kênh khác nhau.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-social --test chat_tests
  ```

---

### TASK-17-02: Cài đặt Hệ thống Quản lý Tổ Đội TeamManager & HUD Đồng Đội
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Quản lý danh sách thành viên trong đội ngũ, hiển thị thanh máu/mana của đồng đội lên góc trái màn hình.
- **Tài liệu tham chiếu:** Lớp `KTeam` trong `z.exe`.
- **Đầu vào:** Gói tin cập nhật tổ đội từ GameServer.
- **Đầu ra:** File `crates/jx2-social/src/team/manager.rs`, `crates/jx2-social/src/team/hud.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Hiển thị chính xác tên, môn phái, thanh HP của tối đa 8 thành viên trong đội.
  - [ ] Nhấp chuột phải vào tên đồng đội trong HUD để chọn mục tiêu hỗ trợ (bơm máu, buff hào quang).
  - [ ] Xử lý sự kiện đồng đội rời đội hoặc bị kích.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-social --example team_hud_demo
  ```

---

### TASK-17-03: Cài đặt Máy Trạng Thái Giao Dịch 1-1 An Toàn (Secure Trade Engine)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Xây dựng quy trình giao dịch 2 bên có trạng thái Khóa và Xác nhận, chống mọi hành vi sửa đổi dữ liệu sau khi khóa.
- **Tài liệu tham chiếu:** Giao thức giao dịch trong `jx2-protocol` và `Ui/ui32/trade.ini`.
- **Đầu vào:** Thao tác người chơi trên giao diện giao dịch.
- **Đầu ra:** File `crates/jx2-social/src/trade/engine.rs`, `crates/jx2-social/src/trade/fsm.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Khi một bên nhấn "Khóa", ô đồ của bên đó chuyển sang trạng thái bất biến (không thể thêm/bớt đồ).
  - [ ] Nếu một bên hủy giao dịch, toàn bộ vật phẩm được trả về túi đồ nguyên vẹn.
  - [ ] Unit test mô phỏng kịch bản giao dịch thành công và kịch bản hủy giữa chừng.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-social --test trade_tests
  ```

---

### TASK-17-04: Cài đặt Hệ thống Bày Bán Hàng Rong (Stall) & Hoàn thiện Social
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P2`
- **Mục tiêu phiên:** Cho phép người chơi mở sạp hàng rong, đặt tên sạp, niêm yết giá bán từng món đồ và đóng gói crate `jx2-social`.
- **Tài liệu tham chiếu:** `Ui/ui32/stall.ini`.
- **Đầu vào:** Vật phẩm người chơi chọn bày bán và giá tiền.
- **Đầu ra:** File `crates/jx2-social/src/stall/stall_manager.rs` và `crates/jx2-social/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Hiển thị biển hiệu sạp hàng có viền vàng nổi bật trên đầu nhân vật.
  - [ ] Người chơi khác click vào sạp mở ra danh sách hàng hóa và có thể mua đồ trực tiếp.
  - [ ] Xuất bản bản build alpha của crate `jx2-social`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-social
  ```

