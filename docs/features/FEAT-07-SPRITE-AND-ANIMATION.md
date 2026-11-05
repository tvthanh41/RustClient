# FEAT-07: Render Sprite 2D & Model Nhân Vật 3D/Animation
## SPR Sprite Format Parser, 3D Mesh Skeletal Animation & Paperdoll Compositor

> **Metadata:**
> - **Mã tính năng:** `FEAT-07`
> - **Mức độ ưu tiên:** `P1 (Core Gameplay - Cốt lõi trải nghiệm)`
> - **Độ phức tạp:** `9/10`
> - **Tổng số session ước tính:** `8 sessions (~40 giờ)`
> - **Module gốc Kingsoft:** `represent3.dll` (`iRepresentShell`, parser SPR, 3D model engine)
> - **Crate đích trong Rust:** `crates/jx2-render` (submodules `spr`, `mesh`, `anim`, `paperdoll`)

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Khác với Võ Lâm Truyền Kỳ 1 (thuần túy 2D sprite), Võ Lâm Truyền Kỳ 2 sử dụng công nghệ đồ họa lai đặc biệt do Kingsoft phát triển:

1. **Định dạng Sprite 2D (`.spr`):**
   - Sử dụng cho: Quái vật thông thường, NPC, icon kỹ năng/vật phẩm, đồ đạc trong nhà, hiệu ứng chiêu thức (lửa, băng, chưởng pháp) và toàn bộ các thành phần giao diện UI.
   - Cấu trúc SPR của Kingsoft: Header chứa Magic (`SPR\0` hoặc biến thể nén), số hướng (`Directions`: 1, 8 hoặc 16 hướng quay), số khung hình mỗi hướng (`FramesPerDir`), điểm neo gốc tọa độ (`Anchor Point X, Y`), bảng màu (Color Palette 256 màu) và các khung hình nén bằng thuật toán RLE (Run-Length Encoding) có kênh trong suốt (Alpha/Color Keying).
2. **Model Nhân Vật 3D & Hoạt Ảnh Khung Xương (3D Skeletal Animation):**
   - Sử dụng cho: Nhân vật người chơi, thú cưỡi (ngựa, hổ), trùm thế giới (Boss).
   - Mô hình được lưu trữ dưới dạng lưới đa giác 3D (Mesh) kết hợp khung xương (Bone Hierarchy) và các chuyển động hoạt ảnh (Idle, Run, Attack, Hurt, Die, Cast).
3. **Hệ Thống Ghép Trang Bị Động (Paperdoll Compositor):**
   - Nhân vật không phải là một mô hình đơn lẻ mà được ghép từ nhiều lớp thành phần (Slots): Thân thể cơ bản + Kiểu tóc/Nón + Áo + Quần + Vũ khí (Kiếm, Đao, Thương, Cung, Bút, Đàn) + Phi phong + Thú cưỡi.
   - Khi người chơi thay đổi một món đồ trên F3, hệ thống phải thay thế mảnh ghép tương ứng trong tích tắc mà khung xương chuyển động vẫn đồng bộ 100%.
4. **Sắp Xếp Độ Sâu Trục Z (Isometric Depth Sorting):**
   - Trong không gian chiếu nghiêng 2.5D, thứ tự vẽ (Draw Order) cực kỳ quan trọng: Thực thể nào có tọa độ $Y$ thế giới lớn hơn (ở gần phía dưới màn hình hơn) bắt buộc phải được vẽ đè lên thực thể có $Y$ nhỏ hơn (ở phía xa).

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P1 (Cốt lõi).** Phân hệ này quyết định toàn bộ diện mạo của thế giới kiếm hiệp sống động: nhìn thấy nhân vật di chuyển, múa kiếm, quái vật xuất hiện và chiêu thức bùng nổ.
- **Chiến lược đa nền tảng:**
  - Giải mã hoàn toàn định dạng nhị phân `.spr` bằng Rust an toàn (loại bỏ nguy cơ lỗi đọc quá vùng nhớ bộ đệm của mã C cổ điển).
  - Sử dụng GPU Instancing và dynamic vertex buffer trong `wgpu` để kết xuất đồng thời hàng trăm nhân vật và hiệu ứng trên màn hình mà không tụt FPS.

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-07.1: Bộ Giải Mã File Sprite SPR 2D (`SprParser`)**
   - Đọc Header, Palette và giải mã luồng bitstream nén RLE.
   - Trích xuất điểm neo (Anchor $X, Y$) để căn chỉnh chân nhân vật cắm đúng vào mặt đất.
   - Chuyển đổi khung hình thành định dạng RGBA8 tiêu chuẩn đưa lên GPU.
