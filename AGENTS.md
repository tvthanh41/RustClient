# QUY TẮC PHÁT TRIỂN & CHỈ THỊ BẮT BUỘC CHO AGENTS (ANTIGRAVITY)
## Xem chi tiết đầy đủ tại file GEMINI.md

> [!IMPORTANT]
> Toàn bộ hướng dẫn, quy tắc bắt buộc và quy trình **"Think First - Code Later"** được quy định chi tiết tại [`GEMINI.md`](file:///d:/Games/Volam/RustClient/GEMINI.md).
> Mọi AI Agent tham gia dự án bắt buộc phải tuân thủ 100% các điều khoản trong tài liệu này trước khi thực hiện bất kỳ task nào.

---

### Tóm Tắt Quy Trình 5 Bước Bắt Buộc:
1. **Bước 1:** Đọc kiến trúc tổng quan tại [`docs/00_INDEX_AND_ARCHITECTURE.md`](file:///d:/Games/Volam/RustClient/docs/00_INDEX_AND_ARCHITECTURE.md).
2. **Bước 2:** Đọc tài liệu tính năng tương ứng tại [`docs/features/FEAT-XX-*.md`](file:///d:/Games/Volam/RustClient/docs/features/).
3. **Bước 3:** Sử dụng skill `/reverse-engineer-anything` để nghiên cứu sâu dữ liệu binary, packet và cấu hình từ `D:\Games\Volam\Client-2021-Offline-Original`. Chia nhỏ thành nhiều Phase nếu tính năng quá lớn. Lập danh sách task chi tiết dạng `docs/tasks/FEAT-XX/Task-XX-YY.md` với đầy đủ yêu cầu, Acceptance Criteria (AC), và Definition of Done (DoD).
4. **Bước 4 (ĐIỂM DỪNG BẮT BUỘC - MANDATORY REVIEW GATE):** Dừng lại hoàn toàn, trình bày toàn bộ kế hoạch và danh sách task cho người dùng xem xét (review). **Tuyệt đối không được tự ý viết code khi chưa có sự xác nhận/phê duyệt rõ ràng từ người dùng.**
5. **Bước 5:** Sau khi người dùng đồng ý, áp dụng triết lý **"Think First - Code Later"**, chọn giải pháp tối ưu nhất về hiệu năng, độ bền vững và ít lỗi nhất trước khi viết code. Cập nhật nhật ký công việc và bug fix log vào trực tiếp file `Task-XX-YY.md`.
