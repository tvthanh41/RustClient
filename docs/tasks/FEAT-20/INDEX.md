# Chỉ Mục Nhiệm Vụ: FEAT-20 — Fix Bug Tích Hợp & Sự Cố Hạ Tầng
> **Crate đích:** tuỳ bug (`jx2-render`, `jx2-ui`, `jx2-vfs`, …) | **Tài liệu gốc:** [`docs/features/FEAT-20-INTEGRATION-BUG-FIXES.md`](../../features/FEAT-20-INTEGRATION-BUG-FIXES.md)
> **Mục đích:** nơi nhận các bug phát hiện ngoài scope task hiện tại (crash/flaky/edge-case) — mỗi bug một task, có bằng chứng tái lập trước khi sửa.

## Danh Sách Task

### Phase 1: Sự Cố Hạ Tầng & Flaky Test
- [~] [`Task-20-01.md`](./Task-20-01.md) — `B-01`: `jx2-render --test terrain_tests` thỉnh thoảng thoát `0xC0000409` sau khi test đã `ok`. **Điều tra xong**: crash trong `atio6axx.dll` (AMD OpenGL ICD) lúc teardown wgpu vì `Instance::default()` nạp cả backend GL; tần suất `1/146` (default) vs `0/60` (single-backend). **Chưa fix** — có 4 phương án trong tài liệu.

### Phase 2: (chưa có — mở rộng khi phát hiện bug mới)
