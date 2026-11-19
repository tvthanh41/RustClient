# FEAT-20: Fix Bug Tích Hợp & Sự Cố Hạ Tầng
## Integration Bug Registry — crash/flaky/edge-case phát hiện ngoài scope task hiện tại

Schedule FEAT-20 work after all other features are complete. A fix needed to meet another feature's acceptance criteria or complete one of its prerequisite tasks stays with that feature. Track an issue in FEAT-20 only if the owning feature can be completed before the fix is made.

> **Metadata:**
> - **Mã tính năng:** `FEAT-20`
> - **Mức độ ưu tiên:** `P1 (chặn CI & độ tin cậy)` — bug ở đây thường không chặn tính năng mới nhưng phá "test xanh"
> - **Độ phức tạp:** `3/10` (mỗi bug nhỏ, nhưng phân tán nhiều crate)
> - **Tổng số session ước tính:** `liên tục` (feature sống, mở rộng khi phát hiện bug mới)
> - **Module gốc Kingsoft:** `không áp dụng` (bug trong mã Rust của dự án)
> - **Crate đích trong Rust:** tuỳ bug — `jx2-render`, `jx2-ui`, `jx2-vfs`, … (không thêm crate mới)

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Đây là **feature tích hợp (integration / incident)**: nơi tập trung các bug được phát hiện **trong lúc làm task khác** nhưng **không thuộc scope** của task đó. Mục tiêu:

1. **Không bỏ sót bug** chỉ vì "không thuộc task đang làm" (bài học `Task-10-11`/`Task-10-12`: 15 lỗi thật vẫn lọt qua 315 test xanh).
2. **Không trộn scope**: task đang làm vẫn đóng đúng phạm vi; bug lạ được ghi thành task riêng ở đây.
3. **Có bằng chứng trước khi sửa**: mỗi bug phải có dữ kiện tái lập (lệnh, tần suất, log, dump, SHA-256) trước khi động vào mã.

---

## 2. Quy Ước & Quy Trình

### 2.1. Đặt mã
- Mỗi bug một mã `B-xx` ghi trong task tương ứng; task đặt tên `Task-20-YY`.
- Mã `B-xx` **không tái sử dụng**, kể cả khi bug được xác nhận "không phải bug" (ghi lý do vào task).

### 2.2. Vòng đời một bug
| Bước | Việc phải làm | Đầu ra |
| :--- | :--- | :--- |
| 1. Ghi nhận | Triệu chứng, lệnh tái lập, môi trường (OS, GPU/driver, phiên bản crate) | Mục trong task |
| 2. Điều tra | Thu bằng chứng: log, exit code, WER/minidump, tần suất chạy lặp, bisect | §Bằng chứng |
| 3. Kết luận | Phân loại: `lỗi code` / `lỗi môi trường-driver` / `test khoá bug` / `doc sai` | §Kết luận + mức tin cậy |
| 4. Quyết định | `fix` / `workaround` / `không fix (ghi lý do + cách theo dõi)` | §Phương án |
| 5. Đóng | Test chứng minh hết tái phát **ở đúng tầng** (assembly/integration), hoặc tài liệu workaround + điều kiện áp dụng | Commit + log |

### 2.3. Bắt buộc khi điều tra
- **Đo tần suất**, không suy đoán: chạy lặp `N ≥ 40` lần cho bug flaky và ghi `fail/N`.
- Với crash trên Windows: đọc **Windows Event Log (Application, ID 1000)** để lấy `Faulting module` + `Exception code` + `fault offset`; kiểm tra `%LOCALAPPDATA%\CrashDumps`.
- Không kết luận "không tái hiện được" khi mới chạy vài lần (bug ~1% cần ≥100 lượt mới đáng tin).
- Bằng chứng phải **tái lập được**: lệnh chạy, biến môi trường, số liệu.

---

## 3. Danh Sách Bug / Task

| Task | Mã | Triệu chứng | Loại | Trạng thái |
| :--- | :--- | :--- | :--- | :--- |
| [`Task-20-01.md`](Task-20-01.md) | `B-01` | `cargo test --workspace` thỉnh thoảng thoát `0xC0000409` ở `jx2-render --test terrain_tests`; test in `ok` rồi mới chết | `lỗi môi trường (driver AMD OpenGL, teardown wgpu)` | `[~] Nghiên cứu xong — chờ fix` |

---

## 4. Tiêu Chí Đóng Feature

1. Mọi bug đã ghi nhận đều có task + mã `B-xx`; không còn "known issue" không mã.
2. Bug flaky phải có **số liệu trước/sau** (ví dụ `1/146` → `0/300`) và workaround được ghi rõ điều kiện áp dụng nếu không fix được gốc.
3. Bug do driver/hệ điều hành: bắt buộc có **biện pháp giảm thiểu trong mã/CI** + liên kết báo cáo upstream.
4. `cargo test --workspace` chạy 3 lượt liên tiếp sạch, `clippy -D warnings` + `fmt --check` sạch.

---

## 5. Liên Kết

- Cổng chất lượng bắt buộc: [`docs/ENGINEERING_QUALITY_GATE.md`](../ENGINEERING_QUALITY_GATE.md) — 5 câu hỏi DoD + 3 quy tắc chống tái phát.
- Khi bug cần đối chứng hành vi client gốc: [`docs/REVERSE_ENGINEERING_WORKFLOW.md`](../REVERSE_ENGINEERING_WORKFLOW.md) (REA/Ghidra; mục §2.1 về timeout MCP).
- Bảng tiến độ tổng: [`docs/tasks/MASTER_TASK_INDEX.md`](../tasks/MASTER_TASK_INDEX.md).
