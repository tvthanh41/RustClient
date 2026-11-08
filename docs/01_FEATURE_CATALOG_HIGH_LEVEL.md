# Danh Mục Toàn Diện 20 Tính Năng Lớn Của Game Client (Kingsoft JX2) + Feature Bảo Trì
## Đánh Giá Mức Độ Quan Trọng & Chiến Lược Chuyển Đổi Sang Rust

> **Tài liệu tham chiếu cấp cao:** Bản danh mục này tổng hợp toàn bộ các phân hệ mà Kingsoft đã xây dựng cho game client trong hơn 10 năm phát triển, phân tích vai trò thực tế trong binary gốc `z.exe` / `z_bin.exe` / hệ sinh thái DLL, và xác lập chiến lược chuyển đổi sang Rust an toàn, có khả năng chạy trên nhiều hệ điều hành.

---

## 1. Bảng Tổng Quan Ma Trận Tính Năng & Đánh Giá

| ID | Tên Tính Năng Lớn | Độ Quan Trọng | Tác Động Khi Thiếu | Đóng Gói Binary Gốc | Giải Pháp Rust Hiện Đại |
| :---: | :--- | :---: | :--- | :--- | :--- |
| **FEAT-01** | Hệ Thống Tệp Ảo (VFS) & Gói PAK | **P0 (Sống còn)** | Game không nạp được bất kỳ tệp dữ liệu, ảnh, map, script nào $\rightarrow$ Crash ngay khi bật | `engine.dll` / `Shiina.dll` (`g_OpenFile`, `g_FileNameHash`) | Crate `jx2-vfs`: mmap, băm chuỗi, giải nén aPLib/zlib thuần Rust |
| **FEAT-02** | Khởi Tạo Cửa Sổ & Vòng Lặp Game Loop | **P0 (Sống còn)** | Không tạo được cửa sổ ứng dụng, không nhận được chuột/phím, không có Game Loop | `z.exe` (Win32 API `CreateWindowEx`, `PeekMessage`) | Crate `jx2-app`: `winit` / `sdl2`, game loop cố định 18 TPS logic / uncap FPS render |
| **FEAT-03** | Bộ Phân Tích Cấu Hình & Bảng Dữ Liệu | **P0 (Sống còn)** | Không đọc được `package.ini`, `config.ini`, các bảng cân bằng `settings/*.txt` | `KIniFile`, `KTabFile` trong `engine.dll` | Crate `jx2-data`: Parser INI & TSV (Tab-Separated Values) không cấp phát thừa |
| **FEAT-04** | Tầng Mạng TCP, Mã Hóa & Session | **P0 (Sống còn)** | Không kết nối được tới máy chủ `Bishop` và `GameServer`, không đăng nhập được | `rainbow.dll` (Winsock2 `WSASocket`, IOCP / Select) | Crate `jx2-net`: `tokio` TCP async stream, thuật toán mã hóa TEA / Cipher gốc |
| **FEAT-05** | Bộ Đóng/Gói Giao Thức & Điều Phối | **P1 (Cốt lõi)** | Không xử lý được gói tin server gửi về, nhân vật bị đứng yên, không đồng bộ dữ liệu | `KProtocolProcess` (~200 opcodes `s2c_*`, `c2s_*`) | Crate `jx2-protocol`: `binrw` hoặc macro sinh mã nhị phân packet an toàn |
| **FEAT-06** | Bản Đồ, Tọa Độ Đẳng Cự & Render 2.5D | **P1 (Cốt lõi)** | Màn hình đen, không hiển thị mặt đất, cảnh quan, chướng ngại vật hay ánh sáng bản đồ | `represent3.dll` (`iRepresentShell`), `KSubWorld` | Crate `jx2-render`: Render tile map WGPU (DirectX12/Vulkan/Metal), quản lý camera |
| **FEAT-07** | Render Sprite 2D & Model 3D/Animation | **P1 (Cốt lõi)** | Không nhìn thấy nhân vật, quái vật, NPC, vũ khí, hiệu ứng đòn đánh | `represent3.dll` (Parser `.spr`, mesh 3D JX2, skeletal anim) | Crate `jx2-render`: Giải mã frame SPR, ghép trang bị Paperdoll động, Mesh skinning |
| **FEAT-08** | Font Chữ, TCVN3/GBK & Bản Địa Hóa | **P1 (Cốt lõi)** | Chữ tiếng Việt bị lỗi font (toàn ký tự lạ), không đọc được tên NPC hay chỉ số vật phẩm | `KFont` (Render font bitmap/GDI, bảng mã TCVN3/GBK) | Crate `jx2-text`: Chuyển mã TCVN3/CP1258 sang UTF-8, rasterize bằng `ab_glyph` |
| **FEAT-09** | Âm Thanh Hiệu Ứng & Nhạc Nền BGM | **P2 (Trải nghiệm)** | Game hoàn toàn im lặng, mất không khí kiếm hiệp và phản hồi thính giác khi đánh quái | `sound.dll` (DirectSound, phát file WAV, MP3) | Crate `jx2-audio`: `kira` hoặc `rodio`, phát nhạc nền không chặn (non-blocking) |
| **FEAT-10** | Hệ Thống Khung Giao Diện KWnd | **P1 (Cốt lõi)** | Không có nút bấm, không có ô kéo thả, không hiển thị được bất kỳ cửa sổ nào | `DawnUI` (57 lớp widget C++ kế thừa `KWndWindow`) | Crate `jx2-ui`: Cây thực thể widget, điều phối sự kiện chuột hover/click, kéo thả ô |
| **FEAT-11** | Thực Thể Thế Giới & Máy Trạng Thái | **P1 (Cốt lõi)** | Thế giới không có thực thể, nhân vật không có máu/mana, không có hành vi sinh tử | `KPlayer`, `KNpc`, `KRegion` trong `z.exe` | Crate `jx2-world`: Quản lý thực thể ECS/Registry, máy trạng thái State Machine |
| **FEAT-12** | Di Chuyển, Tìm Đường A* & Đồng Bộ | **P1 (Cốt lõi)** | Bấm chuột nhân vật không chạy, kẹt vào núi/nước, lệch vị trí nghiêm trọng với server | `KObstacleDef`, `KRegion`, thuật toán tìm đường A* | Crate `jx2-nav`: Lưới chướng ngại vật bitmask, giải thuật A* tìm đường liên vùng |
| **FEAT-13** | Kỹ Năng Võ Công & Đạn Đạo Missile | **P1 (Cốt lõi)** | Không đánh được quái, không tung được chiêu, không có chưởng bay, kiếm khí | `KSkill`, `KMissle` trong `z.exe` | Crate `jx2-combat`: Cây kỹ năng ngũ hành, tính toán thời gian hồi chiêu, đạn đạo bay |
| **FEAT-14** | Vật Phẩm, Hành Trang F4 & Trang Bị F3 | **P1 (Cốt lõi)** | Không nhặt được đồ, không mặc được trang bị, túi đồ trống trơn | `KItem`, `KItemSet`, `KUiEquipPad`, `KUiBag` | Crate `jx2-item`: Ma trận ô chứa đồ, hệ thống trang bị, tính toán thuộc tính cộng dồn |
| **FEAT-15** | Bộ 249 Màn Hình Giao Diện KUi | **P2 (Trải nghiệm)** | Thiếu các bảng giao diện chuyên biệt (Bang hội, Sư đồ, Chiến trường, Bảng xếp hạng) | 249 lớp C++ `KUi*` nạp layout từ `Ui/*.ini` | Crate `jx2-screens`: Nạp schema INI của từng màn hình, binding dữ liệu thực thể |
| **FEAT-16** | Tương Tác NPC, Hội Thoại & Nhiệm Vụ | **P2 (Nội dung)** | Không nói chuyện được với NPC, không mở được shop mua máu/mana, không làm được Q | `KUiNpcDialog`, `KTask`, liên kết script Lua server | Crate `jx2-quest`: Cây hội thoại phân nhánh, giao diện thương nhân mua/bán |
| **FEAT-17** | Kênh Chat, Bang Hội, Tổ Đội & Xã Hội | **P2 (Xã hội)** | Người chơi không chat được với nhau, không lập party chia exp, không có bang hội | `KUiChat`, `KTeam`, `KTong`, `KStall` | Crate `jx2-social`: Kênh chat phân luồng, hệ thống tổ đội, giao dịch giữa 2 người |
| **FEAT-18** | Máy Ảo Lua & Điều Phối Phím Tắt | **P2 (Kịch bản)** | Không chạy được các kịch bản UI, phím tắt Esc/F1-F12 bị lỗi xung đột modal window | `lualibdll.dll` (Lua 4.0), `KShortcutKeyCentre` | Crate `jx2-script`: Máy ảo Lua nhẹ, quản lý phím tắt thông minh (SmartEsc) |
| **FEAT-19** | Đa Nền Tảng Linux/macOS & Đóng Gói | **P3 (Mở rộng)** | Game chỉ chạy được trên Windows x86, phụ thuộc vào DLL cũ 32-bit | Build target MSVC x86 (`z.exe`) | Crate `jx2-desktop`: Hỗ trợ biên dịch Linux x86_64, Windows x64, macOS Apple Silicon |
| **FEAT-20** | Fix Bug Tích Hợp & Sự Cố Hạ Tầng | **P1 (Độ tin cậy)** | Test xanh giả tạo, lỗi flaky/crash thoát tiến trình bị bỏ qua, nợ kỹ thuật không có mã theo dõi | *(không áp dụng — bug trong mã Rust của dự án)* | Feature sống: mỗi bug một task Task-20-YY + mã B-xx, bắt buộc bằng chứng tái lập + đo tần suất; fix phải có test ở đúng tầng hoặc workaround có điều kiện |

