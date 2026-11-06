# FEAT-05: Bộ Đóng/Gói Giao Thức & Điều Phối Tin Nhắn (Protocol Engine)
## Binary Protocol Serialization, 200+ Packet Opcodes & Message Dispatcher

> **Metadata:**
> - **Mã tính năng:** `FEAT-05`
> - **Mức độ ưu tiên:** `P1 (Core Gameplay - Cốt lõi trải nghiệm)`
> - **Độ phức tạp:** `9/10`
> - **Tổng số session ước tính:** `8 sessions (~40 giờ)`
> - **Module gốc Kingsoft:** `D:\Games\Volam\Client-2021-Offline-Original\SO2Game.exe` (`KProtocolProcess`, `KNetCommand`, `c2s_*`, `s2c_*`) & `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin`
> - **Crate đích trong Rust:** `crates/jx2-protocol`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Toàn bộ thông tin trao đổi giữa Client và GameServer được định nghĩa dưới dạng một bộ giao thức nhị phân (Binary Protocol) gồm hơn 200 loại thông điệp khác nhau, được phân biệt bằng mã định danh (Opcode hay Command ID):

1. **Giao thức Client gửi lên Server (`c2s_*` - Client To Server):**
   - Đăng nhập, chọn nhân vật, yêu cầu vào map (`c2s_login`, `c2s_enterworld`).
   - Lệnh di chuyển: Bắt đầu đi bộ, chạy, dừng lại, nhảy (`c2s_walk`, `c2s_run`, `c2s_stop`).
   - Lệnh chiến đấu: Thi triển võ công lên mục tiêu hoặc tọa độ (`c2s_castskill`).
   - Thao tác túi đồ: Dời vị trí, sử dụng thuốc, mặc/tháo trang bị, vứt đồ (`c2s_itemmove`, `c2s_useitem`).
   - Tương tác xã hội: Gõ chat, xin vào đội, mời giao dịch, bày bán, trả lời NPC.
2. **Giao thức Server gửi về Client (`s2c_*` - Server To Client):**
   - Thông báo kết quả đăng nhập, đồng bộ thời gian game, nạp map.
   - Xuất hiện/biến mất của người chơi khác và quái vật trong tầm nhìn (`s2c_playerspawn`, `s2c_npcspawn`, `s2c_entitydestroy`).
   - Cập nhật vị trí, hướng quay, máu, nội lực, trạng thái xuất chiêu của các thực thể.
   - Thông báo sát thương nhảy số trên đầu, hiệu ứng trúng độc, điểm kinh nghiệm nhận được.
   - Dữ liệu hòm đồ, thuộc tính trang bị chi tiết, nội dung chat các kênh.
3. **Bộ Điều Phối Tin Nhắn (Dispatcher):**
   - Đọc opcode từ gói tin thô $\rightarrow$ Phân tích cấu trúc thành struct Rust $\rightarrow$ Bắn sự kiện tới đúng phân hệ xử lý (World, UI, Audio, Combat).

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P1 (Cốt lõi).** Nếu không có tầng Protocol, client chỉ là một lớp vỏ rỗng, không thể hiểu được dữ liệu từ server gửi về và không thể gửi hành động của người chơi lên thế giới game.
- **Chiến lược an toàn kiểu trong Rust:**
  - Trong mã C++ cũ của Kingsoft, các struct packet được ép kiểu thô bằng con trỏ C (`reinterpret_cast<tagHeader*>(pBuffer)`), rất dễ gây lỗi tràn bộ nhớ (Buffer Overflow) hoặc đọc vùng nhớ rác khi gói tin bị thiếu byte.
  - Crate `jx2-protocol` tận dụng sức mạnh của hệ thống kiểu dữ liệu Rust (`enum` kết hợp `binrw` hoặc macro tuần tự hóa):
    - Đảm bảo an toàn tuyệt đối 100% về kích thước bộ nhớ.
    - Tự động kiểm tra độ dài payload trước khi parse.
    - Cung cấp cơ chế Logging và Replay gói tin cực kỳ hữu ích cho việc debug và nghiên cứu.

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-05.1: Nhóm Giao Thức Xác Thực & Nhân Vật (Auth & Character Opcodes)**
   - `c2s_login`, `s2c_loginresult`, `s2c_rolelist`, `c2s_createrole`, `c2s_selectrole`, `s2c_enterworld`.
2. **SUB-05.2: Nhóm Giao Thức Đồng Bộ Thực Thể & Di Chuyển (Movement & Spatial Opcodes)**
   - `s2c_syncpos`, `c2s_walk`, `s2c_walk`, `c2s_run`, `s2c_run`, `c2s_stop`, `s2c_stop`, `s2c_teleport`.
   - `s2c_playerspawn`, `s2c_playerdestroy`, `s2c_npcspawn`, `s2c_npcdestroy`.
