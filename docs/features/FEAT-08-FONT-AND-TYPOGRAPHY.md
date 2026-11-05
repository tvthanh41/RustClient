# FEAT-08: Bộ Xử Lý Font Chữ, Bản Địa Hóa TCVN3 & Định Dạng Text
## Vietnamese TCVN3 / GBK Decoding, Multi-Platform TTF Rasterizer & Rich-Text Layout

> **Metadata:**
> - **Mã tính năng:** `FEAT-08`
> - **Mức độ ưu tiên:** `P1 (Core Gameplay - Cốt lõi trải nghiệm)`
> - **Độ phức tạp:** `6/10`
> - **Tổng số session ước tính:** `3 sessions (~15 giờ)`
> - **Module gốc Kingsoft:** `represent3.dll` (`KFont`, `iRepresentShell::OutputText`), `localization.dll`
> - **Crate đích trong Rust:** `crates/jx2-text`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Trong các game online thập niên 2000 tại Việt Nam, vấn đề hiển thị ngôn ngữ là một thách thức kỹ thuật lớn:

1. **Bảng Mã Tiếng Việt Cổ Điển TCVN3 (Tiêu Chuẩn Việt Nam 3 / ABC):**
   - Game client gốc của VNG/Kingsoft sử dụng bảng mã TCVN3 1-byte, trong đó các nguyên âm có dấu tiếng Việt (`á, à, ả, ã, ạ, ă, â, đ, ê, ô, ơ, ư`) được ánh xạ vào dải byte mở rộng từ `0x80` đến `0xFF`.
   - Nếu nạp chuỗi này trực tiếp vào engine hiện đại mà không chuyển đổi, toàn bộ chữ tiếng Việt sẽ bị hiển thị thành các ký tự rác (ví dụ `BiÖn Kinh`, `T­¬ng D­¬ng`).
   - Cần có bộ chuyển đổi 2 chiều chính xác 100%: `TCVN3` $\leftrightarrow$ `UTF-8` (Unicode chuẩn quốc tế).
2. **Ký Tự Tiếng Trung (GBK / Big5):**
   - Trong các file kịch bản hoặc gói tin máy chủ chưa được dịch thuật hoàn chỉnh, có nhiều chuỗi sử dụng bảng mã GBK tiếng Trung 2-byte. Bộ phân tích phải tự động nhận diện và chuyển đổi sang UTF-8.
3. **Bộ Định Dạng Văn Bản Giàu Tính Năng (Rich-Text Parser):**
   - Kingsoft sử dụng hệ thống thẻ định dạng inline trong các chuỗi chat và mô tả vật phẩm:
     - Thẻ màu: `<color=yellow>Ngoại công tăng: </color><color=green>+150</color>` hoặc `<color=0xFF00FF00>`.
     - Thẻ liên kết vật phẩm: `<link=item:3284>Kim Xà Kiếm</link>` (cho phép người chơi click chuột để mở popup xem thông số).
     - Thẻ biểu tượng cảm xúc (Emoticons) và icon: `<pic=5>`.
4. **Bộ Dàn Trang & Dựng Hình Chữ Đa Nền Tảng (Text Layout & TTF Rasterizer):**
   - Dàn dòng tự động (Word Wrapping), ngắt dòng khi quá độ rộng hộp thoại, căn lề (Trái, Giữa, Phải).
   - Dựng chữ sắc nét bằng font TrueType (`.ttf` trong `data/font.pak` hoặc font hệ thống) bằng bộ rasterizer đa nền tảng (`cosmic-text` hoặc `ab_glyph`).

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P1 (Cốt lõi).** Toàn bộ giao diện UI, tên người chơi, thanh máu, kênh chat, lời thoại NPC và chỉ số trang bị đều dựa trên văn bản.
- **Chiến lược đa nền tảng:**
  - Kingsoft phụ thuộc vào hàm GDI của Windows (`CreateFontA`, `TextOutA`), khiến font chữ trên Linux/macOS bị vỡ hoặc không hiển thị được.
  - Crate `jx2-text` sử dụng engine render font thuần Rust:
    - Độc lập 100% với hệ điều hành: Chạy giống hệt nhau trên Windows, Linux và macOS.
    - Caching Texture Glyph Atlas trên GPU: Mỗi chữ cái chỉ rasterize 1 lần duy nhất, sau đó vẽ lại cực nhanh từ bộ nhớ VRAM.

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-08.1: Bộ Chuyển Đổi Bảng Mã TCVN3 / GBK $\leftrightarrow$ UTF-8**
   - Bảng tra cứu ánh xạ ký tự TCVN3 1-byte sang Unicode UTF-8 chuẩn.
   - Nhận diện và chuyển đổi an toàn các chuỗi ký tự hỗn hợp (vừa có tiếng Anh, vừa có dấu tiếng Việt).