---

## 2. Phân Tích Kỹ Thuật Chi Tiết Từng Tính Năng

### FEAT-01: Hệ Thống Tệp Ảo (VFS) & Quản Lý Gói PAK
- **Phân tích Kingsoft:** Kingsoft sử dụng định dạng gói `.pak` với header 32 bytes (`PACK`), bảng băm 16 bytes/file (`uHash`, `uOffset`, `uUncompressedSize`, `uCompressedSize`), thuật toán nén từ điển bitstream **aPLib** và hàm băm đa thức `g_FileNameHash`. VFS nạp cấu hình `package.ini` và hỗ trợ cơ chế ghi đè tệp ngoài ổ đĩa trước gói PAK.
- **Tầm quan trọng:** **P0**. Mọi tài nguyên đồ họa, âm thanh, dữ liệu chỉ số nhân vật, map, script đều nằm trong các gói PAK (`resource.pak`, `settings_c.pak`, `Ui.pak`...).
- **Chiến lược Rust:** Xây dựng crate `jx2-vfs` sử dụng `memmap2` để ánh xạ bộ nhớ cực nhanh không tốn RAM, giải mã aPLib 100% bằng Rust an toàn, hỗ trợ đọc đồng thời qua nhiều luồng.

### FEAT-02: Khởi Tạo Cửa Sổ & Vòng Lặp Game Loop
- **Phân tích Kingsoft:** Binary gốc gọi `CreateWindowExA` tạo cửa sổ Win32, lồng vòng lặp `PeekMessageA` và timer nội bộ 18 FPS cho logic và 60 FPS cho DirectX 9 render.
- **Tầm quan trọng:** **P0**. Là trái tim điều phối chu trình sống của ứng dụng.
- **Chiến lược Rust:** Dùng thư viện `winit` tiêu chuẩn của Rust, đảm bảo hỗ trợ tức thì Windows, Linux (X11 & Wayland) và macOS. Tách Game Loop thành 2 tần số: Fixed Timestep 18 TPS cho mô phỏng logic game và Uncapped/VSync FPS cho renderer.