2. **SUB-07.2: Quản Lý Hoạt Ảnh Sprite & Máy Thời Gian (`SprAnimationController`)**
   - Xác định hướng quay của thực thể (8 hướng: Đông, Tây, Nam, Bắc, Đông Bắc, Tây Bắc, Đông Nam, Tây Nam).
   - Điều khiển tốc độ khung hình (Frame Rate), lặp vô tận (Looping) hoặc chạy 1 lần (One-Shot như chiêu thức).
3. **SUB-07.3: Bộ Nạp Mô Hình 3D & Khung Xương JX2 (`MeshParser & Skeleton`)**
   - Phân tích định dạng tệp 3D độc quyền của Kingsoft trong `data/resource.pak`.
   - Nạp các đỉnh (Vertices), tọa độ chất liệu (UV), chỉ số mặt (Indices) và ma trận khung xương (Bone Transforms).
4. **SUB-07.4: Hệ Thống Ghép Trang Bị Động (Paperdoll Engine)**
   - Ghép nối trang bị vũ khí, giáp trụ vào các khớp nối (Socket Nodes) của nhân vật.
   - Quản lý hiệu ứng phát sáng vũ khí (+7, +10, +15 lấp lánh).
5. **SUB-07.5: Bộ Sắp Xếp Độ Sâu Z-Order & Render Queue**
   - Gom toàn bộ Sprite, Model và Địa hình vào một danh sách hiển thị (Render List).
   - Thuật toán sắp xếp nhanh $O(N \log N)$ theo giá trị độ sâu biểu kiến $Depth = (X + Y) \times 1000 + Z$.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-07-01: Phân tích Header và Bảng màu (Palette) của file SPR
