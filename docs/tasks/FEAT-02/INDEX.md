# CHỈ MỤC NHIỆM VỤ: FEAT-02 (CỬA SỔ & GAME LOOP)
## Thư Mục Quản Lý Chi Tiết Các Task Thuộc Feature 02

> **Metadata:**
> - **Mã Feature:** `FEAT-02`
> - **Tên Feature:** Khởi Tạo Cửa Sổ Ứng Dụng & Vòng Lặp Game Loop Đa Nền Tảng
> - **Tài liệu tham chiếu cấp cao:** [`docs/features/FEAT-02-PLATFORM-AND-LOOP.md`](../../features/FEAT-02-PLATFORM-AND-LOOP.md)
> - **Crate đích:** `crates/jx2-app`
> - **Tổng thời lượng ước tính:** `16.0 giờ (6 tasks)`

---

## 📋 Danh Sách Các Task Chi Tiết

| Mã Task | Giai Đoạn (Phase) | Tên Nhiệm Vụ | Thời Lượng | Ưu Tiên | Trạng Thái | File Đặc Tả & Living Log |
| :---: | :--- | :--- | :---: | :---: | :---: | :--- |
| **TASK-02-01** | Phase 1 | Cấu hình khởi tạo cửa sổ & Phân tích `config.ini` | 3.5h | P0 | `[x] Completed` | [Task-02-01.md](Task-02-01.md) |
| **TASK-02-02** | Phase 2 | Cài đặt Dual-Rate Game Loop (18 TPS Fixed + Variable Render) | 4.5h | P0 | `[x] Completed` | [Task-02-02.md](Task-02-02.md) |
| **TASK-02-03** | Phase 3 | Bộ thu thập & chuẩn hóa sự kiện ngoại vi (Input Pipeline) | 4.0h | P0 | `[x] Completed` | [Task-02-03.md](Task-02-03.md) |
| **TASK-02-04-01** | Phase 4 | Wire winit Runtime IME Activation (`set_ime_allowed`, `set_ime_cursor_area`, `Ime::Disabled`) | 1.5h | P2 | `[x] Completed` | [Task-02-04-01.md](Task-02-04-01.md) |
| **TASK-02-04-02** | Phase 4 | Wire `config.ini` `VSync` Present-Mode Config (`AppConfig`, `RenderConfig`, `main.rs`) | 1.0h | P2 | `[x] Completed` | [Task-02-04-02.md](Task-02-04-02.md) |
| **TASK-02-04-03** | Phase 4 | Wire `PrintScreen` / `CapPath` Surface Readback & PNG Screenshot Capture | 1.5h | P2 | `[x] Completed` | [Task-02-04-03.md](Task-02-04-03.md) |

---

## 💡 Hướng Dẫn Cho AI Agent
- **Tiết kiệm token:** Khi thực thi nhiệm vụ nào, chỉ đọc duy nhất file `Task-XX-YY.md` tương ứng.
- **Tuân thủ quy trình bắt buộc:** Hoàn thành nghiệm thu theo đầy đủ Acceptance Criteria (AC) trước khi đánh dấu hoàn thành.
- **Cập nhật tiến độ:** Khi hoàn thành, cập nhật trạng thái từ `[ ]` sang `[x]` trong file này và trong [`MASTER_TASK_INDEX.md`](../MASTER_TASK_INDEX.md).
- **Living Bug Fix Log:** Ghi chép mọi lỗi và cách xử lý vào mục 6 của từng file task để lưu vết tri thức lâu dài.

