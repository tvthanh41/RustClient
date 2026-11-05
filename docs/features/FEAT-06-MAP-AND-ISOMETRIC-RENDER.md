# FEAT-06: Bản Đồ, Tọa Độ Đẳng Cự 2.5D & Render Địa Hình
## 2.5D Isometric World Projection, Map Tile Streaming & WGPU Terrain Renderer

> **Metadata:**
> - **Mã tính năng:** `FEAT-06`
> - **Mức độ ưu tiên:** `P1 (Core Gameplay - Cốt lõi trải nghiệm)`
> - **Độ phức tạp:** `9/10`
> - **Tổng số session ước tính:** `7 sessions (~35 giờ)`
> - **Module gốc Kingsoft:** `represent3.dll` (`iRepresentShell`), `z.exe` (`KSubWorld`, `KRegion`)
> - **Crate đích trong Rust:** `crates/jx2-render`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Thế giới game Võ Lâm Truyền Kỳ 2 sử dụng góc nhìn hình chiếu trục đo nghiêng (Isometric 2.5D Projection). Để hiển thị một bản đồ rộng lớn (như Biện Kinh, Tương Dương, Thiếu Lâm Tự, Nhạn Môn Quan), Kingsoft tổ chức dữ liệu bản đồ theo kiến trúc phân vùng:

1. **Hệ Thống Tọa Độ & Phép Chiếu Đẳng Cự (Isometric Projection):**
   - Tọa độ thế giới thực (World Coordinates: $X, Y, Z$) được chuyển đổi sang tọa độ pixel màn hình (Screen Coordinates: $X_{screen}, Y_{screen}$) theo công thức chiếu nghiêng:
     $$X_{screen} = (X - Y) \times \frac{TileWidth}{2} - CamX$$
     $$Y_{screen} = (X + Y) \times \frac{TileHeight}{2} - Z_{elevation} - CamY$$
   - Ngược lại, khi người chơi click chuột trên màn hình, client phải chuyển đổi ngược từ Screen Pixel sang Tile Coordinate để biết người chơi bấm vào ô đất nào.
2. **Cấu Trúc Tệp Bản Đồ (`.wor` và `.map`):**
   - Tệp `.wor` (World Descriptor): Mô tả tổng thể bản đồ, kích thước (chiều rộng x chiều dài theo Region), danh sách các tệp `.map` thành phần.
   - Tệp `.map` (Region Map): Chứa dữ liệu của từng Region (mỗi Region gồm 16 x 32 cells). Mỗi cell chứa:
     - ID của viên gạch mặt đất (Ground Tile Texture ID).
     - Thuộc tính cản (Obstacle Flag: đi được, cản đi, cản đạn bay, nước).
     - Độ cao địa hình ($Z$ elevation).
     - Màu sắc ánh sáng cục bộ (Vertex Color / Lightmap).
3. **Cơ Chế Nạp Bản Đồ Lưới 9 Vùng (9-Region Active Grid Streaming):**
   - Không nạp toàn bộ bản đồ khổng lồ vào RAM cùng một lúc. Client chỉ duy trì đúng **9 Region xung quanh nhân vật** (vùng trung tâm và 8 vùng bao quanh).
   - Khi nhân vật bước qua ranh giới vùng, hệ thống tự động tải vùng mới phía trước và giải phóng vùng cũ phía sau trong luồng nền (background streaming).
