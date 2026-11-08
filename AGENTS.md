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
---

## Cổng Chất Lượng Bắt Buộc — "Test Xanh ≠ Xong"

> **Bài học thật (2026-11-08):** `FEAT-10` merge với tuyên bố *"10/10 task ✅"*, **315 test xanh / 0 failed**, `clippy -D warnings` sạch — nhưng `Task-10-11` phát hiện **8 lỗi thật** (4 lỗi Critical/High), rồi `Task-10-12` phát hiện tiếp **7 lỗi** (2 HIGH) dù Task-10-11 cũng đã tick đủ AC.
> Nguyên nhân không phải "code ẩu từng dòng" mà là 5 cơ chế lặp lại: **capability mồ côi** (tính năng có test nhưng không ai gọi), **hai nguồn sự thật**, **vá tại điểm phát hiện không quét bất biến**, **test tự chứng minh / test khoá bug**, và **vá đúng nhưng sai đường nối ("seam")** — mọi test đều nằm trong cùng một lớp, không có test bắc qua chỗ nối (CPU↔GPU, hit-test thường↔tương tác, comment↔code, widget↔anh em).
>
> **BẮT BUỘC ĐỌC:** [`docs/ENGINEERING_QUALITY_GATE.md`](file:///d:/Games/Volam/RustClient/docs/ENGINEERING_QUALITY_GATE.md).

**5 câu hỏi DoD — phải trả lời kèm bằng chứng trước khi tick AC `[x]`:**

1. **Ai gọi API này trong production?** (kể được đường đi thật; chỉ test/example gọi ⇒ **chưa xong**)
2. **Có test ở đúng tầng lắp ráp chưa?** (bug ở đường nối ⇒ test phải ở đường nối)
3. **Test assert giá trị quan sát được hay assert lại code?** (không assert `len()`/giá trị vừa tạo)
4. **Có field/state nào được set mà không được đọc?** (Rust **không** cảnh báo field `pub` bị bỏ quên)
5. **Doc comment và thân hàm có khớp?**

**3 quy tắc chống tái phát:** (a) fix một lỗi sai khoá/định danh ⇒ phát biểu bất biến + `rg` toàn repo + sửa hết; (b) một nguồn sự thật, không lưu 2 nơi rồi đồng bộ tay; (c) nợ kỹ thuật phải có mã (`// TODO(FEAT-XX-YY)` + task con), không chỉ ghi trong báo cáo.

---

## Quy Tắc Bắt Buộc Khi Nghiên Cứu Binary (RE) — Chống Kết Luận Sai

> **Bài học thực tế (2026-11):** agent từng kết luận *"không tìm được bảng màu, phải suy luận"* (thực tế bảng 44 màu nằm trong Shiina.dll), và *"z.exe bị pack nên không thể trích xuất"* (thực tế chỉ 3/28 binary bị pack; Shiina.dll, represent3.dll, Engine.dll đọc được; z.exe vẫn đọc được imports/resources/version info).
> Quy trình đầy đủ + inventory 28 binary: [docs/REVERSE_ENGINEERING_WORKFLOW.md](file:///d:/Games/Volam/RustClient/docs/REVERSE_ENGINEERING_WORKFLOW.md).

1. **Không kết luận "không có / không thể"** khi chưa kiểm kê **tất cả** .exe/.dll trong thư mục client và chưa thử **ASCII + UTF-16LE + GBK** trên toàn bộ file (kể cả .rsrc, .data, overlay).
2. **Luôn kiểm tra binary KHÔNG pack trước:** Shiina.dll (TCVN3, GBK, 44 màu, rich-text, encoded text), represent3.dll (cấu hình font/text, loader ASF, GDI), Engine.dll (mạng/Lua). Đây là nơi chứa gần như toàn bộ logic engine.
3. **Muốn nói "bị pack" phải có bằng chứng PE** (≥3 dấu hiệu): section không tên/RWX, entropy ≥ 7.9, raw_size ≪ virtual_size, entry trong section dữ liệu, chuỗi nhận diện packer (Enigma/Themida/VMProtect…). Ghi bằng chứng vào task doc.
4. **Binary packed vẫn trích được một phần:** import table, export, resource/version info, overlay, chuỗi UTF-16 trong .rsrc. Không được bỏ qua.
5. **Không có decompiler không phải lý do dừng:** dùng objdump -d/-p (có sẵn), quét E8 rel32/FF 15 để tìm xref; hoặc bật Ghidra bằng GHIDRA_INSTALL_DIR (Ghidra 12.1.x) / rizin bằng REA_RIZIN_COMMAND.
6. **Khi static bí, dùng dynamic:** Frida local đã khả dụng (start_frida_session/instrument_with_frida) — spawn/attach, hook export (ví dụ TEncodeText), dump module sau khi unpack; ghi rõ giới hạn anti-dump.
7. **Mọi kết luận phải kèm bằng chứng tái lập:** SHA-256, file offset/VA, lệnh/script đã chạy, mức tin cậy (observed/derived/inferred).
8. **Quy tắc phủ định kép:** một kết quả "0 hit" phải được xác nhận bằng **≥2 phương pháp độc lập** (byte scan + disassembly, hoặc 2 định dạng mã hoá) trước khi ghi "không tồn tại"; nếu vẫn không thấy, ghi **"chưa thấy + giả thuyết + kế hoạch kiểm chứng"**, tuyệt đối không ghi "không thể".
9. **Ghi đính chính** vào task doc khi phát hiện kết luận cũ sai — không sửa lặng lẽ.
10. **Lưu ý nguồn gốc binary:** z.exe trong client hiện tại là bản repack **"JX2-VIP-2022" (TuyetPhanIT)** bảo vệ bằng Enigma, không phải client VNG chính thức; không đồng nhất hành vi của nó với bản chính thức khi kết luận gameplay.