### FEAT-03: Bộ Phân Tích Cấu Hình & Bảng Dữ Liệu TSV/INI
- **Phân tích Kingsoft:** 2 lớp cốt lõi `KIniFile` (đọc file `.ini` có section và key-value) và `KTabFile` (đọc bảng dữ liệu phân cách bởi dấu Tab `.txt`). Hầu hết logic thuộc tính trang bị, quái vật, skill đều được nạp từ các file này.
- **Tầm quan trọng:** **P0**. Cần thiết ngay từ giây đầu tiên để đọc `package.ini`, `config.ini` và các file `settings/*.txt`.
- **Chiến lược Rust:** Viết parser chuyên dụng trong `jx2-data` dạng zero-copy slice string, tự động nhận diện encoding ANSI/GBK/UTF-8.

### FEAT-04: Tầng Mạng TCP, Mã Hóa & Quản Lý Session
- **Phân tích Kingsoft:** `rainbow.dll` xử lý kết nối TCP socket tới `Bishop` (cổng 5622) để xác thực tài khoản và `GameServer` (cổng 32489) để vào game. Dữ liệu gói tin được đóng gói theo khung: `Header (Length, PacketID) + Payload + Checksum`, mã hóa đối xứng (TEA/Cipher).
- **Tầm quan trọng:** **P0**. Không có mạng thì client không thể tương tác với thế giới trực tuyến.
- **Chiến lược Rust:** Sử dụng `tokio` async I/O, tách riêng luồng đọc và ghi, tích hợp heartbeat ping-pong tự động chống mất kết nối.

