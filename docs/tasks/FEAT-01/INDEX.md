# CHỈ MỤC NHIỆM VỤ: FEAT-01 (VFS & GÓI PAK)
## Thư Mục Quản Lý Chi Tiết Các Task Thuộc Feature 01

> **Metadata:**
> - **Mã Feature:** `FEAT-01`
> - **Tên Feature:** Hệ Thống Tệp Ảo (VFS) & Quản Lý Gói Dữ Liệu PAK
> - **Tài liệu tham chiếu cấp cao:** [`docs/features/FEAT-01-VFS-AND-PAK.md`](../../features/FEAT-01-VFS-AND-PAK.md)
> - **Crate đích:** `crates/jx2-vfs`
> - **Tổng thời lượng ước tính:** `20.0 giờ (7 tasks)`

---

## 📋 Danh Sách Các Task Chi Tiết

| Mã Task | Giai Đoạn (Phase) | Tên Nhiệm Vụ | Thời Lượng | Ưu Tiên | Trạng Thái | File Đặc Tả & Living Log |
| :---: | :--- | :--- | :---: | :---: | :---: | :--- |
| **TASK-01-01** | Phase 1 | Cài đặt thuật toán `g_FileNameHash` & Chuẩn hóa đường dẫn | 2.5h | P0 | `[x] Completed` | [Task-01-01.md](Task-01-01.md) |
| **TASK-01-02** | Phase 1 | Cài đặt bộ giải nén Bitstream Decompressor (UCL NRV2B / aPLib) | 4.5h | P0 | `[x] Completed` | [Task-01-02.md](Task-01-02.md) |
| **TASK-01-03** | Phase 2 | Xây dựng Parser đọc Header & Index Table của file .PAK | 4.0h | P0 | `[x] Completed` | [Task-01-03.md](Task-01-03.md) |
| **TASK-01-04** | Phase 3 | Tích hợp VFS hoàn chỉnh, đọc `package.ini` & cơ chế ghi đè | 4.5h | P0 | `[x] Completed` | [Task-01-04.md](Task-01-04.md) |
| **TASK-01-05-01** | Phase 4 | Expose package-INI PAK path resolution and Unix GBK filename decoding in jx2-vfs | 1.5h | P2 | `[x] Completed` | [Task-01-05-01.md](Task-01-05-01.md) |
| **TASK-01-05-02** | Phase 4 | Add lazy loose-disk hash index for read_file_by_hash and contains_hash in jx2-vfs | 1.5h | P2 | `[x] Completed` | [Task-01-05-02.md](Task-01-05-02.md) |
| **TASK-01-05-03** | Phase 4 | Wire DiskFirst VFS mount in main.rs and package-INI PAK resolution into sprite sources | 1.5h | P2 | `[x] Completed` | [Task-01-05-03.md](Task-01-05-03.md) |

---

## 💡 Hướng Dẫn Cho AI Agent
- **Tiết kiệm token:** Khi thực thi nhiệm vụ nào, chỉ đọc duy nhất file `Task-XX-YY.md` tương ứng.
- **Tuân thủ quy trình 5 bước:** Hoàn thành nghiệm thu theo đầy đủ Acceptance Criteria (AC) trước khi đánh dấu hoàn thành.
- **Cập nhật tiến độ:** Khi hoàn thành, cập nhật trạng thái từ `[ ]` sang `[x]` trong file này và trong [`MASTER_TASK_INDEX.md`](../MASTER_TASK_INDEX.md).
- **Living Bug Fix Log:** Ghi chép mọi lỗi và cách xử lý vào mục 6 của từng file task để lưu vết tri thức lâu dài.
