# FEAT-04: Tầng Mạng TCP, Mã Hóa & Quản Lý Phiên Kết Nối (Session)
## Asynchronous TCP Transport, Cryptography Pipeline & Connection Lifecycle

> **Metadata:**
> - **Mã tính năng:** `FEAT-04`
> - **Mức độ ưu tiên:** `P0 (Critical - Bắt buộc làm trước)`
> - **Độ phức tạp:** `8/10`
> - **Tổng số session ước tính:** `5 sessions (~25 giờ)`
> - **Module gốc Kingsoft:** `rainbow.dll` (`CreateInterface`, Winsock2 TCP client, Packet Crypt)
> - **Crate đích trong Rust:** `crates/jx2-net`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Mô hình mạng của game Võ Lâm Truyền Kỳ 2 sử dụng giao thức truyền vận hướng kết nối TCP đáng tin cậy. Quá trình tham gia vào game trải qua 2 giai đoạn kết nối:

1. **Giai đoạn Xác thực (Bishop Connection):**
   - Client kết nối tới máy chủ điều phối `Bishop` (thông thường cổng 5622).
   - Trao đổi khóa bảo mật, gửi thông tin đăng nhập tài khoản/mật khẩu, nhận danh sách nhân vật đã tạo và vé chứng thực phiên (Session Token).
2. **Giai đoạn Chơi Game (GameServer Connection):**
   - Sau khi chọn nhân vật, client ngắt kết nối Bishop và mở kết nối TCP mới tới máy chủ thế giới `GameServer` (cổng cấu hình trong `config.ini`: `GameServPort=32489`).
   - Gửi yêu cầu gia nhập thế giới (Enter World) mang kèm vé chứng thực.
3. **Cơ chế đóng khung gói tin (Packet Framing & Codec):**
   - Luồng TCP là dòng byte liên tục (Stream), do đó client phải đóng khung: `[2 bytes: Packet Length] + [1-2 bytes: Packet ID] + [Payload] + [CRC Checksum]`.
   - Toàn bộ nội dung gói tin sau khi đóng khung được mã hóa đối xứng (thuật toán TEA hoặc Kingsoft Stream Cipher) để chống nghe lén và làm giả dữ liệu trên đường truyền.
4. **Duy trì kết nối & Khôi phục (Heartbeat & Keepalive):**
   - Định kỳ gửi gói tin nhịp tim (Ping) mỗi 10-15 giây để kiểm tra chất lượng đường truyền và giữ cho kết nối socket không bị router/tường lửa ngắt quãng.

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P0 (Bắt buộc).** Nếu không có tầng mạng, client chỉ có thể chạy offline ở chế độ xem trước đồ họa mà không thể tương tác trực tuyến với máy chủ.
- **Chiến lược đa nền tảng:**
  - `rainbow.dll` cũ sử dụng Winsock2 (`WSASocket`, `WSAAsyncSelect`) và cơ chế non-blocking socket phụ thuộc chặt chẽ vào cửa sổ Win32 để nhận thông điệp mạng (`WM_SOCKET`).
  - Crate Rust `jx2-net` sẽ sử dụng runtime bất đồng bộ hàng đầu thế giới **`tokio`**:
    - Chạy hoàn toàn trên luồng nền (background thread), không bao giờ làm giật lag vòng lặp đồ họa.
    - Chạy native 100% trên cả Windows, Linux (epoll) và macOS (kqueue).
    - Tách biệt rõ ràng thành 2 tác vụ: `ReadLoop` (nhận byte, giải mã, đẩy gói tin vào mpsc queue) và `WriteLoop` (lấy gói tin từ mpsc queue, mã hóa, gửi qua socket).

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-04.1: Tầng Truyền Vận TCP Bất Đồng Bộ (`TcpTransport`)**
   - Quản lý vòng đời kết nối: `connect`, `disconnect`, `reconnect`.
   - Bộ đệm vòng thu nhận (Ring Buffer) xử lý triệt để hiện tượng gói tin bị phân mảnh (TCP Fragmentation) hoặc gộp gói (Sticky Packets).
2. **SUB-04.2: Đóng Khung Gói Tin & Tính Mã Kiểm Tra (Packet Framing & CRC)**
   - Đọc 2 bytes kích thước đầu gói tin để xác định chiều dài payload.
   - Tính toán mã kiểm tra toàn vẹn (CRC16/CRC32 hoặc Checksum modulo).
3. **SUB-04.3: Bộ Mã Hóa & Giải Mã Đối Xứng (Cryptographic Engine)**
   - Cài đặt thuật toán TEA (Tiny Encryption Algorithm) hoặc Kingsoft Stream Cipher.
   - Quản lý cặp khóa mã hóa động (Dynamic Symmetric Keys) được trao đổi sau khi bắt tay kết nối.