### FEAT-05: Bộ Đóng/Gói Giao Thức & Điều Phối Tin Nhắn
- **Phân tích Kingsoft:** Lớp `KProtocolProcess` chứa switch-case khổng lồ xử lý ~200 mã lệnh `s2c_*` (Server to Client) và `c2s_*` (Client to Server): đồng bộ vị trí, cập nhật máu, nhận tin chat, thông báo trang bị rơi, v.v.
- **Tầm quan trọng:** **P1**. Cầu nối ngữ nghĩa giữa Server và Client.
- **Chiến lược Rust:** Định nghĩa enum các gói tin trong Rust với macro tuần tự hóa (serialization) an toàn, loại trừ hoàn toàn nguy cơ tràn bộ đệm (buffer overflow).

### FEAT-06: Bản Đồ, Tọa Độ Đẳng Cự 2.5D & Render Địa Hình
- **Phân tích Kingsoft:** Bản đồ Võ Lâm 2 được cấu thành từ các file `.wor`, `.map` chia theo vùng (Region), mỗi cell gồm nhiều lớp: gạch nền (ground tile), vật cản (obstacle), hiệu ứng ánh sáng (dynamic light / ambient day-night). Hệ tọa độ chiếu nghiêng isometric 2.5D.
- **Tầm quan trọng:** **P1**. Môi trường sống của toàn bộ người chơi trong game.
- **Chiến lược Rust:** Sử dụng `wgpu` để dựng pipeline render tilemap hiện đại, gom lệnh vẽ (batching), hỗ trợ zoom mượt và khử răng cưa.

### FEAT-07: Render Sprite 2D & Model Nhân Vật 3D/Animation
- **Phân tích Kingsoft:** JX2 là bước chuyển mình từ 2D sang 2.5D: quái vật và cảnh quan dùng định dạng Sprite `.spr` nhiều hướng, trong khi nhân vật người dùng kết hợp mesh 3D và khung xương hoạt ảnh, ghép trang bị động (Paperdoll).
- **Tầm quan trọng:** **P1**. Thể hiện hình ảnh toàn bộ thực thể trong game.
- **Chiến lược Rust:** Viết bộ giải mã `.spr` trích xuất sprite sheet và nạp vào Texture Atlas của GPU; viết bộ nạp mesh 3D JX2 hiển thị chuyển động mượt mà.

### FEAT-08: Font Chữ, TCVN3/GBK & Bản Địa Hóa
- **Phân tích Kingsoft:** Bản tiếng Việt sử dụng bảng mã TCVN3 (ABC tiêu chuẩn cũ) kết hợp font hệ thống bitmap hoặc GDI. Đoạn text hỗ trợ định dạng màu sắc inline `<color=red>`.
- **Tầm quan trọng:** **P1**. Ảnh hưởng trực tiếp đến khả năng đọc hiểu nội dung của người chơi Việt Nam.
- **Chiến lược Rust:** Bộ chuyển đổi bảng mã TCVN3/CP1258 sang chuẩn UTF-8 toàn cầu; render chữ sắc nét bằng thư viện TTF đa nền tảng (`cosmic-text` hoặc `ab_glyph`).

### FEAT-09: Âm Thanh Hiệu Ứng & Nhạc Nền BGM
- **Phân tích Kingsoft:** `sound.dll` quản lý DirectSound: phát file nhạc nền `.mp3` theo từng khu vực bản đồ và các file hiệu ứng âm thanh `.wav` khi bước chân, chém kiếm, tung chiêu thức.
- **Tầm quan trọng:** **P2**. Tăng cảm xúc và tính chân thực cho game.
- **Chiến lược Rust:** Sử dụng `kira` cho phép fade nhạc nền mượt mà khi chuyển map, phát âm thanh không đồng bộ không gây khựng hình.

