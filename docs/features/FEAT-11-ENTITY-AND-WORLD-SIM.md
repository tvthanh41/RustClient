# FEAT-11: Quản Lý Thực Thể Thế Giới & Máy Trạng Thái (Entity State Machine)
## KPlayer, KNpc, KRegion Spatial Partitioning & Character State Machine

> **Metadata:**
> - **Mã tính năng:** `FEAT-11`
> - **Mức độ ưu tiên:** `P1 (Core Gameplay - Cốt lõi trải nghiệm)`
> - **Độ phức tạp:** `8/10`
> - **Tổng số session ước tính:** `6 sessions (~30 giờ)`
> - **Module gốc Kingsoft:** `z.exe` (`KPlayer`, `KNpc`, `KSubWorld`, `KRegion`)
> - **Crate đích trong Rust:** `crates/jx2-world`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Trọng tâm của thế giới trực tuyến trong Võ Lâm Truyền Kỳ 2 là việc quản lý hàng ngàn thực thể (Entities) cùng tồn tại và biến đổi trạng thái trong thời gian thực:

1. **Phân Loại Thực Thể (Entity Taxonomy):**
   - **Nhân vật người chơi chính (Local Player):** Do client trực tiếp điều khiển qua chuột/bàn phím, lưu trữ đầy đủ toàn bộ thuộc tính chi tiết, hành trang, cây kỹ năng.
   - **Người chơi khác (Remote Players):** Chỉ nhận dữ liệu đồng bộ từ server (tọa độ, hướng quay, trang bị đang mặc, động tác hoạt ảnh, thanh máu).
   - **Quái vật & NPC (`KNpc`):** Quái thường, quái tinh anh, trùm thế giới (Boss), NPC giao nhiệm vụ, tiểu nhị, chủ tiệm thuốc. Mỗi NPC có loại hình (`Kind`: Monster, Dialog, Shop), cấp độ, phe phái, thanh máu và danh hiệu hiển thị trên đầu.
2. **Máy Trạng Thái Nhân Vật (Character State Machine):**
   - Mọi thực thể sống đều vận hành theo một máy trạng thái hữu hạn (FSM):
     - `Idle`: Đứng yên thở, quan sát.
     - `Walk`: Đi bộ (tốc độ chậm, không tiêu hao thể lực).
     - `Run`: Chạy nhanh (tiêu hao điểm thể lực).
     - `Sit`: Ngồi thiền định (tăng tốc độ hồi máu và nội lực).
     - `Riding`: Cưỡi trên lưng ngựa/hổ (tăng mạnh tốc độ di chuyển, thay đổi bộ hoạt ảnh).
     - `CastSkill`: Thi triển võ công (có thời gian vận công - Charge Time, thời gian xuất chiêu - Cast Time, và thời gian phục hồi sau chiêu - Recovery Time).
     - `Hurt`: Bị đánh giật lùi (Stagger / Hit Reaction).
     - `Stun`: Bị bất động/choáng (không nhận lệnh điều khiển trong $N$ giây).
     - `Dead`: Chết nằm trên mặt đất, chờ gói tin hồi sinh.
3. **Phân Vùng Không Gian 9 Vùng (Spatial Partitioning in KRegion):**
   - Mỗi Region quản lý một danh sách thực thể đang đứng trong phạm vi địa lý của nó.
   - Khi nhân vật chính di chuyển, hệ thống chỉ truy vấn và render các thực thể nằm trong 9 Region lân cận, loại trừ hoàn toàn việc lặp qua toàn bộ hàng ngàn thực thể trên toàn server.
