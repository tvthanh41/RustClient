# Kiến Trúc Tái Sinh Client Võ Lâm Truyền Kỳ 2 Bằng Rust (RustClient)
## Master Index & Kiến Trúc Tổng Thể Cho AI Agent & Lập Trình Viên

> **Mục tiêu tối thượng:** Tái thiết lập toàn bộ tệp nhị phân game client gốc (`z.exe` / `z_bin.exe` ~ 5.24 MB cùng hệ sinh thái DLL của Kingsoft) sang **100% Rust hiện đại**.
> - **Loại bỏ vĩnh viễn việc patch RAM / Assembly Hook:** Mọi thay đổi logic, giao diện, trang bị, công thức tính toán và giao thức đều được lập trình bằng ngôn ngữ Rust bậc cao, an toàn kiểu (`type-safe`), chống tràn bộ nhớ (`memory-safe`) và hiệu năng ngang ngửa C++.
> - **Mở rộng hỗ trợ Đa Nền Tảng (Cross-Platform):** Tách bạch tầng trừu tượng phần cứng (HAL) để client có thể biên dịch và chạy nguyên bản (native) trên **Windows, Linux và macOS** thay vì bị trói buộc vào Win32 API cổ điển.

---

## 1. Sơ Đồ Kiến Trúc Hệ Thống (System Architecture Map)

Toàn bộ hệ thống client được tổ chức thành 7 tầng phân hệ (Layered Architecture) độc lập, giao tiếp với nhau qua các Interface và Event Bus rõ ràng:

```mermaid
flowchart TB
    subgraph L7 ["TẦNG 7: GIAO DIỆN NGƯỜI DÙNG & TƯƠNG TÁC (UI & Interaction)"]
        direction LR
        KUI_SCREENS["249 Màn hình Giao diện (KUi)<br/>F3 Nhân vật, F4 Túi đồ, F5 Kỹ năng, Bản đồ, v.v."]
        KWND_WIDGETS["Khung Giao diện Cơ sở (KWnd)<br/>Window, Button, Text, Image, ObjMatrix, ScrollBar"]
        INPUT_DISPATCH["Điều Phối Sự Kiện Chuột / Phím<br/>KShortcutKeyCentre, SmartEsc, Hotkeys"]
    end

    subgraph L6 ["TẦNG 6: LOGIC GAMEPLAY & CHIẾN ĐẤU (Simulation & Game Rules)"]
        direction LR
        COMBAT_SKILL["Võ Công & Chiến Đấu (KSkill)<br/>Cây kỹ năng, Thời gian hồi chiêu, Buff/Debuff"]
        MISSILE_SYS["Hệ thống Đạn Đạo (KMissle)<br/>Quỹ đạo, Tương tác va chạm, Tia phép"]
        ITEM_EQUIP["Vật Phẩm & Trang Bị (KItem)<br/>Độ bền, Thuộc tính ngũ hành, Khảm nạm"]
        QUEST_NPC["Nhiệm Vụ & Hội Thoại NPC<br/>Cây lựa chọn, Cửa hàng, Kho đồ"]
    end

    subgraph L5 ["TẦNG 5: THỰC THỂ & QUẢN LÝ THẾ GIỚI (Entities & Spatial Grid)"]
        direction LR
        PLAYER_ENTITY["Nhân Vật Chính (KPlayer)<br/>Máy trạng thái di chuyển, ngồi, cưỡi ngựa, thi triển"]
        NPC_MONSTER["Quái & NPC (KNpc)<br/>Trạng thái AI, Thanh máu đầu, Danh hiệu"]
        WORLD_REGION["Thế Giới Bản Đồ (KSubWorld & KRegion)<br/>Lưới 9 vùng (9-Region Active Grid), Chuyển map"]
        PATHFINDING["Tìm Đường A* & Điều Hướng<br/>Lưới chướng ngại vật, Click-to-move"]
    end

    subgraph L4 ["TẦNG 4: HIỂN THỊ ĐỒ HỌA & ÂM THANH (Presentation & Audio)"]
        direction LR
        MAP_RENDER["Render Map 2.5D Isometric<br/>Lưới Tile đẳng cự, Đổ bóng, Đổi màu ngày/đêm"]
        SPR_ANIM["Bộ Giải Mã Sprite & Model (SPR/Mesh)<br/>Khung hình chuyển động, Ghép trang bị (Paperdoll)"]
        FONT_TEXT["Bộ Xử Lý Font Chữ & Bản Địa Hóa<br/>Chuyển mã TCVN3 / UTF-8, Render Font TTF"]
        AUDIO_ENGINE["Hệ Thống Âm Thanh (Audio)<br/>Phát nhạc nền BGM (OGG/MP3), Hiệu ứng SFX 2D/3D"]
    end

    subgraph L3 ["TẦNG 3: MẠNG & GIAO THỨC TRUYỀN THÔNG (Network & Protocol)"]
        direction LR
        TCP_SESSION["Quản Lý Kết Nối TCP Không Đồng Bộ<br/>Bắt tay (Handshake), Giữ kết nối (Ping/Pong)"]
        PACKET_CODEC["Mã Hóa & Giải Mã Gói Tin<br/>Thuật toán TEA / Stream Cipher, Chống giả mạo"]
        DISPATCHER["Bộ Phân Phối Giao Thức (Dispatcher)<br/>Phân loại ~200 opcodes s2c_* và c2s_*"]
    end

    subgraph L2 ["TẦNG 2: DỮ LIỆU & HỆ THỐNG TỆP ẢO (VFS & Data Pipeline)"]
        direction LR
        VFS_PAK["Hệ Thống Tệp Ảo (Virtual File System)<br/>Đọc gói PAK, Băm g_FileNameHash, Giải nén aPLib"]
        INI_TAB_PARSER["Trình Phân Tích Cấu Hình<br/>KIniFile, KTabFile (TSV), Dữ liệu cân bằng game"]
        LUA_RUNTIME["Máy Ảo Kịch Bản (Lua Engine)<br/>Tích hợp kịch bản giao diện và điều khiển client"]
    end

    subgraph L1 ["TẦNG 1: HẠ TẦNG NỀN TẢNG & ĐA HỆ ĐIỀU HÀNH (Platform Abstraction Layer - HAL)"]
        direction LR
        HAL_WINDOW["Quản Lý Cửa Sổ & Vòng Lặp (Winit/SDL)<br/>Hỗ trợ Windows, Linux (X11/Wayland), macOS"]
        HAL_GPU["Tầng Đồ Họa Đa Nền Tảng (WGPU / Vulkan)<br/>Trừu tượng hóa DirectX9 cổ điển sang API đồ họa hiện đại"]
        HAL_THREADS["Đa Luồng & Bộ Nhớ An Toàn<br/>Rayon threadpool, Quản lý tài nguyên bất đồng bộ"]
    end

    L7 --> L6
    L6 --> L5
    L5 --> L4
    L6 --> L3
    L5 --> L3
    L7 --> L2
    L6 --> L2
    L4 --> L1
    L3 --> L1
    L2 --> L1
```

