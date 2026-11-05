# FEAT-12: Di Chuyển, Tìm Đường A* & Đồng Bộ Vị Trí
## Obstacle Bitmask Grid, A* Pathfinding Engine & Client-Side Position Reconciliation

> **Metadata:**
> - **Mã tính năng:** `FEAT-12`
> - **Mức độ ưu tiên:** `P1 (Core Gameplay - Cốt lõi trải nghiệm)`
> - **Độ phức tạp:** `7/10`
> - **Tổng số session ước tính:** `4 sessions (~20 giờ)`
> - **Module gốc Kingsoft:** `z.exe` (`KObstacleDef`, `KRegion::FindPath`, `c2s_walk`, `c2s_run`)
> - **Crate đích trong Rust:** `crates/jx2-nav`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Cơ chế di chuyển nhân vật trong Võ Lâm Truyền Kỳ 2 sử dụng phong cách điều khiển nhấp chuột (Click-to-Move) quen thuộc của dòng game ARPG kinh điển:

1. **Lưới Vật Cản Bản Đồ (Obstacle Grid):**
   - Mỗi cell trên bản đồ có kích thước $32 \times 32$ pixel hoặc $16 \times 16$ pixel mang cờ thuộc tính nhị phân (Bitmask):
     - `OBS_NONE (0)`: Mặt đất bằng phẳng, hoàn toàn đi lại được.
     - `OBS_BLOCKED (1)`: Vật cản tuyệt đối (vách núi, tường thành, thân cây lớn) - không thể bước qua và không bắn chiêu qua được.
     - `OBS_WATER (2)`: Mặt nước, hào nước sâu - không thể đi bộ qua nhưng có thể bắn chưởng qua hoặc nhảy qua.
     - `OBS_JUMP (4)`: Rào chắn thấp - có thể sử dụng kỹ năng Khinh Công nhảy qua.
2. **Giải Thuật Tìm Đường A* Đa Vùng (Hierarchical A* Pathfinding):**
   - Khi người chơi click chuột vào một vị trí cách xa hàng trăm mét trên bản đồ, thuật toán A* phân tích lưới vật cản để tìm ra chuỗi điểm mốc chuyển hướng ngắn nhất (Waypoints).
   - Làm mượt đường đi (Path Smoothing): Cắt bỏ các điểm zigzag không cần thiết theo đường thẳng nối giữa 2 điểm nếu không có vật cản chắn ngang.
3. **Mô Hình Đồng Bộ Vị Trí Giữa Client Và Server (Movement Prediction & Reconciliation):**
   - **Phía Client:** Khi bắt đầu đi/chạy, client lập tức cập nhật tọa độ nội suy cục bộ theo hướng đi để người chơi cảm thấy phản hồi tức thì (0ms latency), đồng thời gửi gói tin `c2s_walk` hoặc `c2s_run` mang theo điểm đích lên GameServer.
   - **Phía Server:** Server tính toán kiểm tra tốc độ di chuyển có hợp lệ hay không (chống hack speed) và gửi gói tin đồng bộ `s2c_syncpos` về.
   - **Bù trễ & Khử giật lùi (Reconciliation / Anti-Rubberbanding):** Nếu vị trí client và server lệch nhau dưới ngưỡng cho phép (< 32 pixels), client nội suy mượt mà về tọa độ của server thay vì giật giật (teleport) đột ngột.
4. **Tự Động Tìm Đường Xuyên Bản Đồ (Auto-Pathing Across Maps):**
   - Tìm kiếm điểm dịch chuyển (Xa phu, cổng chuyển map) để dẫn đường tự động từ thành này sang thành khác.

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P1 (Cốt lõi).** Di chuyển là tương tác vật lý cơ bản nhất của người chơi trong thế giới ảo. Nếu di chuyển lỗi, nhân vật sẽ kẹt vào tường hoặc bị server kéo giật lùi liên tục.
- **Chiến lược tối ưu hóa bằng Rust:**
  - Thuật toán A* gốc của Kingsoft viết bằng C++ cổ điển với danh sách liên kết `std::list`, gây chậm trễ khi tìm đường dài qua nhiều Region.
  - Crate `jx2-nav` sử dụng cấu trúc hàng đợi ưu tiên `BinaryHeap` kết hợp mảng cờ phẳng được căn chỉnh bộ nhớ đệm CPU (Cache-friendly Flat Bitmask):
    - Tìm đường dài 1,000 ô chỉ mất < 2 mili-giây.
    - Hỗ trợ đa luồng (chạy A* trên luồng worker nền bằng `rayon`, không chặn vòng lặp đồ họa).

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-12.1: Bộ Quản Lý Lưới Vật Cản Bitmask (`ObstacleGrid`)**
   - Nạp cờ cản từ các file `.map` trong VFS.
   - Cung cấp hàm kiểm tra ô đất: `is_walkable(x, y) -> bool`, `is_missile_passable(x, y) -> bool`.
