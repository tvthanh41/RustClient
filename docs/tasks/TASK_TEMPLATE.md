# MẪU TÀI LIỆU TASK CHUẨN: Task-XX-YY.md
## [TASK-XX-YY]: [Tên Nhiệm Vụ Cụ Thể Rõ Ràng]

> **Thông tin nhiệm vụ:**
> - **Mã Task:** `TASK-XX-YY` (Ví dụ: `TASK-01-01`)
> - **Thuộc Feature:** `FEAT-XX: [Tên Feature]` (Tham chiếu: [`docs/features/FEAT-XX-*.md`](../features/))
> - **Giai đoạn (Phase):** `Phase 1 / Phase 2 ...`
> - **Mức độ ưu tiên:** `P0 / P1 / P2 / P3`
> - **Thời lượng ước tính:** `[X.X] giờ` (Tối đa 5.0 giờ cho 1 session)
> - **Trạng thái:** `[ ] Planned` / `[/] In Progress` / `[x] Completed` / `[!] Blocked`
> - **Người thực hiện:** `[Tên Agent / Model]`
> - **Ngày cập nhật:** `YYYY-MM-DD`

---

## 1. Bối Cảnh & Kết Quả Nghiên Cứu Reverse Engineering (/reverse-engineer-anything)

- **Dấu vết kỹ thuật Kingsoft:**
  - File nhị phân liên quan: `z.exe`, `engine.dll`, `represent3.dll`...
  - Offset / Địa chỉ hàm / Struct: (Ví dụ: `VA 0x00401000`, `g_FileNameHash`)
  - File dữ liệu mẫu: Đường dẫn tệp trong `D:\Games\Volam\Client-2021-Offline-Original`
- **Đặc tả logic cần tái tạo:**
  - Mô tả rõ ràng cơ chế hoạt động thực tế của Kingsoft sau khi phân tích mã máy/dữ liệu.
  - Những điểm yếu/nút thắt cổ chai của phiên bản cũ cần tránh.

---

## 2. Phương Án Thiết Kế & Giải Pháp Tối Ưu Hiện Đại (Think First - Code Later)

- **Lựa chọn kiến trúc:**
  - Lý do chọn phương án này so với các phương án khác (Đánh giá theo 5 tiêu chí: Thời gian, Bảo trì, Mở rộng, Hiệu năng, Ít bug).
- **Tiến bộ công nghệ áp dụng:**
  - (Ví dụ: Thay vì cấp phát heap liên tục $\rightarrow$ Dùng zero-copy slice; Thay vì vòng lặp đơn luồng $\rightarrow$ Dùng Rayon/Tokio).
- **Cấu trúc dữ liệu dự kiến:**
  ```rust
  // Phác thảo struct hoặc enum chính
  pub struct ExampleStruct {
      // ...
  }
  ```

---

## 3. Đầu Vào & Đầu Ra (Inputs & Outputs)

- **Đầu vào (Inputs):**
  - Danh sách các file cấu hình, tài nguyên mẫu hoặc API phụ thuộc.
- **Đầu ra (Outputs):**
  - Danh sách các file mã nguồn Rust được tạo mới hoặc chỉnh sửa trong `crates/`.
  - Các file bài test tương ứng trong thư mục `tests/`.

---

## 4. Yêu Cầu Chi Tiết & Các Trường Hợp Góc (Edge Cases)

1. **Yêu cầu chức năng chính:**
   - Chi tiết từng bước hàm cần xử lý.
2. **Các trường hợp ngoại lệ & biên (Edge Cases):**
   - Trường hợp file bị rỗng (0 bytes).
   - Trường hợp chuỗi ký tự chứa ký tự lạ ngoài bảng mã.
   - Trường hợp đứt kết nối mạng giữa chừng.
   - Trường hợp dữ liệu bị thiếu trường hoặc sai định dạng.

---

## 5. Tiêu Chuẩn Nghiệm Thu (Acceptance Criteria - AC / DoD)

- [ ] **AC-1:** Mã nguồn biên dịch thành công 100% bằng `cargo check` và `cargo clippy` không còn cảnh báo lỗi.
- [ ] **AC-2:** Kết quả xử lý đạt độ chính xác tương đương 100% so với binary gốc của Kingsoft khi kiểm thử với mẫu thực tế.
- [ ] **AC-3:** Không xảy ra hiện tượng panic hoặc crash khi gặp dữ liệu biên / dữ liệu lỗi.
- [ ] **AC-4:** Viết đầy đủ Unit Test tự động, tỷ lệ bao phủ các nhánh chính đạt > 90%.
- [ ] **AC-5:** Lệnh kiểm thử tự động chạy vượt qua thành công:
  ```powershell
  cargo test -p <tên_crate> --test <tên_test>
  ```

---

## 6. Nhật Ký Thực Hiện & Hồ Sơ Lỗi (Living Bug Fix Log)

> [!NOTE]
> Mục này là tài liệu sống (Living Document). Bất kỳ khi nào phát sinh bug, lỗi biên dịch, sai lệch kết quả hoặc cần tối ưu lại mã nguồn, lập trình viên/Agent **bắt buộc phải ghi chép lại nguyên nhân và giải pháp khắc phục** tại đây.

| Thời Gian | Người Sửa | Mô Tả Lỗi / Vấn Đề Gặp Phải | Nguyên Nhân Gốc | Giải Pháp Khắc Phục | Commit / File Đã Sửa |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `YYYY-MM-DD` | Agent | Lỗi X xảy ra khi parse file Y | Do thiếu byte đệm ở cuối | Thêm kiểm tra độ dài trước khi đọc | `crates/...` |

