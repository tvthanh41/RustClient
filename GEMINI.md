# QUY TẮC PHÁT TRIỂN & CHỈ THỊ BẮT BUỘC DÀNH CHO AI AGENT (ANTIGRAVITY)
## Mandatory Project Guidelines, "Think First - Code Later" Protocol & Architecture Governance

> [!IMPORTANT]
> **CHỈ THỊ BẮT BUỘC:** Mọi AI Agent (bao gồm Antigravity, Subagents, Autonomous Workers) **BẮT BUỘC PHẢI ĐỌC VÀ TUÂN THỦ NGHIÊM NGẶT** quy chuẩn trong tài liệu này trước khi tiếp nhận, nghiên cứu hoặc thực thi bất kỳ yêu cầu code/triển khai tính năng nào trong dự án tái xây dựng Game Client Võ Lâm Truyền Kỳ 2 (`RustClient`).
> Tuyệt đối không được nhảy vào viết code ngay khi chưa hoàn thành giai đoạn nghiên cứu và lập tài liệu task chi tiết.

---

## 1. Quy Trình Tiếp Nhận & Triển Khai Tính Năng (Strict Execution Flow)

Mỗi khi người dùng đưa ra yêu cầu triển khai một tính năng hoặc một phần hệ thống, AI Agent phải tuần tự thực hiện đúng quy trình sau:

```mermaid
flowchart TD
    STEP1["BƯỚC 1: Đọc Kiến Trúc Tổng Thể<br/>docs/00_INDEX_AND_ARCHITECTURE.md<br/>Nắm vị trí tầng, quan hệ phụ thuộc & crate đích"]
    STEP2["BƯỚC 2: Đọc High-Level Feature Doc<br/>docs/features/FEAT-XX-*.md<br/>Hiểu phạm vi tính năng & các rủi ro ban đầu"]
    STEP3["BƯỚC 3: Dùng /reverse-engineer-anything Nghiên Cứu Sâu<br/>Dịch ngược binary gốc, phân tích gói tin, kiểm tra settings<br/>Phân chia Phase & Thiết lập docs/tasks/FEAT-XX/Task-XX-YY.md"]
    STEP4["BƯỚC 4: ĐIỂM DỪNG 1 - DUYỆT KẾ HOẠCH (PLAN REVIEW GATE)<br/>Dừng lại, báo cáo toàn bộ danh sách task, AC & giải pháp cho User<br/>TUYỆT ĐỐI KHÔNG TỰ Ý CODE KHI CHƯA ĐƯỢC PHÊ DUYỆT"]
    STEP5["BƯỚC 5: Tạo Branch Mới & Triển Khai Từng Task<br/>Tạo branch feat/FEAT-XX-* tách từ main<br/>Lập trình 'Think First - Code Later', hoàn thành task, pass test & commit"]
    GATE_TASK["ĐIỂM DỪNG SAU MỖI TASK (TASK REVIEW GATE)<br/>Báo cáo kết quả task. TUYỆT ĐỐI KHÔNG TỰ Ý BẮT ĐẦU TASK SAU<br/>Chỉ tiếp tục khi User đồng ý"]
    STEP6["BƯỚC 6: ĐIỂM DỪNG 2 - DUYỆT HOÀN THÀNH TÍNH NĂNG (FINAL REVIEW GATE)<br/>Hoàn thành toàn bộ task, kiểm thử toàn diện, báo cáo User review<br/>TUYỆT ĐỐI KHÔNG TỰ Ý MERGE KHI CHƯA CÓ SỰ ĐỒNG Ý CỦA USER"]
    STEP7["BƯỚC 7: Merge Về Branch main<br/>Chỉ khi User xác nhận OK, tiến hành merge branch tính năng về main"]

    STEP1 --> STEP2
    STEP2 --> STEP3
    STEP3 --> STEP4
    STEP4 -->|Chỉ khi User phê duyệt kế hoạch| STEP5
    STEP5 --> GATE_TASK
    GATE_TASK -->|Còn task & User đồng ý tiếp tục| STEP5
    GATE_TASK -->|Hoàn thành 100% tasks & pass tests| STEP6
    STEP6 -->|Chỉ khi User review & xác nhận OK| STEP7
```