---

## 2. Bảng Danh Mục 19 Tính Năng Lớn (Master Feature Catalog)

Dưới đây là 19 tính năng lớn bao trùm toàn bộ khối lượng công việc đồ sộ mà Kingsoft đã phát triển trong suốt hơn 10 năm cho dòng game Kiếm Hiệp Tình Duyên 2 (Võ Lâm Truyền Kỳ 2). Mỗi tính năng được xếp hạng ưu tiên theo chuẩn kỹ thuật phần mềm:
- **P0 (Critical - Bắt buộc làm trước):** Nền móng hạ tầng dữ liệu, cửa sổ, mạng; không có các tính năng này thì client không thể khởi động hoặc kết nối máy chủ.
- **P1 (Core Gameplay - Cốt lõi trải nghiệm):** Di chuyển, render bản đồ, nhân vật, giao thức mạng, chiến đấu, trang bị.
- **P2 (Game Systems - Tính năng mở rộng):** Màn hình UI chi tiết, hội thoại NPC, âm thanh, chat, bang hội.
- **P3 (Refinement & Cross-Platform Packaging):** Đóng gói đa nền tảng Linux/macOS, tối ưu hiệu năng đồ họa.

| Mã Tính Năng | Tên Tính Năng Chính | Module Gốc Kingsoft | Mức Độ Ưu Tiên | Độ Phức Tạp (1-10) | Ước Tính Sessions (5h/session) | File Tài Liệu Chi Tiết |
| :--- | :--- | :--- | :---: | :---: | :---: | :--- |
| **FEAT-01** | Hệ Thống Tệp Ảo & Quản Lý Gói PAK | `engine.dll` / `Shiina.dll` | **P0** | 7/10 | 4 sessions (20h) | [FEAT-01-VFS-AND-PAK.md](features/FEAT-01-VFS-AND-PAK.md) |
| **FEAT-02** | Khởi Tạo Cửa Sổ & Vòng Lặp Game Loop | `z.exe` (WinMain) | **P0** | 6/10 | 3 sessions (15h) | [FEAT-02-PLATFORM-AND-LOOP.md](features/FEAT-02-PLATFORM-AND-LOOP.md) |
| **FEAT-03** | Bộ Phân Tích Cấu Hình & Bảng Dữ Liệu TSV/INI | `KIniFile`, `KTabFile` | **P0** | 5/10 | 3 sessions (15h) | [FEAT-03-CONFIG-AND-DATA.md](features/FEAT-03-CONFIG-AND-DATA.md) |
| **FEAT-04** | Tầng Mạng TCP, Mã Hóa & Quản Lý Session | `rainbow.dll` | **P0** | 8/10 | 5 sessions (25h) | [FEAT-04-NETWORK-TRANSPORT.md](features/FEAT-04-NETWORK-TRANSPORT.md) |
| **FEAT-05** | Bộ Đóng/Gói Giao Thức & Điều Phối Tin Nhắn | `KProtocolProcess` | **P1** | 9/10 | 8 sessions (40h) | [FEAT-05-PROTOCOL-DISPATCHER.md](features/FEAT-05-PROTOCOL-DISPATCHER.md) |
| **FEAT-06** | Bản Đồ, Tọa Độ Đẳng Cự 2.5D & Render Địa Hình | `represent3.dll`, `KSubWorld` | **P1** | 9/10 | 7 sessions (35h) | [FEAT-06-MAP-AND-ISOMETRIC-RENDER.md](features/FEAT-06-MAP-AND-ISOMETRIC-RENDER.md) |
| **FEAT-07** | Render Sprite 2D & Model Nhân Vật 3D/Animation | `represent3.dll` | **P1** | 9/10 | 8 sessions (40h) | [FEAT-07-SPRITE-AND-ANIMATION.md](features/FEAT-07-SPRITE-AND-ANIMATION.md) |
| **FEAT-08** | Bộ Xử Lý Font Chữ, TCVN3/GBK & Định Dạng Text | `KFont`, `represent3.dll` | **P1** | 6/10 | 3 sessions (15h) | [FEAT-08-FONT-AND-TYPOGRAPHY.md](features/FEAT-08-FONT-AND-TYPOGRAPHY.md) |
| **FEAT-09** | Hệ Thống Âm Thanh SFX & Nhạc Nền BGM Streamer | `sound.dll` | **P2** | 5/10 | 3 sessions (15h) | [FEAT-09-AUDIO-ENGINE.md](features/FEAT-09-AUDIO-ENGINE.md) |
| **FEAT-10** | Hệ Thống Khung Giao Diện Cơ Sở KWnd | `DawnUI` (57 classes) | **P1** | 8/10 | 6 sessions (30h) | [FEAT-10-WIDGET-FRAMEWORK.md](features/FEAT-10-WIDGET-FRAMEWORK.md) |
| **FEAT-11** | Thực Thể Thế Giới, Player & NPC State Machine | `KPlayer`, `KNpc`, `KRegion` | **P1** | 8/10 | 6 sessions (30h) | [FEAT-11-ENTITY-AND-WORLD-SIM.md](features/FEAT-11-ENTITY-AND-WORLD-SIM.md) |
| **FEAT-12** | Di Chuyển, Tìm Đường A* & Đồng Bộ Vị Trí | `KObstacleDef`, `KRegion` | **P1** | 7/10 | 4 sessions (20h) | [FEAT-12-MOVEMENT-AND-PATHFINDING.md](features/FEAT-12-MOVEMENT-AND-PATHFINDING.md) |
| **FEAT-13** | Chiến Đấu, Kỹ Năng Võ Công & Đạn Đạo Missile | `KSkill`, `KMissle` | **P1** | 9/10 | 7 sessions (35h) | [FEAT-13-COMBAT-SKILL-MISSILE.md](features/FEAT-13-COMBAT-SKILL-MISSILE.md) |
| **FEAT-14** | Vật Phẩm, Hành Trang F4 & Trang Bị F3 | `KItem`, `KItemSet` | **P1** | 8/10 | 6 sessions (30h) | [FEAT-14-ITEM-AND-INVENTORY.md](features/FEAT-14-ITEM-AND-INVENTORY.md) |
| **FEAT-15** | Bộ 249 Màn Hình Giao Diện Người Dùng KUi | `KUi*` (249 classes) | **P2** | 9/10 | 10 sessions (50h) | [FEAT-15-UI-SCREENS-COLLECTION.md](features/FEAT-15-UI-SCREENS-COLLECTION.md) |
| **FEAT-16** | Tương Tác NPC, Hội Thoại & Nhiệm Vụ | `KUiNpcDialog`, `KTask` | **P2** | 6/10 | 4 sessions (20h) | [FEAT-16-NPC-DIALOG-QUEST.md](features/FEAT-16-NPC-DIALOG-QUEST.md) |
| **FEAT-17** | Kênh Chat, Bang Hội, Tổ Đội & Giao Dịch | `KUiChat`, `KTong`, `KTeam` | **P2** | 6/10 | 4 sessions (20h) | [FEAT-17-CHAT-AND-SOCIAL.md](features/FEAT-17-CHAT-AND-SOCIAL.md) |
| **FEAT-18** | Máy Ảo Lua, Scripting Client & Phím Tắt | `lualibdll.dll`, `KKeyCentre` | **P2** | 7/10 | 4 sessions (20h) | [FEAT-18-LUA-AND-AUTOMATION.md](features/FEAT-18-LUA-AND-AUTOMATION.md) |
| **FEAT-19** | Đa Nền Tảng Linux/macOS & Đóng Gói Binary | `Cargo.toml`, Cross-toolchain | **P3** | 6/10 | 3 sessions (15h) | [FEAT-19-CROSS-PLATFORM-PACKAGING.md](features/FEAT-19-CROSS-PLATFORM-PACKAGING.md) |