### FEAT-10: Hệ Thống Khung Giao Diện Cơ Sở KWnd
- **Phân tích Kingsoft:** Nhân `DawnUI` chứa 57 lớp C++: `KWndWindow`, `KWndButton`, `KWndImage`, `KWndText`, `KWndList`, `KWndObjMatrix`... Các control nhận sự kiện chuột, bàn phím và vẽ lên màn hình theo thứ tự phân tầng z-order.
- **Tầm quan trọng:** **P1**. Nền tảng để xây dựng 249 màn hình giao diện.
- **Chiến lược Rust:** Xây dựng hệ thống UI Control linh hoạt, hỗ trợ skinning từ file INI gốc của Kingsoft.

### FEAT-11: Thực Thể Thế Giới, Player & NPC State Machine
- **Phân tích Kingsoft:** Mọi nhân vật và quái vật trong game đều là thực thể kế thừa từ `KCharacterBase` với máy trạng thái: Đứng yên (Idle), Đi bộ (Walk), Chạy (Run), Xuất chiêu (Skill), Ngồi (Sit), Choáng (Stun), Bị đánh (Hurt), Chết (Death).
- **Tầm quan trọng:** **P1**. Chi phối toàn bộ hành vi sống còn của thế giới game.
- **Chiến lược Rust:** Mô hình hóa máy trạng thái bằng `enum` Rust rõ ràng, ngăn chặn trạng thái bất hợp lệ.

### FEAT-12: Di Chuyển, Tìm Đường A* & Đồng Bộ Vị Trí
- **Phân tích Kingsoft:** Lưới bản đồ chia thành các ô cản (Obstacle: đi được, cản đi lại, cản đạn bay, bay qua được). Khi người chơi click chuột, client chạy thuật toán A* để vẽ đường đi ngắn nhất, gửi tọa độ đích lên server và nội suy vị trí hiển thị mượt mà.
- **Tầm quan trọng:** **P1**. Đảm bảo di chuyển chuẩn xác, không xuyên tường, không giật hình.
- **Chiến lược Rust:** Thuật toán A* tối ưu trên mảng nhị phân phẳng, dự đoán và bù trễ mạng (client-side prediction).

### FEAT-13: Kỹ Năng Võ Công & Đạn Đạo Missile
- **Phân tích Kingsoft:** Hệ thống võ công thập đại môn phái (Thiếu Lâm, Võ Đang, Đường Môn, Nga Mi, Cái Bang...) với cây kỹ năng chủ động, bị động, chiêu thức đánh lan, chiêu thức đạn đạo (`KMissle` bay theo góc hoặc đuổi mục tiêu), hiệu ứng ngũ hành.
- **Tầm quan trọng:** **P1**. Trọng tâm của gameplay đối kháng, cày cuốc, PK và chiến trường Tống Kim.
- **Chiến lược Rust:** Tách biệt dữ liệu chiêu thức (`settings/skill.txt`) và engine diễn hoạt hiệu ứng, kiểm soát chính xác từng frame ra đòn.

### FEAT-14: Vật Phẩm, Hành Trang F4 & Trang Bị F3
- **Phân tích Kingsoft:** Quản lý kho đồ dạng ma trận ô vuông (`KWndObjMatrix`), hỗ trợ cầm kéo thả vật phẩm, 10–25 ô trang bị (vũ khí, nón, áo, quần, trang sức, thú cưỡi, phi phong, mật tịch), chỉ số ngẫu nhiên, độ bền, khảm ngọc.
- **Tầm quan trọng:** **P1**. Hệ sinh thái kinh tế và sức mạnh nhân vật.
- **Chiến lược Rust:** Struct dữ liệu rõ ràng, logic kéo thả an toàn, tính toán lực chiến và thuộc tính nhân vật tức thì.