2. **SUB-12.2: Thuật Toán Tìm Đường A* & Làm Mượt Đường Đi (A* Pathfinding)**
   - Giải thuật A* trên lưới 8 hướng (Đông, Tây, Nam, Bắc và 4 hướng chéo).
   - Thuật toán Ray-Casting loại bỏ các khúc cua thừa (String Pulling / Line-of-Sight smoothing).
3. **SUB-12.3: Bộ Điều Khiển Chuyển Động & Nội Suy Vị Trí (`MovementController`)**
   - Tính toán vận tốc (Velocity), góc quay (Direction: 0..255 hoặc 0..16 hướng).
   - Nội suy vị trí theo thời gian trôi qua giữa các nhịp tick.
4. **SUB-12.4: Cơ Chế Bù Trễ & Đồng Bộ Tọa Độ Server (`PositionReconciler`)**
   - Tiếp nhận gói tin `s2c_syncpos` từ tầng giao thức.
   - Áp dụng kỹ thuật nội suy tuyến tính (LERP) khử triệt để hiện tượng giật hình (Rubberbanding).

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-12-01: Cài đặt cấu trúc lưu trữ Lưới Vật Cản ObstacleGrid
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Tạo crate `jx2-nav`, thiết kế struct `ObstacleGrid` đọc ma trận bitmask vật cản từ dữ liệu bản đồ đã parse ở FEAT-06.
- **Tài liệu tham chiếu:** Cờ `Obstacle` trong `represent3.dll` và `KRegion`.
- **Đầu vào:** Ma trận vật cản của bản đồ Biện Kinh.
- **Đầu ra:** File `crates/jx2-nav/src/obstacle.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Tra cứu thuộc tính cản của một ô `(X, Y)` bất kỳ trong thời gian $O(1)$.
  - [ ] Hỗ trợ các hàm kiểm tra va chạm của hộp chữ nhật (Bounding Box collision check).
  - [ ] Unit test với 1,000 ô kiểm tra biên bản đồ và chướng ngại vật.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-nav --test obstacle_tests
  ```

---

### TASK-12-02: Cài đặt thuật toán A* Pathfinding và Ray-Casting Smoothing
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Viết thuật toán tìm đường A* 8 hướng trên lưới vật cản và làm mượt đường đi bằng kiểm tra tầm nhìn trực tiếp.
- **Tài liệu tham chiếu:** Hàm `FindPath` trong `z.exe`.
- **Đầu vào:** Điểm xuất phát `(StartX, StartY)` và điểm đích `(DestX, DestY)`.
- **Đầu ra:** File `crates/jx2-nav/src/pathfinding.rs`, `crates/jx2-nav/src/smoothing.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Tìm ra đường đi ngắn nhất vòng qua các chướng ngại vật.
  - [ ] Xử lý an toàn khi điểm đích nằm trong vùng cản tuyệt đối (tự động chọn ô hợp lệ gần đích nhất).
  - [ ] Tốc độ thực thi tìm đường < 3 ms cho quãng đường 500 bước.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-nav --test pathfinding_tests
  ```

---

### TASK-12-03: Cài đặt Bộ Điều Khiển Chuyển Động & Gửi Gói Tin Di Chuyển
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Xây dựng `MovementController` đưa nhân vật di chuyển dọc theo danh sách Waypoints, tự động gửi `c2s_walk`/`c2s_run` lên server.
- **Tài liệu tham chiếu:** Gói tin di chuyển trong `jx2-protocol`.
- **Đầu vào:** Chuỗi Waypoints từ thuật toán A* và tốc độ chạy của nhân vật.
- **Đầu ra:** File `crates/jx2-nav/src/controller.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Nhân vật di chuyển trơn tru qua từng điểm mốc mà không dừng lại giữa chừng.
  - [ ] Khi gần tới điểm đích, tự động giảm tốc và dừng lại đúng ô đã bấm.
  - [ ] Bấm chuột liên tục sang hướng mới đổi đường đi tức thì.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-nav --test controller_tests
  ```

---

### TASK-12-04: Cài đặt Bộ Bù Trễ Vị Trí (Position Reconciliation & LERP)
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Khử giật lag vị trí giữa client và server khi mạng chậm bằng kỹ thuật nội suy tuyến tính LERP.
- **Tài liệu tham chiếu:** Cơ chế đồng bộ trong `z.exe`.
- **Đầu vào:** Gói tin `s2c_syncpos` từ GameServer.
- **Đầu ra:** File `crates/jx2-nav/src/reconciliation.rs` và `crates/jx2-nav/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Nhân vật không bao giờ bị hiện tượng dịch chuyển tức thời giật giật khi độ trễ mạng biến động từ 50ms đến 200ms.
  - [ ] Cung cấp API trọn vẹn kết nối với `jx2-world` và `jx2-render`.
  - [ ] Xuất bản bản build alpha của crate `jx2-nav`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-nav
  ```