---

## 3. Lộ Trình Triển Khai Theo Giai Đoạn (Execution Roadmap)

```mermaid
flowchart LR
    P0["Giai Đoạn 0: Nền Móng Hạ Tầng<br/>(FEAT-01, FEAT-02, FEAT-03)<br/>10 sessions (~50h)"]
    P1["Giai Đoạn 1: Mạng & Giao Thức<br/>(FEAT-04, FEAT-05)<br/>13 sessions (~65h)"]
    P2["Giai Đoạn 2: Render Đồ Họa & Âm Thanh<br/>(FEAT-06, FEAT-07, FEAT-08, FEAT-09)<br/>26 sessions (~130h)"]
    P3["Giai Đoạn 3: Thế Giới, Thực Thể & Di Chuyển<br/>(FEAT-11, FEAT-12)<br/>10 sessions (~50h)"]
    P4["Giai Đoạn 4: Khung UI & Trang Bị<br/>(FEAT-10, FEAT-14, FEAT-15)<br/>22 sessions (~110h)"]
    P5["Giai Đoạn 5: Chiến Đấu, Skill, NPC & Xã Hội<br/>(FEAT-13, FEAT-16, FEAT-17, FEAT-18)<br/>19 sessions (~95h)"]
    P6["Giai Đoạn 6: Đa Nền Tảng & Xuất Bản<br/>(FEAT-19)<br/>3 sessions (~15h)"]

    P0 --> P1
    P0 --> P2
    P1 --> P3
    P2 --> P3
    P3 --> P4
    P4 --> P5
    P5 --> P6
```