3. **SUB-05.3: Nhóm Giao Thức Chiến Đấu, Kỹ Năng & Trạng Thái (Combat & Skill Opcodes)**
   - `c2s_castskill`, `s2c_castskill`, `s2c_applydamage`, `s2c_syncattrib` (HP, MP, Exp, Level).
   - `s2c_stateeffect` (choáng, chậm, bất động, tàng hình, độc), `s2c_playerdeath`, `s2c_revive`.
4. **SUB-05.4: Nhóm Giao Thức Vật Phẩm & Trang Bị (Item & Inventory Opcodes)**
   - `s2c_syncinventory`, `c2s_itemmove`, `c2s_useitem`, `c2s_equipitem`, `s2c_updateitemdata`.
5. **SUB-05.5: Nhóm Giao Thức Hội Thoại NPC & Xã Hội (NPC Dialog, Chat, Trade Opcodes)**
   - `c2s_talktonpc`, `s2c_npcdialog`, `c2s_selectdialoganswer`, `s2c_openshop`.
   - `c2s_sendchat`, `s2c_recvchat`, `c2s_traderequest`, `s2c_tradestate`.
6. **SUB-05.6: Bộ Điều Phối Sự Kiện Giao Thức Trung Tâm (Central Protocol Dispatcher)**
   - Cung cấp Event Bus hoặc Handler Registry cho phép các hệ thống đăng ký lắng nghe gói tin tương ứng.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-05-01: Thiết kế khung Protocol Codec & Nhóm Auth Opcodes
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Tạo crate `jx2-protocol`, xây dựng trait `GamePacket` và định nghĩa struct/enum cho toàn bộ các gói tin đăng nhập, nạp nhân vật và vào game.
- **Tài liệu tham chiếu:** `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` (`KProtocolProcess::KProtocolProcess()` tại `VA 0x00663124`, `g_nProtocolSize` tại `VA 0x01e98620`, `KNetCommand` tại `VA 0x00648600..0x0065a5d0`) và `D:\Games\Volam\Client-2021-Offline-Original\SO2Game.exe`.
- **Đầu vào:** Gói tin hex mẫu thu nhận từ quá trình đăng nhập.
- **Đầu ra:** File `crates/jx2-protocol/src/packet.rs`, `crates/jx2-protocol/src/auth.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Parse chính xác gói tin `s2c_loginresult` và `s2c_rolelist` từ mảng byte thô.
  - [ ] Tuần tự hóa `c2s_login` và `c2s_selectrole` ra byte đúng chuẩn Kingsoft.
  - [ ] Unit test round-trip (Serialize $\rightarrow$ Deserialize $\rightarrow$ Match).
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-protocol --test auth_tests
  ```

---

### TASK-05-02: Cài đặt nhóm gói tin Di chuyển & Đồng bộ Thực thể (Movement & Spawning)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Cài đặt các struct và bộ giải mã cho các gói tin xuất hiện người chơi/NPC và các gói tin bước đi, chạy, dừng lại.
- **Tài liệu tham chiếu:** Cấu trúc `S2C_NpcNormalSync` (`0x24`, `VA 0x006495a0`), `S2C_NpcPlayerTypeNormalSync` (`0x25`, `VA 0x0064a1ae`), `S2C_NpcMinSync` (`0x6d`, `VA 0x0064a790`), `S2C_NpcCommandSync` (`0x26`, `VA 0x0064935a`), `C2S_NpcCommandSync` (`0x23`, `VA 0x00663bd4`) trong `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin`.
- **Đầu vào:** Bản ghi log gói tin di chuyển.
- **Đầu ra:** File `crates/jx2-protocol/src/movement.rs`, `crates/jx2-protocol/src/entity.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Parse được các gói tin `s2c_playerspawn` chứa ID, tọa độ X, Y, hướng quay, trang bị đang mặc.
  - [ ] Parse các gói tin cập nhật tọa độ `s2c_syncpos` và hành động di chuyển.
  - [ ] Chạy kiểm thử tự động với gói tin mẫu trích xuất từ server.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-protocol --test movement_tests
  ```

---

### TASK-05-03: Cài đặt nhóm gói tin Chiến đấu, Kỹ năng & Sát thương (Combat Opcodes)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Xây dựng các struct gói tin thi triển võ công, thông báo lượng sát thương gây ra, cập nhật máu/mana và trạng thái chết/hồi sinh.
- **Tài liệu tham chiếu:** Opcodes `s2c_castskill`, `s2c_damage`, `s2c_syncattrib` trong GameServer.
- **Đầu vào:** Cấu trúc dữ liệu kỹ năng.
- **Đầu ra:** File `crates/jx2-protocol/src/combat.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Đóng gói đúng lệnh `c2s_castskill` mang ID chiêu thức và mục tiêu.
  - [ ] Giải mã đúng số lượng máu/mana biến thiên từ `s2c_syncattrib`.
  - [ ] Unit test mô phỏng trận đánh với 20 gói tin combat liên tiếp.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-protocol --test combat_tests
  ```

