# Khung Thực Thi Nhiệm Vụ 5 Tiếng Cho AI Agent (Task Execution Framework)
## Quy Chuẩn Phân Rã, Điểm Dừng Phê Duyệt & Nghiệm Thu Cho Các Phiên Làm Việc

> **Mục đích:** Đảm bảo mọi tính năng lớn (Epic) trong dự án tái xây dựng Game Client bằng Rust đều được chia nhỏ thành các nhiệm vụ nguyên tử (Atomic Tasks) có thể hoàn thành trọn vẹn trong **1 phiên làm việc tối đa 5 tiếng** của AI Agent hoặc Lập trình viên.

---

## 1. Cấu Trúc Phân Cấp 3 Cấp Độ (3-Tier Hierarchy)

Mọi phân hệ trong dự án đều tuân theo hệ thống phân cấp đồng nhất:

```
[Level 1: Tính Năng Lớn - Major Feature / Epic] (19 Tính năng lớn)
   └── [Level 2: Tính Năng Nhỏ - Sub-Feature] (Mỗi tính năng lớn có 3 - 6 tính năng nhỏ)
          └── [Level 3: Nhiệm Vụ Phiên 5 Tiếng - Atomic Task] (Thời gian: 1.5h - 5h)
```

### Ví dụ minh họa:
- **Level 1 (Major Feature):** `FEAT-01: Hệ Thống Tệp Ảo & Quản Lý Gói PAK`
  - **Level 2 (Sub-Feature):** `SUB-01.1: Thuật toán Băm Chuỗi & Giải Nén aPLib Bitstream`
    - **Level 3 (Atomic Task):** `TASK-01-01: Cài đặt thuật toán g_FileNameHash bằng Rust (Thời gian: 2.5h)`
    - **Level 3 (Atomic Task):** `TASK-01-02: Cài đặt bộ giải nén aPLib Bitstream Decompressor (Thời gian: 4.5h)`

---

## 2. Tiêu Chuẩn Cho Một Task 5 Tiếng (5-Hour Session Standard)

Một task được coi là hợp lệ khi thỏa mãn toàn bộ các điều kiện sau:

1. **Giới hạn thời gian nghiêm ngặt:** Khối lượng công việc không vượt quá 5 tiếng làm việc tập trung. Nếu một công việc quá phức tạp (ví dụ: "Viết toàn bộ bộ nạp map 2.5D"), nó **bắt buộc phải được chia nhỏ hơn nữa** (ví dụ: Task A: Parse file header và tile layer; Task B: Render tile layer lên màn hình; Task C: Load chướng ngại vật).
2. **Độc lập và tự kiểm thử được (Self-Contained & Testable):** Sau khi hoàn thành phiên 5 tiếng, mã nguồn phải biên dịch thành công (`cargo check` không lỗi) và có ít nhất 1 bài kiểm thử tự động (`cargo test`) chứng minh tính đúng đắn.
3. **Không làm hỏng luồng làm việc (Non-Breaking):** Không để lại mã lỗi, cảnh báo chưa xử lý hoặc file dở dang làm ảnh hưởng đến các session tiếp theo.

---

## 3. Điểm Dừng Bắt Buộc: Yêu Cầu Người Dùng Phê Duyệt (User Approval Checkpoint)

> [!CAUTION]
> **QUY TẮC BẮT BUỘC:** Sau khi hoàn thành bước nghiên cứu sâu (dùng `/reverse-engineer-anything`) và lập danh sách chi tiết các `Task-XX-YY.md` cho một feature hoặc phase, **AI AGENT PHẢI DỪNG LẠI NGAY LẬP TỨC**.
> 
> Tuyệt đối không được tự ý chuyển sang bước viết mã (implement) khi chưa nhận được sự đồng ý/phê duyệt rõ ràng từ người dùng.

Agent phải trình bày tóm tắt:
1. Kết quả phân tích binary và các mẫu dữ liệu thực tế.
2. Danh sách các task chi tiết dự kiến (thời lượng, mục tiêu, Acceptance Criteria).
3. Đề xuất phương án tối ưu nhất ("Think First - Code Later") và hỏi ý kiến người dùng.

---

## 4. Cấu Trúc Khai Báo Task Chuẩn Cho AI Agent

Mỗi task trong tài liệu chi tiết được định dạng bằng cấu trúc Markdown chuẩn để AI Agent có thể dễ dàng phân tích cú pháp:

```markdown
### TASK-XX-YY: [Tên nhiệm vụ ngắn gọn]
- **Thời lượng ước tính:** [1.5h - 5.0h]
- **Mức độ ưu tiên:** [P0 / P1 / P2 / P3]
- **Mục tiêu phiên:** [Mô tả 1-2 câu kết quả cần đạt]
- **Tài liệu tham chiếu:** [Đường dẫn file mã nguồn gốc hoặc binary offset]
- **Đầu vào (Inputs):**
  - [Tệp mẫu, byte dữ liệu hoặc API phụ thuộc]
- **Đầu ra (Outputs):**
  - [Đường dẫn file Rust tạo mới hoặc chỉnh sửa, ví dụ: `crates/jx2-vfs/src/hash.rs`]
- **Tiêu chuẩn hoàn thành (Definition of Done - DoD):**
  - [x] Tiêu chí 1 (ví dụ: Mã nguồn biên dịch không lỗi cảnh báo)
  - [x] Tiêu chí 2 (ví dụ: Kết quả băm chuỗi khớp 100% với mẫu gốc của Kingsoft)
  - [x] Tiêu chí 3 (ví dụ: Viết Unit Test và chạy `cargo test` vượt qua 100%)
- **Lệnh kiểm thử tự động (Verification Command):**
  ```powershell
  cargo test -p <tên_crate> --test <tên_test>
  ```
```

---

## 5. Bảng Theo Dõi Tiến Độ Phiên Làm Việc (Session Tracking Log)

Mỗi khi một AI Agent hoàn thành một session, nó sẽ ghi lại kết quả vào bảng nhật ký này hoặc trực tiếp vào tài liệu tính năng tương ứng:

| Mã Task | Phiên Làm Việc | Người Thực Hiện / Model | Thời Gian | Trạng Thái | Ghi Chú & Mã Commit |
| :---: | :---: | :---: | :---: | :---: | :--- |
| `TASK-01-01` | Session 1 | AI Agent | 2h 30m | `COMPLETED` | Băm chuỗi 10,000 tên file không trùng lặp |
| `TASK-01-02` | Session 2 | AI Agent | 4h 15m | `COMPLETED` | Giải nén aPLib thành công gói `settings_c.pak` |
| `...` | ... | ... | ... | `PLANNED` | Đang chờ phân bổ session |