---

## 4. Quy Chuẩn Cho AI Agent Khi Đọc & Thực Thi Nhiệm Vụ (AI Agent Protocol)

> [!IMPORTANT]
> **QUY TRÌNH 5 BƯỚC BẮT BUỘC:** Xem chi tiết đầy đủ tại [`GEMINI.md`](file:///d:/Games/Volam/RustClient/GEMINI.md).

Mỗi AI Agent khi nhận một yêu cầu phát triển phải tuân thủ nghiêm ngặt 5 bước:
1. **Bước 1 — Đọc kiến trúc tổng quan:** Định vị phân hệ và quan hệ phụ thuộc trong tài liệu này.
2. **Bước 2 — Đọc tài liệu tính năng cấp cao:** [`docs/features/FEAT-XX-*.md`](file:///d:/Games/Volam/RustClient/docs/features/).
3. **Bước 3 — Nghiên cứu sâu & Lập danh sách task:** Dùng `/reverse-engineer-anything` soi chiếu trực tiếp binary/settings gốc, chia nhỏ thành các Phase và lập các file `docs/tasks/FEAT-XX/Task-XX-YY.md`.
4. **Bước 4 — ĐIỂM DỪNG BẮT BUỘC (MANDATORY REVIEW GATE):** Dừng lại hoàn toàn, trình bày danh sách task và giải pháp cho User xem xét. **TUYỆT ĐỐI KHÔNG TỰ Ý CODE KHI CHƯA ĐƯỢC USER PHÊ DUYỆT.**
5. **Bước 5 — Triển khai sau khi được duyệt:** Thực thi từng task theo triết lý "Think First - Code Later", hoàn thành nghiệm thu theo AC, chạy test tự động và cập nhật bug fix log vào file task.