2. **SUB-08.2: Bộ Phân Tích Thẻ Inline Rich-Text (BBCode Style Parser)**
   - Tách chuỗi thành các phân đoạn văn bản (`TextSpan`) mang thuộc tính màu sắc, font chữ và siêu liên kết.
   - Xử lý các thẻ đóng mở lồng nhau an toàn, không crash khi gặp cú pháp hỏng.
3. **SUB-08.3: Bộ Dàn Trang & Cắt Khung Văn Bản (Text Layout Engine)**
   - Tính toán chiều rộng và chiều cao của chuỗi chữ theo pixel.
   - Tự động ngắt dòng theo từ (Word Wrap) khi vượt quá chiều rộng cho phép của cửa sổ.
4. **SUB-08.4: Pipeline Render Font Chữ Lên GPU (Glyph Atlas Renderer)**
   - Nạp file font TrueType (`.ttf`) từ VFS.
   - Rasterize ký tự thành ảnh bitmap xám và nạp vào Texture Atlas của GPU.
   - Vẽ chuỗi chữ bằng các Quad có màu sắc tùy biến.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-08-01: Cài đặt bộ chuyển đổi bảng mã TCVN3 $\leftrightarrow$ UTF-8
- **Thời lượng ước tính:** `3.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Tạo crate `jx2-text` và viết module chuyển đổi 2 chiều giữa TCVN3 (ABC) và UTF-8.
- **Tài liệu tham chiếu:** Tiêu chuẩn bảng mã TCVN 5712:1993 và các chuỗi text trích xuất từ `settings/`.
- **Đầu vào:** Chuỗi byte TCVN3 mẫu (ví dụ: `BiÖn Kinh`, `T­¬ng D­¬ng`, `ThiÕu L©m`).
- **Đầu ra:** File `crates/jx2-text/src/encoding/tcvn3.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Chuyển đổi chính xác 100% toàn bộ nguyên âm hoa, thường có dấu và chữ Đ/đ.
  - [ ] Hàm `tcvn3_to_utf8(&[u8]) -> String` và ngược lại `utf8_to_tcvn3(&str) -> Vec<u8>`.
  - [ ] Unit test với 500 từ vựng tiếng Việt kiếm hiệp phổ biến.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-text --test tcvn3_tests
  ```

---

### TASK-08-02: Cài đặt bộ phân tích thẻ Rich-Text (Màu sắc, Font, Item Link)
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Viết parser bóc tách chuỗi định dạng inline có chứa `<color=...>` và `<link=...>` thành danh sách `TextSpan`.
- **Tài liệu tham chiếu:** Cú pháp định dạng chuỗi trong chat và tooltip trang bị của Kingsoft.
- **Đầu vào:** Chuỗi: `<color=yellow>Tên: </color><color=green>Đồ Long Đao</color> <color=red>[Cực Phẩm]</color>`.
- **Đầu ra:** File `crates/jx2-text/src/rich_text.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Hỗ trợ tên màu bằng chữ (`red`, `green`, `yellow`, `blue`, `white`) và mã hex (`0xFF00FF00`).
  - [ ] Trích xuất được siêu liên kết `item:id` để xử lý click chuột.
  - [ ] Chống sập ứng dụng khi chuỗi bị thiếu thẻ đóng `</color>`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-text --test rich_text_tests
  ```

---

### TASK-08-03: Dựng hình Font TrueType và Quản lý Glyph Atlas trên GPU
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P1`
- **Mục tiêu phiên:** Nạp font `.ttf`, rasterize ký tự ra GPU Texture Atlas và viết hàm vẽ chuỗi chữ Rich-Text lên màn hình game.
- **Tài liệu tham chiếu:** Các file font trong `data/font.pak` và thư viện `ab_glyph`.
- **Đầu vào:** File font `font/simsun.ttf` hoặc font tiếng Việt tương thích.
- **Đầu ra:** File `crates/jx2-text/src/rasterizer.rs`, `crates/jx2-text/src/renderer.rs` và `crates/jx2-text/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Dựng hình được chuỗi chữ tiếng Việt có dấu với màu sắc rực rỡ lên cửa sổ game.
  - [ ] Hỗ trợ chữ có viền đen (Text Outline/Shadow) giúp đọc rõ trên nền bản đồ sáng màu.
  - [ ] Xuất bản bản build alpha của crate `jx2-text`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-text --example render_text
  ```