4. **Bảng Tên & Thanh Máu Trên Đầu (Overhead Nameplates & HUD):**
   - Hiển thị tên người chơi (màu trắng, đỏ nếu đồ sát), tên bang hội trong ngoặc `[ ]`, danh xưng/danh hiệu màu tím hoặc vàng, thanh máu (HP Bar) màu đỏ/xanh lá cây.

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P1 (Cốt lõi).** Chi phối toàn bộ hành vi, sự xuất hiện và tương tác của thế giới sống động trong game.
- **Chiến lược hiện đại hóa bằng Rust:**
  - Game gốc của Kingsoft quản lý bằng mảng tĩnh toàn cục cố định kích thước (`Npc[1024]`, `Player[256]`), dễ gây tràn mảng khi có quá nhiều người tụ tập (như sự kiện Tống Kim hay Công Thành Chiến).
  - Crate `jx2-world` sử dụng kiến trúc lưu trữ thực thể hiệu năng cao (`SlotMap` với Generational Indexing):
    - Tuyệt đối an toàn trước lỗi truy cập con trỏ vào thực thể đã bị xóa (Use-after-free).
    - Cung cấp cơ chế Spatial Hashing giúp tra cứu cực nhanh: "Tìm con quái vật gần con trỏ chuột nhất" chỉ trong vài micro-giây.

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-11.1: Kho Lưu Trữ Thực Thể Thế Giới (`EntityManager & WorldState`)**
   - Quản lý vòng đời thực thể: Sinh ra (`Spawn`), Cập nhật (`Update`), Hủy bỏ (`Despawn`).
   - Cung cấp ID thực thể an toàn (`EntityId = (Index, Generation)`).
2. **SUB-11.2: Máy Trạng Thái Hoạt Ảnh & Hành Vi (`CharacterStateMachine`)**
   - Quản lý chuyển đổi trạng thái hợp lệ (ví dụ: Không thể vừa `Sit` vừa `CastSkill`).
   - Đồng bộ trạng thái với hoạt ảnh SPR hoặc 3D Model tương ứng.
3. **SUB-11.3: Quản Lý Phân Vùng Thực Thể Theo Vùng (`SpatialPartitioning`)**
   - Đưa thực thể vào danh sách của `Region` tương ứng theo tọa độ $X, Y$.
   - Tự động di chuyển thực thể giữa các danh sách khi nó bước qua ranh giới Region.
4. **SUB-11.4: Bảng Tên, Thanh Máu & Danh Hiệu Trên Đầu (Nameplate Renderer)**
   - Tính toán tọa độ đầu của thực thể trên màn hình.
   - Vẽ thanh máu biến thiên (HP Bar) và chuỗi tên tiếng Việt có màu sắc tương ứng với bang hội và cờ PK.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-11-01: Xây dựng cấu trúc dữ liệu Thực thể & EntityManager bằng SlotMap
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Tạo crate `jx2-world`, thiết kế struct `PlayerEntity` và `NpcEntity`, xây dựng kho lưu trữ `EntityManager` hỗ trợ sinh/hủy thực thể an toàn.
- **Tài liệu tham chiếu:** Struct `tagNpc`, `tagPlayer` trong `z.exe`.
- **Đầu vào:** Thông số thực thể từ gói tin `s2c_playerspawn`.
- **Đầu ra:** File `crates/jx2-world/src/entity.rs`, `crates/jx2-world/src/manager.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Thêm 1,000 thực thể vào bộ nhớ và xóa ngẫu nhiên 500 thực thể mà không gây lỗi phân mảnh.
  - [ ] Tra cứu thực thể bằng `EntityId` đạt thời gian $O(1)$.
  - [ ] Ngăn chặn hoàn toàn việc truy xuất vào ID cũ đã bị giải phóng.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-world --test entity_manager_tests
  ```

---

### TASK-11-02: Cài đặt Máy Trạng Thái Nhân Vật (Character State Machine)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Xây dựng máy trạng thái với đầy đủ các hành vi: Đứng, Đi, Chạy, Ngồi, Cưỡi ngựa, Xuất chiêu, Bị thương, Chết.
- **Tài liệu tham chiếu:** Các enum hành động `DO_STAND`, `DO_WALK`, `DO_RUN`, `DO_SKILL` trong Kingsoft C++.
- **Đầu vào:** Mã trạng thái từ gói tin `s2c_syncpos` và lệnh điều khiển người chơi.
- **Đầu ra:** File `crates/jx2-world/src/state_machine.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Xử lý đúng thời gian duy trì của từng trạng thái (ví dụ thời gian vung kiếm kéo dài 12 ticks).
  - [ ] Chuyển đổi trạng thái mượt mà (chạy $\rightarrow$ dừng $\rightarrow$ đứng yên).
  - [ ] Unit test bao phủ 100% các nhánh chuyển đổi trạng thái hợp lệ và không hợp lệ.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-world --test state_machine_tests
  ```

