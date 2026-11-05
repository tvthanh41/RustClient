# QUY TẮC PHÁT TRIỂN & CHỈ THỊ BẮT BUỘC CHO AGENTS (ANTIGRAVITY)
## Xem chi tiết đầy đủ tại file GEMINI.md

> [!IMPORTANT]
> Toàn bộ hướng dẫn, quy tắc bắt buộc và quy trình **"Think First - Code Later"** được quy định chi tiết tại [`GEMINI.md`](file:///d:/Games/Volam/RustClient/GEMINI.md).
> Mọi AI Agent tham gia dự án bắt buộc phải tuân thủ 100% các điều khoản trong tài liệu này trước khi thực hiện bất kỳ task nào.

---

### Tóm Tắt Quy Trình Bắt Buộc & Quản Lý Nhánh Git:
1. **Bước 1:** Đọc kiến trúc tổng quan tại [`docs/00_INDEX_AND_ARCHITECTURE.md`](file:///d:/Games/Volam/RustClient/docs/00_INDEX_AND_ARCHITECTURE.md).
2. **Bước 2:** Đọc tài liệu tính năng tương ứng tại [`docs/features/FEAT-XX-*.md`](file:///d:/Games/Volam/RustClient/docs/features/).
3. **Bước 3:** Nghiên cứu sâu binary/packet/settings gốc với skill `/reverse-engineer-anything`. Lập danh sách task chi tiết dạng `docs/tasks/FEAT-XX/Task-XX-YY.md` với đầy đủ yêu cầu, Acceptance Criteria (AC).
4. **Bước 4 (ĐIỂM DỪNG 1 - DUYỆT KẾ HOẠCH):** Dừng lại hoàn toàn, trình bày toàn bộ kế hoạch và danh sách task cho người dùng review. **Tuyệt đối không được tự ý viết code khi chưa có phê duyệt.**
5. **Bước 5 (TẠO BRANCH & TRIỂN KHAI TỪNG TASK):** Sau khi được duyệt, **bắt buộc tạo branch mới** tách từ `main` cho tính năng đó (ví dụ: `git checkout -b feat/FEAT-XX-<ten-tinh-nang>`). Tuyệt đối không code trực tiếp trên `main`. Áp dụng triết lý **"Think First - Code Later"**, triển khai từng task, pass test, commit và cập nhật task log. **ĐẶC BIỆT: Sau mỗi task hoàn thành, BẮT BUỘC DỪNG LẠI HỎI Ý KIẾN NGƯỜI DÙNG, tuyệt đối không được tự tiện bắt đầu task kế tiếp khi chưa có sự đồng ý.**
6. **Bước 6 (ĐIỂM DỪNG 2 - DUYỆT HOÀN THÀNH TÍNH NĂNG):** Sau khi hoàn thành toàn bộ task của tính năng, **dừng lại hoàn toàn**, trình bày báo cáo nghiệm thu và yêu cầu người dùng review lại toàn bộ thay đổi. **Tuyệt đối không tự ý merge khi chưa có sự đồng ý của người dùng.**
7. **Bước 7 (MERGE VỀ MAIN):** Chỉ khi người dùng xác nhận "OK"/đồng ý, Agent mới tiến hành merge branch tính năng về branch `main`.