---

## 2. Chi Tiết Các Bước Bắt Buộc

### Bước 1: Đọc tài liệu chỉ mục kiến trúc gốc
- **Tài liệu bắt buộc:** [`docs/00_INDEX_AND_ARCHITECTURE.md`](file:///d:/Games/Volam/RustClient/docs/00_INDEX_AND_ARCHITECTURE.md).
- **Mục tiêu:** Xác định tính năng thuộc tầng nào trong 7 tầng kiến trúc, nằm trong crate nào trong `crates/`, và các crate nào phụ thuộc vào nó.
- **Tiết kiệm token:** Chỉ đọc các phần liên quan đến phân hệ cần thực hiện, không nạp toàn bộ file nếu không cần thiết.

---

### Bước 2: Đọc tài liệu tính năng High-Level tương ứng
- **Tài liệu:** Đọc file tương ứng trong [`docs/features/FEAT-XX-*.md`](file:///d:/Games/Volam/RustClient/docs/features/).
- **Lưu ý tối quan trọng:** Các tài liệu `FEAT-XX` hiện tại chỉ ở mức định hướng sơ lược cấp cao (High-Level Framework), đặc biệt là phần task trong đó chỉ là khung tổng quát ban đầu.
- **Yêu cầu:** Không được coi các task trong `FEAT-XX` là bản đặc tả cuối cùng để code ngay. Agent bắt buộc phải tiến hành bước nghiên cứu sâu ở Bước 3.

---

### Bước 3: Nghiên cứu chuyên sâu với `/reverse-engineer-anything` & Phân rã Task
Trước khi viết bất kỳ dòng mã nào:
1. **Kích hoạt kỹ năng `/reverse-engineer-anything` & Tuân thủ phạm vi thư mục nghiêm ngặt:**
   - **Phiên bản mục tiêu duy nhất là bản 2021.**
   - **Thư mục Client gốc bắt buộc:** `D:\Games\Volam\Client-2021-Offline-Original` — Soi chiếu trực tiếp vào tệp nhị phân gốc (`z.exe`, `SO2Game.exe`, v.v.), các DLL nền tảng (`engine.dll`, `Shiina.dll`, `represent3.dll`, `rainbow.dll`, `sound.dll`, `lualibdll.dll`) và các mẫu dữ liệu thực tế (`.pak`, `.spr`, `.wor`/`.map`, `settings/*.txt`) tại đây.
   - **Thư mục GameServer đối chiếu (chỉ khi thực sự cần kiểm tra thông tin phía server):** `D:\Games\Volam\Dev2021\GameServer2021`.
   - > [!CAUTION]
     > **QUY TẮC BẮT BUỘC VỀ THƯ MỤC TRA CỨU:** Agent **CHỈ ĐƯỢC PHÉP** kiểm tra các thư mục mà người dùng đã yêu cầu (`D:\Games\Volam\Client-2021-Offline-Original` và `D:\Games\Volam\Dev2021\GameServer2021`). **Tuyệt đối KHÔNG cố gắng tự tìm kiếm ở những thư mục khác** (như các thư mục bản 2017, 2008 hay thư mục bên ngoài), vì thông tin ở các thư mục khác có thể lệch phiên bản và không đúng với bản 2021.
2. **Chia nhỏ thành nhiều Phase nếu tính năng lớn:**
   - Nếu một tính năng quá rộng (ví dụ: FEAT-06 Render Map, FEAT-07 Animation, FEAT-13 Kỹ năng), Agent **bắt buộc phải chia nhỏ thành các Phase tiến hóa** (Phase 1: Parse dữ liệu cơ bản; Phase 2: Dựng pipeline tối thiểu; Phase 3: Hoàn thiện tính năng mở rộng; Phase 4: Tối ưu hiệu năng).
3. **Thiết lập tài liệu Task chi tiết `Task-XX-YY.md`:**
   - Tạo thư mục: `docs/tasks/FEAT-XX/` (trong đó `XX` là mã 2 chữ số của feature, ví dụ `FEAT-01`).
   - Tạo các file task: `Task-XX-YY.md` (trong đó `YY` là thứ tự task, ví dụ `Task-01-01.md`).
   - Mỗi file task phải tuân thủ nghiêm ngặt mẫu chuẩn [`docs/tasks/TASK_TEMPLATE.md`](file:///d:/Games/Volam/RustClient/docs/tasks/TASK_TEMPLATE.md), bao gồm:
     - Mục tiêu cụ thể, bối cảnh kỹ thuật trích xuất từ binary/settings gốc.
     - Đầu vào chính xác (file mẫu, struct offset, opcode packet).
     - Đầu ra mã nguồn cụ thể (`crates/jx2-...`).
     - Yêu cầu chi tiết & các trường hợp góc (Edge Cases).
     - **Tiêu chuẩn nghiệm thu chi tiết (Acceptance Criteria - AC / DoD)** rõ ràng, có thể kiểm chứng.
     - Lệnh kiểm thử tự động (`cargo test`).
     - **Nhật ký chỉnh sửa & Bug Fix Log:** Nếu trong quá trình làm hoặc sau này phát sinh bug liên quan đến task này, **BẮT BUỘC PHẢI CẬP NHẬT TRỰC TIẾP LỖI VÀ CÁCH KHẮC PHỤC VÀO FILE NÀY** để lưu vết tri thức cho các session sau.
4. **Chiến lược tiết kiệm Token thông minh (Token-Efficient Indexing):**
   - Mỗi thư mục `docs/tasks/FEAT-XX/` phải có một file [`INDEX.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-01/INDEX.md) siêu ngắn gọn liệt kê danh sách các task, trạng thái (`[ ]`, `[/]`, `[x]`), và 1 câu tóm tắt.
   - Quản lý bảng tổng tại [`docs/tasks/MASTER_TASK_INDEX.md`](file:///d:/Games/Volam/RustClient/docs/tasks/MASTER_TASK_INDEX.md).
   - Khi AI Agent bắt đầu một phiên, nó **CHỈ ĐỌC file `INDEX.md`** để tìm đúng task cần làm, sau đó **CHỈ NẠP DUY NHẤT file `Task-XX-YY.md` tương ứng**, tiết kiệm 80-90% token so với việc đọc toàn bộ lịch sử!

---

### Bước 4: ĐIỂM DỪNG BẮT BUỘC 1 — Yêu Cầu User Review & Phê Duyệt Kế Hoạch (Plan Review Gate)
> [!CAUTION]
> **ĐIỀU KIỆN TIÊN QUYẾT BẮT BUỘC:** Sau khi hoàn thành Bước 3 (nghiên cứu sâu và lập xong toàn bộ danh sách `Task-XX-YY.md` cho một feature/phase), **AI AGENT PHẢI DỪNG LẠI NGAY LẬP TỨC**.
> 
> **Tuyệt đối không được tự ý viết bất kỳ dòng mã (implement) nào tại thời điểm này.**

Agent phải:
1. Trình bày ngắn gọn, rõ ràng cho người dùng:
   - Tóm tắt kết quả nghiên cứu nhị phân / dữ liệu gốc.
   - Bảng danh sách các task chi tiết đã lập trong `docs/tasks/FEAT-XX/INDEX.md` kèm thời lượng ước tính và Acceptance Criteria (AC).
   - Đề xuất task đầu tiên sẽ thực hiện.
2. Đặt câu hỏi hoặc chờ tín hiệu phê duyệt rõ ràng từ người dùng (ví dụ: *"Bạn có đồng ý với kế hoạch và danh sách task trên để bắt đầu triển khai Task-XX-01 không?"*).
3. **Chỉ khi người dùng xác nhận đồng ý/phê duyệt**, Agent mới được phép tiến sang Bước 5.

---

### Bước 5: Tạo Branch Tính Năng Mới & Triển Khai ("Think First - Code Later")
> [!IMPORTANT]
> **QUY TẮC NHÁNH GIT BẮT BUỘC:** Mỗi lần thực hiện bất kỳ tính năng nào, Agent **BẮT BUỘC PHẢI TẠO 1 BRANCH MỚI** tách từ `main` cho tính năng đó (ví dụ: `git checkout -b feat/FEAT-XX-<short-name>`).
> Tuyệt đối không được code trực tiếp trên branch `main`.

1. **Khởi tạo branch cho tính năng:**
   - Đảm bảo branch `main` đang ở trạng thái sạch: `git checkout main`.
   - Tạo và chuyển sang branch tính năng mới: `git checkout -b feat/FEAT-XX-<ten-tinh-nang>`.
2. **Triển khai từng task theo triết lý "Think First - Code Later":**
   - Dành tối đa thời gian suy nghĩ, phân tích và so sánh các phương án thiết kế trước khi gõ phím.
   - Tiêu chí lựa chọn giải pháp:
     1. **Hiệu năng cao nhất (High Performance):** Zero-copy, cache locality, SIMD, đa luồng an toàn.
     2. **Ít lỗi nhất (Fewest Bugs / Memory-Safe):** Tận dụng hệ thống kiểu của Rust (`enum`, `Option`, `Result`) để loại trừ lỗi tại thời điểm biên dịch (`Compile-time safety`).
     3. **Khả năng mở rộng (Extensibility):** Hỗ trợ thêm tính năng mới mà không phải sửa nát code cũ.
     4. **Khả năng bảo trì (Maintainability):** Code sạch, module hóa rõ ràng, tài liệu hóa từng hàm.
     5. **Tối ưu thời gian (Development Velocity):** Tránh viết những thứ phức tạp không cần thiết (KISS principle).
   - Viết test tự động (`cargo test`), chạy linter (`cargo clippy`), kiểm tra tài nguyên thật và ghi log đầy đủ vào file task.
   - Thực hiện commit rõ ràng cho từng task sau khi hoàn thành.
3. **ĐIỂM DỪNG BẮT BUỘC SAU MỖI TASK (TASK REVIEW GATE):**
   > [!CAUTION]
   > **QUY TẮC PHÊ DUYỆT TỪNG TASK:** Sau khi hoàn thành MỖI task (chạy pass 100% test, cập nhật living bug fix log, cập nhật trạng thái `[x]` vào `INDEX.md`, và commit git):
   > 
   > **AI AGENT BẮT BUỘC PHẢI DỪNG LẠI HOÀN TOÀN.**
   > 
   > Agent phải:
   > 1. Báo cáo ngắn gọn kết quả task vừa hoàn thành (kết quả test, file đã tạo/sửa).
   > 2. **HỎI Ý KIẾN NGƯỜI DÙNG** xem có đồng ý để bắt đầu task tiếp theo hay không.
   > 3. **TUYỆT ĐỐI KHÔNG ĐƯỢC TỰ TIỆN BẮT ĐẦU TASK KẾ TIẾP KHI CHƯA CÓ SỰ ĐỒNG Ý CỦA NGƯỜI DÙNG.**

#### Cải tiến hiệu năng so với Client Kingsoft 2005-2008:
Client gốc của Kingsoft chứa nhiều giới hạn kỹ thuật của kỷ nguyên 32-bit cũ. Khi xây dựng lại bằng Rust, chúng ta **bắt buộc phải áp dụng các tiến bộ công nghệ của những năm gần đây**:

| Phân Hệ | Điểm Hạn Chế Của Kingsoft (2005-2008) | Giải Pháp Tối Ưu Hiện Đại Trong Rust (2024+) |
| :--- | :--- | :--- |
| **Đọc Dữ Liệu VFS** | Đọc file từng block nhỏ bằng Win32 `ReadFile`, cấp phát heap liên tục | Ánh xạ bộ nhớ `memmap2`, zero-copy string slice (`&str`), nạp song song đa luồng bằng `rayon`. |
| **Hiển Thị Đồ Họa** | DirectX 9 fixed-function pipeline, vẽ từng quad riêng lẻ gây nghẽn draw call CPU | Chuẩn `wgpu` (DirectX 12 / Vulkan / Metal), Instanced Batch Rendering gom hàng ngàn quad trong 1 draw call. |
| **Mạng & Socket** | Winsock2 đồng bộ hoặc `WSAAsyncSelect` gắn chặt vào cửa sổ Win32, dễ khựng hình | Runtime bất đồng bộ `tokio`, luồng I/O ngầm độc lập với nhịp vẽ đồ họa, Ring Buffer an toàn. |
| **Quản Lý Bộ Nhớ** | Con trỏ C++ thô (`void*`, `reinterpret_cast`), mảng tĩnh cố định (`Npc[1024]`) dễ tràn bộ nhớ | Bộ quản lý thực thể `SlotMap` với Generational Indexing (an toàn tuyệt đối khỏi use-after-free), dynamic bounds. |
| **Bản Địa Hóa Text** | Render font GDI cũ của Windows, bảng mã TCVN3 1-byte chắp vá, lỗi font trên Linux/Mac | Engine font TrueType đa nền tảng (`ab_glyph`/`cosmic-text`), chuyển mã TCVN3 sang UTF-8 nội bộ 100%. |
| **Âm Thanh** | DirectSound 8 cũ kỹ, chặn luồng khi nạp file WAV | Engine âm thanh stream không khóa `kira`/`rodio`, chạy trên Audio Thread riêng biệt. |
| **Giao Diện UI** | Cây con trỏ C++ đa hình phức tạp, dễ xung đột modal window gây crash khi bấm Esc | Cây Widget hướng dữ liệu (Data-driven UI), kiểm tra trạng thái độc quyền an toàn (`SmartEsc`). |
| **Hệ Điều Hành** | Bị trói buộc 100% vào Windows PE x86 32-bit | Tầng trừu tượng HAL độc lập, sẵn sàng biên dịch native cho Windows x64, Linux (Steam Deck) và macOS. |

---

### Bước 6: ĐIỂM DỪNG BẮT BUỘC 2 — Yêu Cầu User Review Toàn Bộ Tính Năng (Final Review Gate)
> [!CAUTION]
> **ĐIỀU KIỆN TIÊN QUYẾT BẮT BUỘC:** Sau khi hoàn thành toàn bộ task của một tính năng (feature), **AI AGENT PHẢI DỪNG LẠI HOÀN TOÀN**.
> 
> **Tuyệt đối KHÔNG ĐƯỢC TỰ Ý MERGE branch tính năng về branch `main` khi chưa có sự xác nhận/phê duyệt rõ ràng từ người dùng.**

Agent phải:
1. Đảm bảo toàn bộ tiêu chí kỹ thuật đã đạt 100%:
   - Tất cả unit test & integration test của tính năng đều PASS (`cargo test`).
   - Kiểm tra linter sạch sẽ, không có warning rác (`cargo clippy`).
   - Toàn bộ task trong `docs/tasks/FEAT-XX/` đã được cập nhật nghiệm thu và đánh dấu `[x]`.
2. Trình bày báo cáo tổng kết toàn diện cho người dùng:
   - Tóm tắt các module và chức năng đã hoàn thành trên branch tính năng.
   - Kết quả kiểm thử tự động và đối soát dữ liệu gốc.
   - Thống kê các file thay đổi (`git diff --stat main`).
3. Đặt câu hỏi yêu cầu người dùng review:
   > *"Tính năng `FEAT-XX` đã hoàn thành toàn bộ task và vượt qua 100% bài kiểm tra trên branch `<tên-branch>`. Bạn vui lòng review lại toàn bộ thay đổi. Nếu bạn thấy OK và đồng ý, tôi sẽ tiến hành merge branch này về branch `main`."*
4. **Dừng lại và chờ đợi phản hồi từ người dùng.**

---

### Bước 7: Merge Về Branch `main` Sau Khi Được Phê Duyệt
Chỉ sau khi người dùng phản hồi rõ ràng là đồng ý / OK:
1. Chuyển về branch `main`: `git checkout main`.
2. Tiến hành merge branch tính năng vào `main`: `git merge feat/FEAT-XX-<ten-tinh-nang>`.
3. Chạy lại bài kiểm tra kiểm chứng trên branch `main` (`cargo test`) để đảm bảo không phát sinh xung đột hồi quy.
4. Báo cáo hoàn tất quá trình merge thành công cho người dùng.

---

## 3. Quy Chuẩn Quản Lý Git Branch & Quy Trình Merge Bắt Buộc

| Quy Trình | Thao Tác Git Chuẩn | Quy Tắc Bắt Buộc |
| :--- | :--- | :--- |
| **1. Bắt đầu tính năng** | `git checkout main`<br/>`git checkout -b feat/FEAT-XX-<ten-tinh-nang>` | Tách branch từ `main`. Tên branch theo chuẩn `feat/FEAT-XX-...`. **Tuyệt đối không code trên `main`.** |
| **2. Commit từng task** | `git add <files>`<br/>`git commit -m "feat(FEAT-XX): <mô tả task>"` | Commit sau khi task hoàn thành và pass test. Message chuẩn Convention Commits.<br/>**BẮT BUỘC DỪNG LẠI HỎI Ý KIẾN USER trước khi qua task mới.** |
| **3. Báo cáo hoàn thành** | `git status`<br/>`git diff --stat main` | **DỪNG LẠI HOÀN TOÀN.** Báo cáo User review. Không được tự ý merge! |
| **4. Merge sau khi User OK** | `git checkout main`<br/>`git merge feat/FEAT-XX-<ten-tinh-nang>` | Chỉ chạy lệnh này khi User phản hồi đồng ý/OK. |

---

## 4. Checklist Bắt Buộc Trước Khi Yêu Cầu Review & Merge Feature

### A. Checklist Từng Task (Nội bộ):
- [ ] Đã viết Unit Test hoặc Integration Test kiểm chứng tính năng **ở đúng tầng lắp ráp** (không chỉ test mảnh rời).
- [ ] Chạy `cargo clippy` và `cargo test` vượt qua 100%, không còn warning rác.
- [ ] Kiểm tra thực tế với tài nguyên thật từ thư mục `D:\Games\Volam\Client-2021-Offline-Original`.
- [ ] **Đã trả lời đủ 5 câu hỏi DoD** trong [`docs/ENGINEERING_QUALITY_GATE.md`](file:///d:/Games/Volam/RustClient/docs/ENGINEERING_QUALITY_GATE.md) §2 và ghi bằng chứng vào file task.
- [ ] **Bảng nối dây (§6)** của cổng chất lượng không còn ô "Ai gọi trong production" bị trống.
- [ ] Cập nhật kết quả nghiệm thu, ngày hoàn thành và log lỗi (nếu có) vào tệp `docs/tasks/FEAT-XX/Task-XX-YY.md`.
- [ ] Cập nhật trạng thái `[x]` vào `docs/tasks/FEAT-XX/INDEX.md` và `docs/tasks/MASTER_TASK_INDEX.md`.
- [ ] Đã thực hiện git commit cho task theo chuẩn Conventional Commits.
- [ ] **ĐÃ DỪNG LẠI BÁO CÁO VÀ ĐƯỢC NGƯỜI DÙNG PHÊ DUYỆT MỚI BẮT ĐẦU TASK KẾ TIẾP.**

### B. Checklist Toàn Bộ Tính Năng (Trước Khi Merge về `main`):
- [ ] Toàn bộ task trong `docs/tasks/FEAT-XX/` đã hoàn thành 100% (`[x]`).
- [ ] Chạy `cargo test --all` vượt qua 100% trên toàn workspace.
- [ ] **Đã chạy audit theo §9 của cổng chất lượng** (từng `pub fn` mới có caller thật, không còn test giả, không còn field "để sau").
- [ ] Đang đứng đúng trên branch của tính năng (`feat/FEAT-XX-...`).
- [ ] **Đã trình bày báo cáo tổng thể và được Người Dùng xác nhận OK/phê duyệt merge về `main`.**
---

## 5. Cổng Chất Lượng Bắt Buộc — "Test Xanh ≠ Xong" (Ban hành sau sự cố FEAT-10)

> [!CAUTION]
> **BÀI HỌC THẬT (2026-11-08):** `FEAT-10` được merge với tuyên bố *"10/10 task ✅"*, `cargo test`
> **315 test xanh / 0 failed**, `clippy -D warnings` sạch — nhưng ngay sau đó `Task-10-11` phát hiện
> **8 lỗi thật** (4 lỗi Critical/High). Test xanh **không** chứng minh tính năng chạy.

Tài liệu đầy đủ + case study + checklist review: [`docs/ENGINEERING_QUALITY_GATE.md`](file:///d:/Games/Volam/RustClient/docs/ENGINEERING_QUALITY_GATE.md). Tóm tắt **bắt buộc ghi nhớ**:

### 5.1. 5 câu hỏi DoD (phải trả lời kèm bằng chứng trước khi tick `[x]`)

1. **Ai gọi API này trong production?** Kể được đường đi thật (`main → A::f → B::g`). Chỉ test/example gọi ⇒ **capability mồ côi**, chưa xong.
2. **Có test ở đúng tầng lắp ráp chưa?** Bug ở đường nối ⇒ test phải ở đường nối.
3. **Test assert giá trị quan sát được hay assert lại code?** ("màn hình còn lại `[A,B]`", "cửa sổ dời `(30,15)`", "draw list có chữ X") — không assert `len()`/giá trị vừa tạo.
4. **Có field/state nào được set mà không được đọc?** Rust **không** cảnh báo field `pub` bị bỏ quên. Chưa có consumer ⇒ không thêm, hoặc `todo!()` + task con.
5. **Doc comment và thân hàm có khớp?** Comment hứa gì code phải làm nấy.

### 5.2. Ba quy tắc chống tái phát

- **Quét bất biến:** fix một lỗi sai khoá/định danh/nguồn sự thật ⇒ phát biểu bất biến bằng 1 câu, `rg` toàn repo, sửa **hết**, thêm comment `// BẤT BIẾN:` + test bảo vệ.
- **Một nguồn sự thật:** cùng một dữ kiện không lưu 2 nơi rồi đồng bộ tay. Trạng thái gắn `WidgetId` phải sống cùng cây widget của nó.
- **Nợ kỹ thuật phải có mã:** cấm ghi "đủ cho demo" trong báo cáo rồi vẫn tick AC `[x]`; phải có `// TODO(FEAT-XX-YY)` + task con trong `INDEX.md`.

### 5.3. Ba dạng test giả — CẤM DÙNG

| Dạng | Dấu hiệu | Thay bằng |
| :--- | :--- | :--- |
| **Vacuous** | Assert giá trị mà code chưa bao giờ set (tính năng chưa nối) | Test 2 chiều: có tác dụng khi đúng điều kiện, **không** tác dụng khi bị chặn |
| **Self-referential** | Assert lên chính object/giá trị vừa tạo | Assert hệ quả quan sát được sau thao tác |
| **Bug-locking** | Assert đúng hành vi hiện tại dù spec nói khác | Viết test từ spec/AC; đổi hành vi phải ghi lý do vào bug log |

> Quy tắc vàng: **test phải đỏ khi bug quay lại.** Không mô tả được "bug gì làm test này đỏ" ⇒ test vô nghĩa.

---

## Quy Tắc Bắt Buộc Khi Nghiên Cứu Binary (RE)

Trước khi kết luận *"không đọc được / không tìm thấy / bị pack nên không thể"*, **bắt buộc** tuân theo [docs/REVERSE_ENGINEERING_WORKFLOW.md](file:///d:/Games/Volam/RustClient/docs/REVERSE_ENGINEERING_WORKFLOW.md) và mục **"Quy Tắc Bắt Buộc Khi Nghiên Cứu Binary"** trong [AGENTS.md](file:///d:/Games/Volam/RustClient/AGENTS.md).

Tóm tắt: kiểm kê **mọi** binary → ưu tiên binary không pack (Shiina.dll , represent3.dll, Engine.dll) → chứng minh "packed" bằng bằng chứng PE → trích phần đọc được (imports/resources) → dynamic (Frida) nếu cần → kết luận kèm SHA-256/offset/lệnh tái lập.