4. **Hệ Thống Chiếu Sáng Ngày & Đêm (Ambient Lighting System):**
   - Đổi màu sắc ánh sáng môi trường theo thời gian thực (chu kỳ 24h trong game) dựa trên bảng màu cấu hình trong `config.ini`: `MIDNIGHT`, `DAWN`, `MORNING`, `FORENOON`, `NOON`, `DUSK`, `EVENING`.

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P1 (Cốt lõi).** Là phân hệ dựng hình không gian trực quan, hiển thị toàn bộ cảnh quan kiếm hiệp của trò chơi.
- **Chiến lược đa nền tảng:**
  - `represent3.dll` nguyên bản của Kingsoft gọi trực tiếp DirectX 9 (`d3d9.dll`), hoàn toàn không chạy được trên Linux hoặc macOS nếu không qua các lớp dịch Wine/Proton.
  - Crate `jx2-render` xây dựng trên nền tảng **`wgpu`** (chuẩn WebGPU mở):
    - Tự động phát ra mã máy đồ họa tối ưu cho từng nền tảng: **DirectX 12 / Vulkan** trên Windows, **Vulkan** trên Linux, và **Metal** trên macOS.
    - Cơ chế gộp lệnh vẽ (Batch Quad Rendering): Gom hàng ngàn viên gạch tile thành 1 lệnh vẽ duy nhất (`DrawIndexedInstanced`), tăng FPS lên gấp nhiều lần so với engine 2008 của Kingsoft.

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-06.1: Bộ Chuyển Đổi Tọa Độ Đẳng Cự 2.5D (Isometric Math Engine)**
   - Chuyển đổi hai chiều: `WorldToScreen` và `ScreenToWorld`.
   - Tính toán camera viewport, giới hạn di chuyển camera trong biên bản đồ.
2. **SUB-06.2: Bộ Phân Tích Định Dạng File Bản Đồ (.WOR & .MAP)**
   - Nạp tệp `.wor` đọc thông tin kích thước và danh sách Region.
   - Nạp tệp `.map` trích xuất thông tin từng cell (Tile ID, cờ cản, độ cao $Z$).
3. **SUB-06.3: Quản Lý Nạp Động 9-Region Grid (Map Streaming)**
   - Theo dõi tọa độ nhân vật chính.
   - Tự động nạp và giải phóng Region theo lưới $3 \times 3$ bất đồng bộ từ VFS.
4. **SUB-06.4: Pipeline Render Địa Hình WGPU (Terrain Tilemap Renderer)**
   - Quản lý Texture Atlas chứa các viên gạch tile mặt đất.
   - Shader WGSL tính toán ánh sáng ngày/đêm (`[TIMEAMBIENT]`) và màu sắc đỉnh.
   - Gom batch quads vẽ toàn bộ mặt đất trong 1 Pass duy nhất.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-06-01: Cài đặt hệ thống toán học chiếu nghiêng Isometric 2.5D