---

### TASK-11-03: Cài đặt Hệ thống Phân vùng Không gian theo Region (Spatial Partitioning)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Gán thực thể vào các ô lưới Region $16 \times 32$ cells, cung cấp hàm truy vấn nhanh các thực thể nằm trong bán kính quan sát của Camera.
- **Tài liệu tham chiếu:** Lớp `KRegion` trong `z.exe`.
- **Đầu vào:** Vị trí của 500 thực thể phân bố trên bản đồ.
- **Đầu ra:** File `crates/jx2-world/src/spatial.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Cập nhật vị trí thực thể qua lại giữa các Region trong thời gian < 1 micro-giây.
  - [ ] Truy vấn danh sách thực thể trong 9 Region quanh người chơi cực nhanh.
  - [ ] Hàm `find_nearest_entity(mouse_world_pos, radius) -> Option<EntityId>`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-world --test spatial_tests
  ```

---

### TASK-11-04: Xây dựng hệ thống Nameplate & Thanh Máu trên đầu nhân vật
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Kết nối `jx2-world` với `jx2-render` và `jx2-text` để vẽ thanh máu HP và tên tiếng Việt lơ lửng trên đầu mỗi thực thể.
- **Tài liệu tham chiếu:** Quy chuẩn màu tên (trắng, vàng, đỏ, xanh) trong game gốc.
- **Đầu vào:** Tỷ lệ phần trăm máu `current_hp / max_hp`, tên nhân vật, tên bang hội.
- **Đầu ra:** File `crates/jx2-world/src/nameplate.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Thanh máu co giãn chính xác theo tỷ lệ phần trăm máu.
  - [ ] Tên nhân vật nằm chính giữa trên đầu thực thể, không bị lệch khi nhân vật chuyển động.
  - [ ] Màu sắc tên hiển thị đúng cờ PK.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-world --example nameplate_demo
  ```

---

### TASK-11-05: Tích hợp Gói tin Đồng bộ Thực thể từ Mạng (FEAT-05 $\rightarrow$ FEAT-11)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Tiếp nhận các gói tin `s2c_playerspawn`, `s2c_npcspawn`, `s2c_entitydestroy` từ `jx2-protocol` để tự động tạo và cập nhật thực thể trong `EntityManager`.
- **Tài liệu tham chiếu:** Opcodes đồng bộ thực thể trong `jx2-protocol`.
- **Đầu vào:** Luồng gói tin thực thể từ GameServer.
- **Đầu ra:** File `crates/jx2-world/src/sync.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Khi server gửi thông báo có quái vật xuất hiện, quái vật lập tức được sinh ra trong `EntityManager`.
  - [ ] Khi quái vật bị tiêu diệt hoặc người chơi chạy đi xa, thực thể được xóa sạch khỏi bộ nhớ.
  - [ ] Đạt độ trễ xử lý gói tin < 1 ms.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-world --test sync_tests
  ```

---

### TASK-11-06: Hoàn thiện Vòng lặp Mô phỏng Thế giới (World Simulation Loop)
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Viết hàm `world.tick(dt)` chạy trên nhịp cố định 18 TPS, cập nhật toàn bộ máy trạng thái, vị trí nội suy và đẩy danh sách thực thể sang tầng đồ họa.
- **Tài liệu tham chiếu:** Hàm `KSubWorld::Activate` trong `z.exe`.
- **Đầu vào:** Nhịp tick từ `jx2-app`.
- **Đầu ra:** File `crates/jx2-world/src/world.rs` và `crates/jx2-world/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Mô phỏng ổn định 1,000 thực thể đồng thời mà CPU chiếm dụng < 5%.
  - [ ] Cung cấp API trọn vẹn cho client chính.
  - [ ] Xuất bản bản build alpha của crate `jx2-world`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-world
  ```

