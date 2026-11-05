# Dự Án Tái Thiết Lập Game Client Võ Lâm Truyền Kỳ 2 Bằng Rust (RustClient)

> **Mục tiêu:** Xây dựng lại hoàn chỉnh file thực thi `z.exe` trong `D:\Games\Volam\Client-2021-Offline-Original` bằng ngôn ngữ **Rust**, giải phóng dự án khỏi sự phụ thuộc vào tệp nhị phân đóng và mã máy x86, cho phép chỉnh sửa mọi tính năng bằng ngôn ngữ bậc cao và sẵn sàng mở rộng hỗ trợ đa nền tảng (Windows, Linux, macOS).

---

## ⚡ Chỉ Thị Bắt Buộc Dành Cho AI Agent (ANTIGRAVITY)
Trước khi thực hiện bất kỳ công việc nào, AI Agent **bắt buộc phải đọc và tuân thủ các quy tắc** tại:
- 📜 **[`GEMINI.md`](./GEMINI.md)**: Chỉ thị bắt buộc, triết lý "Think First - Code Later", quy trình dùng `/reverse-engineer-anything` và quy chuẩn Task 5 tiếng.
- 📌 **[`docs/tasks/MASTER_TASK_INDEX.md`](./docs/tasks/MASTER_TASK_INDEX.md)**: Bảng mục lục nhiệm vụ tổng thể (tiết kiệm token).

---

## 📚 Trung Tâm Tài Liệu Kiến Trúc & Nhiệm Vụ

Toàn bộ kế hoạch triển khai chi tiết được tổ chức thông minh trong thư mục [`docs/`](./docs/):

1. 🧭 **[`docs/00_INDEX_AND_ARCHITECTURE.md`](./docs/00_INDEX_AND_ARCHITECTURE.md)**: Sơ đồ kiến trúc 7 tầng, bảng danh mục 19 tính năng lớn và lộ trình triển khai 6 giai đoạn.
2. 📋 **[`docs/01_FEATURE_CATALOG_HIGH_LEVEL.md`](./docs/01_FEATURE_CATALOG_HIGH_LEVEL.md)**: Danh mục toàn diện 19 tính năng lớn, đánh giá mức độ quan trọng (P0 - P3), đối chiếu với binary gốc của Kingsoft và chiến lược chuyển đổi sang Rust.
3. ⏱️ **[`docs/02_TASK_EXECUTION_FRAMEWORK.md`](./docs/02_TASK_EXECUTION_FRAMEWORK.md)**: Quy chuẩn phân rã nhiệm vụ thành các phiên làm việc (Session) **tối đa 5 tiếng**, tiêu chuẩn Definition of Done (DoD) và lệnh kiểm thử tự động.
4. 📂 **Thư mục tài liệu chi tiết 19 tính năng:** [`docs/features/`](./docs/features/)
   - [FEAT-01: Hệ Thống Tệp Ảo (VFS) & Quản Lý Gói PAK](./docs/features/FEAT-01-VFS-AND-PAK.md) `[P0]`
   - [FEAT-02: Khởi Tạo Cửa Sổ & Vòng Lặp Game Loop](./docs/features/FEAT-02-PLATFORM-AND-LOOP.md) `[P0]`
   - [FEAT-03: Bộ Phân Tích Cấu Hình & Bảng Dữ Liệu TSV/INI](./docs/features/FEAT-03-CONFIG-AND-DATA.md) `[P0]`
   - [FEAT-04: Tầng Mạng TCP, Mã Hóa & Quản Lý Session](./docs/features/FEAT-04-NETWORK-TRANSPORT.md) `[P0]`
   - [FEAT-05: Bộ Đóng/Gói Giao Thức & Điều Phối Tin Nhắn](./docs/features/FEAT-05-PROTOCOL-DISPATCHER.md) `[P1]`
   - [FEAT-06: Bản Đồ, Tọa Độ Đẳng Cự 2.5D & Render Địa Hình](./docs/features/FEAT-06-MAP-AND-ISOMETRIC-RENDER.md) `[P1]`
   - [FEAT-07: Render Sprite 2D & Model Nhân Vật 3D/Animation](./docs/features/FEAT-07-SPRITE-AND-ANIMATION.md) `[P1]`
   - [FEAT-08: Bộ Xử Lý Font Chữ, TCVN3/GBK & Định Dạng Text](./docs/features/FEAT-08-FONT-AND-TYPOGRAPHY.md) `[P1]`
   - [FEAT-09: Hệ Thống Âm Thanh SFX & Nhạc Nền BGM](./docs/features/FEAT-09-AUDIO-ENGINE.md) `[P2]`
   - [FEAT-10: Hệ Thống Khung Giao Diện Cơ Sở KWnd (DawnUI)](./docs/features/FEAT-10-WIDGET-FRAMEWORK.md) `[P1]`
   - [FEAT-11: Quản Lý Thực Thể Thế Giới & Máy Trạng Thái](./docs/features/FEAT-11-ENTITY-AND-WORLD-SIM.md) `[P1]`
   - [FEAT-12: Di Chuyển, Tìm Đường A* & Đồng Bộ Vị Trí](./docs/features/FEAT-12-MOVEMENT-AND-PATHFINDING.md) `[P1]`
   - [FEAT-13: Hệ Thống Chiến Đấu, Kỹ Năng Võ Công & Đạn Đạo](./docs/features/FEAT-13-COMBAT-SKILL-MISSILE.md) `[P1]`
   - [FEAT-14: Hệ Thống Vật Phẩm, Hành Trang F4 & Trang Bị F3](./docs/features/FEAT-14-ITEM-AND-INVENTORY.md) `[P1]`
   - [FEAT-15: Bộ 249 Màn Hình Giao Diện Người Dùng KUi](./docs/features/FEAT-15-UI-SCREENS-COLLECTION.md) `[P2]`
   - [FEAT-16: Tương Tác NPC, Hội Thoại & Hệ Thống Nhiệm Vụ](./docs/features/FEAT-16-NPC-DIALOG-QUEST.md) `[P2]`
   - [FEAT-17: Kênh Chat, Bang Hội, Tổ Đội & Giao Dịch](./docs/features/FEAT-17-CHAT-AND-SOCIAL.md) `[P2]`
   - [FEAT-18: Máy Ảo Kịch Bản Lua & Điều Phối Phím Tắt](./docs/features/FEAT-18-LUA-AND-AUTOMATION.md) `[P2]`
   - [FEAT-19: Đa Nền Tảng (Windows, Linux, macOS) & Đóng Gói](./docs/features/FEAT-19-CROSS-PLATFORM-PACKAGING.md) `[P3]`
5. 📂 **Thư mục nhiệm vụ chi tiết:** [`docs/tasks/`](./docs/tasks/)
   - Mẫu task chuẩn: [`docs/tasks/TASK_TEMPLATE.md`](./docs/tasks/TASK_TEMPLATE.md)
   - Nhiệm vụ phân hệ FEAT-01: [`docs/tasks/FEAT-01/`](./docs/tasks/FEAT-01/)