4. **SUB-04.4: Máy Trạng Thái Phiên & Giữ Kết Nối (Session State Machine & Ping)**
   - Quản lý trạng thái: `Disconnected`, `Connecting`, `Handshaking`, `Authenticated`, `InGame`.
   - Tác vụ gửi Ping/Heartbeat tự động theo chu kỳ và đo độ trễ (Latency/Ping in ms).

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-04-01: Cài đặt bộ đóng khung Packet Framer và Ring Buffer
- **Thời lượng ước tính:** `4.0 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Tạo crate `jx2-net` và cài đặt bộ đệm giải quyết vấn đề phân mảnh/gộp gói TCP.
- **Tài liệu tham chiếu:** Cấu trúc Header mạng của Kingsoft trong `rainbow.dll`.
- **Đầu vào:** Luồng byte mô phỏng nhiều gói tin bị cắt vụn hoặc ghép chung 1 đợt đọc socket.
- **Đầu ra:** File `crates/jx2-net/src/codec/framer.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Trích xuất chính xác từng gói tin hoàn chỉnh ra khỏi bộ đệm vòng.
  - [ ] Không sao chép bộ nhớ thừa (zero-copy hoặc slice buffer).
  - [ ] Unit test xử lý thành công 1,000 gói tin ngẫu nhiên bị phân mảnh ở các vị trí byte bất kỳ.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-net --test framer_tests
  ```

---

### TASK-04-02: Cài đặt thuật toán mã hóa / giải mã gói tin Kingsoft Crypt
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Viết bộ mã hóa và giải mã nội dung gói tin bằng Rust, hỗ trợ khởi tạo khóa ban đầu và cập nhật trạng thái con trỏ mã hóa.
- **Tài liệu tham chiếu:** Thuật toán mã hóa trong `rainbow.dll` và `Server2017/Sword3Engine/Source/Rainbow/`.
- **Đầu vào:** Vector byte dữ liệu gói tin chưa mã hóa và khóa bí mật.
- **Đầu ra:** File `crates/jx2-net/src/codec/crypto.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Mã hóa gói tin và giải mã ngược lại thu được đúng 100% dữ liệu gốc.
  - [ ] Tương thích hoàn toàn với thuật toán mã hóa trên GameServer hiện có tại `D:\Games\Volam\1ClickVMFull QLSV2.0.1`.
  - [ ] Đạt tốc độ mã hóa/giải mã tối thiểu >100 MB/s.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-net --test crypto_tests
  ```

---

### TASK-04-03: Xây dựng client kết nối TCP bất đồng bộ bằng Tokio
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Xây dựng struct `AsyncTcpClient` kết nối tới địa chỉ IP và Port chỉ định, chạy 2 luồng đọc/ghi riêng biệt.
- **Tài liệu tham chiếu:** Cấu hình server trong `settings/serverlist.ini`.
- **Đầu vào:** Địa chỉ IP máy chủ local (ví dụ `127.0.0.1:32489` hoặc server ảo).
- **Đầu ra:** File `crates/jx2-net/src/transport.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Kết nối thành công tới cổng TCP mở sẵn trên máy hoặc VM.
  - [ ] Bắt được sự kiện ngắt kết nối từ phía server một cách êm ái, không panic.
  - [ ] Giao tiếp bằng kênh `mpsc::Sender<RawPacket>` và `mpsc::Receiver<RawPacket>`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-net --test transport_tests
  ```

---

### TASK-04-04: Xây dựng cơ chế bắt tay kết nối và định kỳ Ping Heartbeat
- **Thời lượng ước tính:** `3.5 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Hoàn thành quy trình bắt tay trao đổi mã bí mật khi vừa mở kết nối và gửi định kỳ Ping mỗi 10 giây.
- **Tài liệu tham chiếu:** Quy trình handshake trong Bishop và GameServer.
- **Đầu vào:** Socket đã kết nối.
- **Đầu ra:** File `crates/jx2-net/src/handshake.rs`, `crates/jx2-net/src/heartbeat.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Hoàn thành handshake không bị server đá ra ngoài.
  - [ ] Tự động gửi gói ping và nhận phản hồi tính thời gian trễ vòng (Round-Trip Time RTT).
  - [ ] Kích hoạt sự kiện mất kết nối (Timeout) nếu quá 30 giây không nhận được phản hồi từ server.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-net --test heartbeat_tests
  ```

---

### TASK-04-05: Đóng gói Client Network Session hoàn chỉnh
- **Thời lượng ước tính:** `4.0 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Kết hợp framer, crypto, transport và session manager thành struct `NetworkSession` cung cấp API đơn giản cho tầng protocol.
- **Tài liệu tham chiếu:** Interface `iRainbow` trong `rainbow.dll`.
- **Đầu vào:** Toàn bộ các module trong `crates/jx2-net`.
- **Đầu ra:** File `crates/jx2-net/src/session.rs` và `crates/jx2-net/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Cung cấp các hàm cấp cao: `session.connect(addr)`, `session.send(packet)`, `session.recv()`.
  - [ ] Tự động chuyển đổi mượt mà giữa session Bishop và session GameServer.
  - [ ] Xuất bản bản build alpha của crate `jx2-net`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-net
  ```

