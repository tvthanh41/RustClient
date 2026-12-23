# CHỈ MỤC NHIỆM VỤ: FEAT-03 (BỘ PHÂN TÍCH CẤU HÌNH & BẢNG DỮ LIỆU TSV/INI)
## Thư Mục Quản Lý Chi Tiết Các Task Thuộc Feature 03

> **Metadata:**
> - **Mã Feature:** `FEAT-03`
> - **Tên Feature:** Bộ Phân Tích Cấu Hình (KIniFile), Bảng Phân Cách Tab (KTabFile) & Bảng Dữ Liệu Game
> - **Tài liệu tham chiếu cấp cao:** [`docs/features/FEAT-03-CONFIG-AND-DATA.md`](../../features/FEAT-03-CONFIG-AND-DATA.md)
> - **Module gốc Kingsoft:** `engine.dll` / `Shiina.dll` (`KIniFile`, `KTabFile`, `ITabFile`)
> - **Crate đích:** `crates/jx2-data`
> - **Tổng thời lượng ước tính:** `18.0 giờ (8 tasks)`

---

## 📋 Danh Sách Các Task Chi Tiết

| Mã Task | Giai Đoạn (Phase) | Tên Nhiệm Vụ | Thời Lượng | Ưu Tiên | Trạng Thái | File Đặc Tả & Living Log |
| :---: | :--- | :--- | :---: | :---: | :---: | :--- |
| **TASK-03-01** | Phase 1 | Cài đặt bộ phân tích `IniDocument` hoàn chỉnh theo chuẩn Kingsoft (`KIniFile`) | 3.5h | P0 | `[x] Completed` | [Task-03-01.md](Task-03-01.md) |
| **TASK-03-02** | Phase 2 | Xây dựng bộ phân tích `TabDocument` hiệu năng cao (`KTabFile` - Flat Zero-Copy) | 4.0h | P0 | `[x] Completed` | [Task-03-02.md](Task-03-02.md) |
| **TASK-03-03** | Phase 3 | Tích hợp Pipeline nạp VFS, tự động chuyển đổi Encoding & Bộ đệm Table Cache | 4.5h | P0 | `[x] Completed` | [Task-03-03.md](Task-03-03.md) |
| **TASK-03-04-01** | Phase 4 | Make `AppConfig` INI Parsing & Serialization Lossless (Case/Order-Preserving + Unknown `[Client]` Keys) | 1.0h | P2 | `[x] Completed` | [Task-03-04-01.md](Task-03-04-01.md) |
| **TASK-03-04-02** | Phase 4 | Implement `UiCommonConfig` (`uiCommon.ini`) & `RoleUiConfig` (`UiConfig.ini`) Atomic Persistence in `jx2-app` | 1.5h | P2 | `[x] Completed` | [Task-03-04-02.md](Task-03-04-02.md) |
| **TASK-03-04-02-01** | Phase 4 | Harden `UiCommonConfig::parse_str` malformed-line handling & extend `RoleUiConfig` round-trip coverage | 0.5h | P2 | `[x] Completed` | [Task-03-04-02-01.md](Task-03-04-02-01.md) |
| **TASK-03-04-03** | Phase 4 | Wire `UserData/uiCommon.ini` `[Options]` Persistence into `InstallRoot`, `OptionsScreen`, `ScreenHost` & `main.rs` | 1.0h | P2 | `[ ] Planned` | [Task-03-04-03.md](Task-03-04-03.md) |
| **TASK-03-04-04** | Phase 4 | Wire `UserData/uiCommon.ini` `[Login]` Recent-Server Persistence into `LoginScreen` & `ScreenHost` | 1.0h | P2 | `[ ] Planned` | [Task-03-04-04.md](Task-03-04-04.md) |
| **TASK-03-04-05** | Phase 4 | Wire Per-Role `UiConfig.ini` `[ScriptAuto]` Persistence in `ScreenHost` | 1.5h | P2 | `[ ] Planned` | [Task-03-04-05.md](Task-03-04-05.md) |

---

## 💡 Hướng Dẫn Cho AI Agent
- **Tiết kiệm token:** Khi thực thi nhiệm vụ nào, chỉ đọc duy nhất file `Task-XX-YY.md` tương ứng.
- **Tuân thủ quy trình 5 bước:** Hoàn thành nghiệm thu theo đầy đủ Acceptance Criteria (AC) trước khi đánh dấu hoàn thành.
- **Cập nhật tiến độ:** Khi hoàn thành, cập nhật trạng thái từ `[ ]` sang `[x]` trong file này và trong [`MASTER_TASK_INDEX.md`](../MASTER_TASK_INDEX.md).
- **Living Bug Fix Log:** Ghi chép mọi lỗi và cách xử lý vào mục 6 của từng file task để lưu vết tri thức lâu dài.