- **Thời lượng ước tính:** `4.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Đọc và parse cấu trúc tệp `.spr` từ VFS, giải mã bảng màu 256 màu và thông số số hướng/khung hình.
- **Tài liệu tham chiếu:** Cấu trúc file `.spr` trong `represent3.dll` và các file mẫu trong `Spr.pak`.
- **Đầu vào:** File `tintuc_bg.spr` hoặc file quái vật trong `Spr.pak`.
- **Đầu ra:** File `crates/jx2-render/src/spr/header.rs`, `crates/jx2-render/src/spr/palette.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Nhận diện đúng Magic signature và phiên bản của file SPR.
  - [ ] Trích xuất đúng mảng 256 màu RGBA của Palette.
  - [ ] Đọc đúng số hướng quay và số khung hình/hướng.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-render --test spr_header_tests
  ```

---

### TASK-07-02: Cài đặt bộ giải nén RLE Frame của file SPR ra RGBA Pixel Buffer
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Giải mã thuật toán nén RLE từng khung hình của file SPR thành mảng byte RGBA8 hoàn chỉnh có kênh Alpha trong suốt.
- **Tài liệu tham chiếu:** Thuật toán giải nén SPR RLE của Kingsoft.
- **Đầu vào:** Khối dữ liệu nén của Frame 0 thuộc Hướng 0.
- **Đầu ra:** File `crates/jx2-render/src/spr/decompress.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Giải mã khung hình ra mảng `[u8; Width * Height * 4]`.
  - [ ] Vùng trong suốt (Color Keying) có Alpha = 0, vùng nhìn thấy có Alpha = 255.
  - [ ] Xuất thử ảnh đã giải mã ra định dạng `.png` và xem bằng phần mềm xem ảnh Windows thấy khớp 100% hình gốc.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-render --example dump_spr_to_png
  ```

---

### TASK-07-03: Cài đặt Sprite Animation Controller & Căn Chỉnh Anchor Point
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Xây dựng struct `SpriteAnimation` tự động cập nhật khung hình theo thời gian và căn chỉnh đúng tọa độ điểm neo chân nhân vật.
- **Tài liệu tham chiếu:** Cơ chế diễn hoạt trong `represent3.dll`.
- **Đầu vào:** File SPR chuyển động bước đi của NPC/Quái vật.
- **Đầu ra:** File `crates/jx2-render/src/spr/animation.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Chuyển đổi mượt mà giữa các khung hình theo tốc độ FPS quy định.
  - [ ] Khi đổi hướng quay (0..8 hướng), khung hình chuyển sang hướng tương ứng ngay lập tức.
  - [ ] Chân nhân vật không bị trượt hoặc giật khi thay đổi khung hình.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-render --test spr_anim_tests
  ```

---

### TASK-07-04: Xây dựng bộ nạp 3D Mesh & Skinning Khung Xương JX2
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Đọc và parse tệp mô hình 3D nhân vật JX2 từ `resource.pak`, nạp các đỉnh và ma trận khung xương.
- **Tài liệu tham chiếu:** Định dạng model 3D trong `resource.pak` và `represent3.dll`.
- **Đầu vào:** File mesh mẫu của nhân vật nam/nữ.
- **Đầu ra:** File `crates/jx2-render/src/mesh/parser.rs`, `crates/jx2-render/src/mesh/skeleton.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Đọc đúng số lượng đỉnh, mặt tam giác và khớp xương.
  - [ ] Tính toán ma trận biến đổi xương theo từng khung hình hoạt ảnh.
  - [ ] Tạo được Vertex Buffer và Index Buffer trong WGPU.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-render --test mesh_tests
  ```

---

### TASK-07-05: Cài đặt Paperdoll Compositor ghép trang bị nhân vật
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Xây dựng hệ thống ghép nối trang bị nhiều lớp (Thân + Áo + Quần + Vũ khí + Nón) trên cùng 1 bộ khung xương nhân vật.
- **Tài liệu tham chiếu:** Lớp `KRepresentPlayer` trong `represent3.dll`.
- **Đầu vào:** Cấu hình trang bị của người chơi.
- **Đầu ra:** File `crates/jx2-render/src/paperdoll/compositor.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Ghép đúng vị trí vũ khí vào bàn tay nhân vật.
  - [ ] Khi nhân vật vung kiếm, kiếm chuyển động khít khao theo cánh tay.
  - [ ] Hỗ trợ đổi trang bị trong tích tắc không bị giật lag.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-render --test paperdoll_tests
  ```

---

### TASK-07-06: Thuật toán Sắp xếp Độ sâu Z-Sorting cho Thế giới 2.5D
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Xây dựng hàng đợi vẽ `RenderQueue` tự động sắp xếp hàng trăm thực thể (Player, NPC, Quái vật, Cây cối, Nhà cửa) theo đúng thứ tự trước-sau trong không gian isometric.
- **Tài liệu tham chiếu:** Thuật toán Z-sorting trong `represent3.dll`.
- **Đầu vào:** Danh sách 50 thực thể đứng ở các vị trí khác nhau trên cùng 1 màn hình.
- **Đầu ra:** File `crates/jx2-render/src/scene/z_order.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Thực thể đứng trước luôn che khuất thực thể đứng sau.
  - [ ] Nhân vật đi sau gốc cây hoặc bức tường bị che khuất chính xác.
  - [ ] Tốc độ sắp xếp <0.5 ms cho 1,000 thực thể trên màn hình.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-render --test z_order_tests
  ```

---

### TASK-07-07: Viết Shader WGPU render Sprite và Model 3D kết hợp
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Viết shader WGSL hỗ trợ vẽ cả Sprite 2D (Texture Quad có Alpha test) và 3D Mesh (Vertex skinning) lên cùng một cảnh quan bản đồ.
- **Tài liệu tham chiếu:** Shader của `represent3.dll`.
- **Đầu vào:** Dữ liệu Sprite và Model từ các task trước.
- **Đầu ra:** File `crates/jx2-render/src/shaders/entity.wgsl`, `crates/jx2-render/src/scene/renderer.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Vẽ được một nhân vật 3D đang chạy và một con quái vật 2D Sprite đứng cạnh nhau trên bản đồ đã dựng ở FEAT-06.
  - [ ] Hiệu ứng ánh sáng môi trường tác động đồng đều lên cả nhân vật và quái vật.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-render --example render_entities_on_map
  ```

---

### TASK-07-08: Hệ thống Hiệu ứng Kỹ năng & Hạt Phép Thuật (Visual FX & Trails)
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Cài đặt hệ thống vẽ vệt kiếm khí (Weapon Trail), quả cầu lửa bốc cháy, tia sét và hiệu ứng hòa trộn Additive Blending cho chiêu thức.
- **Tài liệu tham chiếu:** Các file SPR hiệu ứng trong `image.pak` và `resource.pak`.
- **Đầu vào:** SPR hiệu ứng kỹ năng.
- **Đầu ra:** File `crates/jx2-render/src/vfx/particle.rs`, `crates/jx2-render/src/vfx/trail.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Hiệu ứng hòa trộn phát sáng rực rỡ (Additive Blending: `One, One`).
  - [ ] Vệt chém kiếm bám theo quỹ đạo vũ khí một cách mềm mại.
  - [ ] Đóng gói hoàn chỉnh submodule đồ họa của `jx2-render`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-render --example render_vfx
  ```