---

### TASK-05-04: Cài đặt nhóm gói tin Vật phẩm, Túi đồ & Trang bị (Item Opcodes)
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Viết bộ tuần tự hóa cho dữ liệu vật phẩm trong túi đồ, lệnh mặc đồ vào người, tháo đồ, sử dụng bình máu/mana.
- **Tài liệu tham chiếu:** Cấu trúc `tagItemData` và `s2c_syncinventory`.
- **Đầu vào:** Dữ liệu gói tin túi đồ từ server.
- **Đầu ra:** File `crates/jx2-protocol/src/item.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Parse được danh sách vật phẩm gồm ID, vị trí trong túi (hàng, cột), độ bền, dòng thuộc tính ma pháp.
  - [ ] Tạo đúng gói tin `c2s_itemmove` và `c2s_equipitem`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-protocol --test item_tests
  ```

---

### TASK-05-05: Cài đặt nhóm gói tin Hội thoại NPC & Tương tác Cửa hàng
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Giải mã các gói tin cây hội thoại NPC nhiều lựa chọn và dữ liệu hàng hóa trong tiệm tạp hóa/tiệm thuốc.
- **Tài liệu tham chiếu:** `s2c_npcdialog`, `c2s_selectdialoganswer`, `s2c_openshop`.
- **Đầu vào:** Gói tin hội thoại NPC mẫu từ Bishop/GameServer.
- **Đầu ra:** File `crates/jx2-protocol/src/npc.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Trích xuất đúng chuỗi văn bản lời thoại NPC (sau khi giải mã tiếng Việt) và danh sách các câu trả lời.
  - [ ] Đóng gói đúng chỉ số câu trả lời người chơi chọn gửi lên server.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-protocol --test npc_dialog_tests
  ```

---

### TASK-05-06: Cài đặt nhóm gói tin Chat, Tổ đội, Bang hội & Giao dịch
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Định nghĩa các gói tin gửi nhận tin nhắn chat các kênh, mời tổ đội, gia nhập bang và quy trình giao dịch 2 bên.
- **Tài liệu tham chiếu:** Opcodes `c2s_sendchat`, `s2c_recvchat`, `tagTradeProtocol`.
- **Đầu vào:** Dữ liệu chat có chứa tag màu sắc hoặc link vật phẩm.
- **Đầu ra:** File `crates/jx2-protocol/src/social.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Parse chính xác kênh chat (Thế giới, Đội, Bang, Mật), tên người gửi và nội dung.
  - [ ] Parse các gói tin xác nhận giao dịch (Khóa, Đồng ý, Hủy).
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-protocol --test social_tests
  ```

---

### TASK-05-07: Xây dựng Bộ Điều Phối Trung Tâm (Central Packet Dispatcher)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Xây dựng struct `PacketDispatcher` tiếp nhận `RawPacket` từ tầng mạng, đọc opcode và chuyển tiếp tới các handler đã đăng ký.
- **Tài liệu tham chiếu:** Hàm xử lý sự kiện trong `KProtocolProcess` của Kingsoft.
- **Đầu vào:** Luồng gói tin từ `crates/jx2-net`.
- **Đầu ra:** File `crates/jx2-protocol/src/dispatcher.rs` và `crates/jx2-protocol/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Phân loại chính xác 100% các opcodes đã cài đặt.
  - [ ] Hỗ trợ đăng ký callback bất đồng bộ hoặc thông qua hệ thống kênh channel.
  - [ ] Báo cáo cảnh báo khi gặp opcode chưa được hỗ trợ mà không làm crash ứng dụng.
  - [ ] Xuất bản bản build alpha của crate `jx2-protocol`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-protocol
  ```

---

### TASK-05-08: Tích hợp End-to-End giữa Tầng Mạng (FEAT-04) và Tầng Giao Thức (FEAT-05)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Viết kịch bản kiểm thử kết nối thực tế tới GameServer local, gửi gói tin đăng nhập và nhận phản hồi đồng bộ thế giới.
- **Tài liệu tham chiếu:** Tài khoản thử nghiệm trong cơ sở dữ liệu MySQL của server offline.
- **Đầu vào:** GameServer đang chạy tại `127.0.0.1:32489`.
- **Đầu ra:** File `crates/jx2-net/examples/live_login.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Kết nối thành công, gửi `c2s_login`, nhận `s2c_loginresult`.
  - [ ] Nhận danh sách nhân vật và gửi lệnh `c2s_enterworld`.
  - [ ] Nhận thành công gói tin `s2c_enterworld` và gói tin đồng bộ tọa độ đầu tiên.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-net --example live_login
  ```