### FEAT-15: Bộ 249 Màn Hình Giao Diện Người Dùng KUi
- **Phân tích Kingsoft:** 249 lớp `KUi*` đại diện cho từng cửa sổ: F3 Thuộc tính, F4 Túi đồ, F5 Kỹ năng, F11 Nhiệm vụ, Bản đồ nhỏ MiniMap, Bản đồ lớn TAB, Bảng bang hội, Sư đồ, Đấu trường, Bảng xếp hạng.
- **Tầm quan trọng:** **P2**. Cung cấp đầy đủ toàn bộ giao diện chức năng của game gốc.
- **Chiến lược Rust:** Module hóa từng màn hình, nạp layout trực tiếp từ `Ui/*.ini` gốc để giữ nguyên vẹn 100% tỷ lệ hình ảnh cổ điển.

### FEAT-16: Tương Tác NPC, Hội Thoại & Nhiệm Vụ
- **Phân tích Kingsoft:** Khi click vào NPC, client gửi yêu cầu lên server, nhận về danh sách lựa chọn hội thoại, hiển thị bảng `KUiNpcDialog`. Hỗ trợ mở cửa hàng buôn bán thuốc/trang bị, mở rương chứa đồ (thương khố), nhận/trả nhiệm vụ.
- **Tầm quan trọng:** **P2**. Trục cốt truyện và hoạt động thường nhật trong game.
- **Chiến lược Rust:** Pipeline hội thoại phản hồi nhanh, giao diện thương nhân trực quan.

### FEAT-17: Kênh Chat, Bang Hội, Tổ Đội & Giao Dịch
- **Phân tích Kingsoft:** Khung chat đa kênh (Thế giới, Môn phái, Đội ngũ, Bang hội, Mật), hiển thị link trang bị màu mè; hệ thống lập tổ đội chia sẻ điểm kinh nghiệm; bang hội và công thành chiến; giao dịch 1-1 và bày bán hàng rong tại Biện Kinh/Tương Dương.
- **Tầm quan trọng:** **P2**. Linh hồn kết nối cộng đồng người chơi.
- **Chiến lược Rust:** Xử lý tin nhắn văn bản giàu định dạng (Rich Text), cơ chế giao dịch 2 bước khóa và xác nhận an toàn tuyệt đối.

### FEAT-18: Máy Ảo Lua & Điều Phối Phím Tắt
- **Phân tích Kingsoft:** Kingsoft nhúng máy ảo Lua để viết kịch bản giao diện và điều khiển client (`Ui/autoexec.lua`). Hệ thống phím tắt `KShortcutKeyCentre` điều phối phím nóng F1-F12, phím số 1-8 và phím Esc.
- **Tầm quan trọng:** **P2**. Cung cấp khả năng tùy biến script và sửa dứt điểm các lỗi kinh điển như crash khi bấm phím Esc.
- **Chiến lược Rust:** Tích hợp máy ảo Lua hiện đại hoặc bộ quản lý phím tắt Rust thông minh (`SmartEsc`), loại trừ xung đột modal window.

### FEAT-19: Đa Nền Tảng Linux/macOS & Đóng Gói Binary
- **Phân tích Kingsoft:** Binary gốc phụ thuộc 100% vào Windows PE 32-bit (x86), DirectX 9 và Win32 API.
- **Tầm quan trọng:** **P3**. Mở rộng tương lai của dự án lên Linux (Steam Deck, Ubuntu) và macOS (Apple Silicon).
- **Chiến lược Rust:** Viết mã thuần Rust tuân thủ chuẩn POSIX và đồ họa `wgpu`, cho phép biên dịch chéo (`cross-compilation`) thành các bản cài đặt native trên từng hệ điều hành mà không cần qua giả lập Wine.

### FEAT-20: Fix Bug Tích Hợp & Sự Cố Hạ Tầng
- **Phân tích:** Bug phát hiện trong lúc làm task khác (crash driver/GPU, flaky test, doc↔code lệch) thường bị bỏ qua vì `không thuộc scope`; đây là kênh ghi nhận chính thức.
- **Tầm quan trọng:** **P1** về độ tin cậy (không phải tính năng người chơi thấy).
- **Chiến lược Rust:** Giữ CI sạch và tái lập được — mỗi bug có task + mã, có số liệu trước/sau, workaround phải ghi điều kiện áp dụng; bug do driver/hệ điều hành thì giảm thiểu trong mã (ví dụ giới hạn `wgpu::Backends` cho context headless).
