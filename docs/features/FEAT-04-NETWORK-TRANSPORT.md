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
   - Luồng TCP là dòng byte liên tục (Stream), client và server sử dụng cấu trúc đóng khung:
     - Header cơ bản (Mode 0): `[2 bytes: u16 Packet Length] + [Payload mã hóa]`.
     - Header bảo mật có mã xác minh (IdentifyMode): `[2 bytes: u16 Packet Length] + [1 byte: u8 Identify Code] + [Payload mã hóa]`.
   - Toàn bộ nội dung gói tin sau header được mã hóa đối xứng bằng thuật toán **Kingsoft Stream Cipher Mode 0** (với bảng thay thế S-Box 5,679 phần tử tĩnh `0x2e6d23c1` và bước chuyển khóa LCG `key = key * 31 + 134775813`) để chống nghe lén và làm giả dữ liệu trên đường truyền.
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
2. **SUB-04.2: Đóng Khung Gói Tin & Mã Xác Minh (Packet Framing & IdentifyCode)**
   - Đọc 2 bytes kích thước đầu gói tin (`u16`) để xác định chiều dài toàn bộ gói (bao gồm cả header).
   - Hỗ trợ giải mã trường xác minh `u8 Identify Code` và thuật toán `KSG_VerifyIdentifyCode` / `KSG_GenIdentifyCode`.
3. **SUB-04.3: Bộ Mã Hóa & Giải Mã Đối Xứng (Kingsoft Stream Cipher)**
   - Cài đặt thuật toán Kingsoft Stream Cipher Mode 0 với bảng S-Box 5,679 phần tử tĩnh.
   - Quản lý cặp khóa động `SendKey` và `RecvKey` được trích xuất từ gói bắt tay `ACCOUNT_BEGIN` / `EASYCRYPT_ACCOUNT_BEGIN`.
   - Cập nhật con trỏ khóa tự động theo công thức LCG sau mỗi gói tin gửi hoặc nhận.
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
- **Tài liệu tham chiếu:** Thuật toán mã hóa trong `rainbow.dll` (`D:\Games\Volam\Client-2021-Offline-Original\rainbow.dll`) và `SO2GameSvrD_unpacked.bin` (`D:\Games\Volam\Dev2021\GameServer2021\`).
- **Đầu vào:** Vector byte dữ liệu gói tin chưa mã hóa và khóa bí mật.
- **Đầu ra:** File `crates/jx2-net/src/codec/crypto.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Mã hóa gói tin và giải mã ngược lại thu được đúng 100% dữ liệu gốc.
  - [ ] Tương thích hoàn toàn với thuật toán mã hóa trên GameServer hiện có tại `D:\Games\Volam\Dev2021\GameServer2021`.
  - [ ] Đạt tốc độ mã hóa/giải mã tối thiểu >100 MB/s.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-net --test crypto_tests
  ```

---

### TASK-04-03: Cài đặt thuật toán sinh & kiểm chứng IdentifyCode
- **Thời lượng ước tính:** `3.5 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Cài đặt hai thuật toán `KSG_GenIdentifyCode` và `KSG_VerifyIdentifyCode` để chèn và kiểm tra mã nhận diện `u8` trong header gói tin bảo mật.
- **Tài liệu tham chiếu:** Hàm `KSG_GenIdentifyCode` (VA `0x10009280`) và `KSG_VerifyIdentifyCode` (VA `0x10009320`) trong `rainbow.dll` và `SO2GameSvrD_unpacked.bin`.
- **Đầu vào:** Con trỏ khóa `u32` và mã nhận diện `u8`.
- **Đầu ra:** File `crates/jx2-net/src/codec/identify.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Khớp 100% từng byte mã sinh ra và kiểm tra so với hàm gốc của Kingsoft.
  - [ ] Cập nhật con trỏ khóa `key = key * 0x98920d + 0x8088405` chuẩn xác.
  - [ ] Unit test 10,000 vòng sinh và xác thực liên tục không phát sinh lỗi.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-net --test identify_tests
  ```

---

### TASK-04-04: Xây dựng cơ chế bắt tay bảo mật Handshake và định kỳ Ping Heartbeat
- **Thời lượng ước tính:** `4.0 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Cài đặt bộ giải mã gói tin bắt tay `ACCOUNT_BEGIN` (42 bytes) và `EASYCRYPT_ACCOUNT_BEGIN` (32 bytes), trích xuất cặp khóa bí mật `SendKey` và `RecvKey`, cùng tác vụ gửi nhịp tim định kỳ.
- **Tài liệu tham chiếu:** Hàm `_RecvSecurityKey` (VA `0x1000afa0`) trong `rainbow.dll` và `SO2GameSvrD_unpacked.bin`.
- **Đầu vào:** Buffer gói tin bắt tay nhận được từ server khi vừa mở kết nối.
- **Đầu ra:** File `crates/jx2-net/src/handshake.rs`, `crates/jx2-net/src/heartbeat.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Phân tích đúng cấu trúc gói bắt tay với ProtocolType `0x20` (`CIPHER_PROTOCOL_TYPE`) và Mode `0`.
  - [ ] Tính toán chính xác cặp khóa `SendKey` và `RecvKey` theo công thức XOR `0x2e6d23cf`, trừ `0x2e6d2399`, đảo bit và đảo byte.
  - [ ] Tự động gửi gói ping và nhận phản hồi tính thời gian trễ vòng (Round-Trip Time RTT).
  - [ ] Kích hoạt sự kiện mất kết nối (Timeout) nếu quá 30 giây không nhận được phản hồi từ server.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-net --test handshake_tests
  ```

---

### TASK-04-05: Xây dựng Client TCP bất đồng bộ bằng Tokio và NetworkSession
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Kết hợp Framer, Crypto, IdentifyCode, Handshake và Async Socket vào struct `NetworkSession`, chạy 2 luồng đọc/ghi nền bằng Tokio, cung cấp API trực quan cho tầng logic game.
- **Tài liệu tham chiếu:** Interface `IClient` trong `rainbow.dll` (`CGameClient`).
- **Đầu vào:** Địa chỉ IP và Port máy chủ GameServer (`192.168.45.129:6666` hoặc localhost) và Bishop (`GameServPort=32489`).
- **Đầu ra:** File `crates/jx2-net/src/transport.rs`, `crates/jx2-net/src/session.rs`, `crates/jx2-net/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Kết nối thành công tới cổng TCP mở sẵn trên máy chủ hoặc server giả lập.
  - [ ] Tách biệt hoàn toàn `ReadLoop` và `WriteLoop`, giao tiếp qua kênh `mpsc`.
  - [ ] Tự động chuyển đổi mượt mà giữa session Bishop và session GameServer.
  - [ ] Bắt được sự kiện ngắt kết nối một cách êm ái, không gây panic.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-net
  ```