- **Thời lượng ước tính:** `3.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Tạo crate `jx2-render`, viết module toán học chuyển đổi tọa độ giữa không gian thế giới isometric và pixel màn hình.
- **Tài liệu tham chiếu:** Công thức chiếu tọa độ trong `represent3.dll`.
- **Đầu vào:** Tọa độ Tile (ví dụ: `X=1500, Y=3000, Z=0`), kích thước tile gốc `(64, 32)`.
- **Đầu ra:** File `crates/jx2-render/src/iso_math.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Hàm `world_to_screen` và `screen_to_world` cho ra kết quả nghịch đảo chính xác đến từng pixel.
  - [ ] Quản lý vị trí Camera mượt mà, hỗ trợ zoom camera `0.5x`, `1.0x`, `2.0x`.
  - [ ] Unit test với 100 cặp tọa độ biên.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-render --test iso_math_tests
  ```

---

### TASK-06-02: Cài đặt bộ phân tích file bản đồ .WOR và .MAP của Kingsoft
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Đọc và giải mã dữ liệu nhị phân của các file `.wor` và `.map` từ thư mục `maps/` trong VFS.
- **Tài liệu tham chiếu:** Cấu trúc file map trích xuất trong `D:\Games\Volam\Client-2021-Offline-Original\data\maps_c.pak`.
- **Đầu vào:** File `maps/world01.wor` (map Biện Kinh) và các file `.map` tương ứng.
- **Đầu ra:** File `crates/jx2-render/src/map/parser.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Đọc đúng kích thước bản đồ theo Region (Width, Height).
  - [ ] Trích xuất được ma trận cells gồm Tile Texture ID, cờ vật cản (Obstacle bitmask) và độ cao.
  - [ ] Unit test parse thành công 1 Region hoàn chỉnh.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-render --test map_parser_tests
  ```

---

### TASK-06-03: Xây dựng cơ chế quản lý 9-Region Grid Streaming
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Viết struct `RegionGrid` duy trì danh sách 9 Region đang hoạt động quanh camera, tự động nạp/hủy khi nhân vật di chuyển.
- **Tài liệu tham chiếu:** Cơ chế `KSubWorld::LoadRegion` trong `z.exe`.
- **Đầu vào:** Dòng di chuyển của nhân vật qua các Region.
- **Đầu ra:** File `crates/jx2-render/src/map/streaming.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Xác định đúng Region trung tâm và 8 Region lân cận.
  - [ ] Cơ chế nạp bất đồng bộ không làm khựng vòng lặp render.
  - [ ] Giải phóng bộ nhớ của các Region nằm ngoài tầm nhìn một cách an toàn.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-render --test streaming_tests
  ```

---

### TASK-06-04: Khởi tạo WGPU Graphics Context & Pipeline Render Cơ Bản
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Kết nối cửa sổ `winit` với `wgpu`, tạo Adapter, Device, Queue và Swapchain đa nền tảng.
- **Tài liệu tham chiếu:** Tiêu chuẩn WGPU 0.20+ trong Rust.
- **Đầu vào:** Cửa sổ `winit::window::Window` từ `jx2-app`.
- **Đầu ra:** File `crates/jx2-render/src/gpu/context.rs`, `crates/jx2-render/src/gpu/pipeline.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Khởi tạo thành công backend đồ họa (DirectX 12 trên Windows, Vulkan trên Linux, Metal trên macOS).
  - [ ] Xóa màn hình với màu xanh nền game kiếm hiệp (`Color::BLACK` hoặc màu chỉ định).
  - [ ] Xử lý sự kiện thay đổi kích thước cửa sổ (Resize) đúng chuẩn.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-render --example clear_screen
  ```

---

### TASK-06-05: Cài đặt Texture Atlas cho các viên gạch Tile mặt đất
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Gom hàng trăm ảnh tile gạch nền nhỏ từ VFS thành các Texture Atlas lớn (`2048x2048` hoặc `4096x4096`) trong bộ nhớ GPU.
- **Tài liệu tham chiếu:** Các file texture ảnh nền trong `image.pak`.
- **Đầu vào:** Danh sách ảnh tile gạch nền.
- **Đầu ra:** File `crates/jx2-render/src/gpu/atlas.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Thuật toán đóng gói hình chữ nhật (Bin Packing) ghép tile không chồng lấn.
  - [ ] Tính toán đúng tọa độ UV tương ứng cho từng Tile ID.
  - [ ] Đẩy texture lên VRAM thông qua `wgpu::Queue::write_texture`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-render --test atlas_tests
  ```

---

### TASK-06-06: Viết Shader WGSL và Render Batch Tilemap hoàn chỉnh
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Viết shader WGSL vẽ toàn bộ lưới tile của 9 Region bằng cơ chế Batch Quad Drawing, tích hợp màu sắc ngày/đêm.
- **Tài liệu tham chiếu:** Cấu hình ánh sáng `[TIMEAMBIENT]` trong `config.ini`.
- **Đầu vào:** Dữ liệu 9 Region đang active và bảng màu thời gian.
- **Đầu ra:** File `crates/jx2-render/src/shaders/terrain.wgsl`, `crates/jx2-render/src/map/terrain_renderer.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Dựng hình được toàn bộ mặt đất của bản đồ Biện Kinh lên màn hình.
  - [ ] Ánh sáng thay đổi mượt mà theo thời gian (Sáng, Trưa, Chiều, Tối).
  - [ ] Đạt tốc độ hiển thị >60 FPS mượt mà.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-render --example render_map
  ```

---

### TASK-06-07: Tích hợp Di chuyển Camera & Tương tác Click Chuột trên Bản đồ
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Cho phép dùng phím mũi tên hoặc kéo chuột để di chuyển camera quanh bản đồ; click chuột in ra tọa độ ô đất đã click.
- **Tài liệu tham chiếu:** Thao tác chuột trong game gốc.
- **Đầu vào:** Sự kiện chuột từ `jx2-app`.
- **Đầu ra:** File `crates/jx2-render/src/map/camera_controller.rs` và `crates/jx2-render/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Camera bám sát theo vị trí chỉ định.
  - [ ] Click chuột trên màn hình xác định chính xác Tile Coordinate và Region tương ứng.
  - [ ] Xuất bản bản build alpha của crate `jx2-render`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-render --example interactive_map
  ```

