# FEAT-03: Bộ Phân Tích Cấu Hình & Bảng Dữ Liệu TSV/INI
## Configuration Parser (KIniFile), Tab-Separated Values (KTabFile) & Game Data Tables

> **Metadata:**
> - **Mã tính năng:** `FEAT-03`
> - **Mức độ ưu tiên:** `P0 (Critical - Bắt buộc làm trước)`
> - **Độ phức tạp:** `5/10`
> - **Tổng số session ước tính:** `3 sessions (~15 giờ)`
> - **Module gốc Kingsoft:** `engine.dll` / `Shiina.dll` (`KIniFile`, `KTabFile`, `ITabFile`)
> - **Crate đích trong Rust:** `crates/jx2-data`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Toàn bộ logic vận hành của Võ Lâm Truyền Kỳ 2 (từ danh sách server, tham số đồ họa, bố cục giao diện, chỉ số vũ khí trang bị, công thức thuộc tính quái vật, danh sách NPC đến hiệu ứng kỹ năng) đều được Kingsoft lưu trữ dưới 2 dạng tệp chính:

1. **Định dạng INI (`KIniFile`):**
   - Phân đoạn `[Section]`, các cặp `Key=Value`.
   - Các kiểu dữ liệu chuyên biệt: Số nguyên (`GetInteger`), chuỗi ký tự (`GetString`), hình chữ nhật 4 số nguyên `Left,Top,Width,Height` (`GetRect`), màu sắc RGB/RGBA (ví dụ cấu hình ánh sáng trong `config.ini`: `MIDNIGHT=0,120,150,180`).
   - Xử lý chú thích bằng dấu `;` hoặc `//`.
2. **Định dạng Bảng phân cách Tab (`KTabFile` / TSV):**
   - Tệp văn bản phẳng trong đó dòng đầu tiên là tên các cột, các dòng tiếp theo là các hàng dữ liệu phân cách nhau bằng ký tự Tab (`\t`).
   - Tra cứu dữ liệu cực nhanh qua tên cột hoặc chỉ số cột $O(1)$ và chỉ số hàng.
   - Hỗ trợ các trường rỗng, chuỗi thoát đặc biệt, và số nguyên có dấu/không dấu.
3. **Cơ chế nạp trực tiếp từ VFS:** Các bộ phân tích phải có khả năng nạp dữ liệu trực tiếp từ luồng byte trong bộ nhớ do `jx2-vfs` cung cấp mà không bắt buộc tệp phải nằm vật lý trên đĩa cứng.

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P0 (Bắt buộc).** Nếu không có phân hệ này, game không thể khởi tạo giao diện UI (nạp từ `Ui/*.ini`) và không thể nạp các bảng cân bằng chỉ số nhân vật, kỹ năng, trang bị (`settings/*.txt`).
- **Chiến lược đa nền tảng:**
  - Định dạng file gốc của Kingsoft chứa nhiều ký tự xuống dòng kiểu Windows (`\r\n`), nhưng có thể có file do lập trình viên sửa bằng Linux (`\n`). Parser trong Rust sẽ xử lý đồng nhất cả hai loại kết thúc dòng (`CRLF` và `LF`).
  - Hỗ trợ giải mã tự động các file được mã hóa theo bảng mã tiếng Việt TCVN3, GBK (tiếng Trung) hoặc UTF-8 sang chuỗi chuẩn `String` trong Rust.
  - Sử dụng kỹ thuật zero-copy parsing (`&'a str`) để nạp hàng chục ngàn dòng dữ liệu chỉ trong vài mili-giây.

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-03.1: Bộ Phân Tích Cấu Hình INI Đa Năng (`IniDocument`)**
   - Phân tích cú pháp section, key, value, bỏ qua khoảng trắng và dòng chú thích.
   - Cung cấp các phương thức tiện ích: `get_int`, `get_bool`, `get_string`, `get_rect`, `get_color`.
   - Hỗ trợ ghi đè hoặc chỉnh sửa giá trị trong bộ nhớ.
2. **SUB-03.2: Bộ Phân Tích Bảng Dữ Liệu TSV Tốc Độ Cao (`TabDocument`)**
   - Phân tích dòng tiêu đề (Header row), xây dựng bản đồ tên cột $\rightarrow$ chỉ số cột.
   - Phân tích các hàng dữ liệu (Data rows) với phân cách Tab.
   - Truy xuất giá trị theo `(row, col_name)` hoặc `(row, col_idx)` với kiểu an toàn.
3. **SUB-03.3: Hệ Thống Nạp Dữ Liệu Tự Động Từ VFS**
   - Tích hợp chặt chẽ với `jx2-vfs`: Nạp trực tiếp từ `vfs.open("settings/npc.txt")`.
   - Bộ đệm lưu trữ (Cache) tránh đọc lại nhiều lần các bảng dữ liệu tĩnh.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-03-01: Cài đặt bộ phân tích IniDocument hoàn chỉnh theo chuẩn Kingsoft
- **Thời lượng ước tính:** `3.5 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Tạo crate `jx2-data` và viết struct `IniDocument` hỗ trợ đầy đủ các hàm đọc như `KIniFile` của Kingsoft.
- **Tài liệu tham chiếu:** File `config.ini`, `package.ini`, `app.ini` trong `Client-2021-Offline-Original`.
- **Đầu vào:** Nội dung chuỗi từ các file INI thực tế.
- **Đầu ra:** File `crates/jx2-data/src/ini.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Đọc đúng các section, key-value phức tạp có chứa dấu phẩy, khoảng trắng.
  - [ ] Cài đặt hàm `get_rect(section, key) -> Option<Rect>` và `get_color(section, key) -> Option<Color>`.
  - [ ] Unit test nạp `config.ini` và `package.ini` đọc ra kết quả khớp 100% mong đợi.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-data --test ini_tests
  ```

---

### TASK-03-02: Cài đặt bộ phân tích TabDocument đọc các bảng dữ liệu .txt
- **Thời lượng ước tính:** `4.0 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Xây dựng struct `TabDocument` đọc các bảng dữ liệu ngăn cách bằng Tab với khả năng tra cứu tên cột $O(1)$.
- **Tài liệu tham chiếu:** Các file bảng biểu trích xuất trong `Jx2_2017_Research/extracted_settings/`.
- **Đầu vào:** File mẫu `settings/serverlist.ini` hoặc `settings/item.txt`.
- **Đầu ra:** File `crates/jx2-data/src/tab.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Nạp được bảng có hàng nghìn dòng trong thời gian dưới 10 ms.
  - [ ] Tra cứu đúng giá trị bằng tên cột chuỗi và chỉ số dòng.
  - [ ] Xử lý an toàn khi ô trống hoặc số âm.
  - [ ] Unit test kiểm thử độ chịu tải với bảng 5,000 dòng.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-data --test tab_tests
  ```

---

### TASK-03-03: Tích hợp Pipeline nạp dữ liệu VFS và chuyển đổi Encoding
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Kết nối `jx2-data` với `jx2-vfs`, tự động chuyển mã TCVN3/GBK sang UTF-8 khi đọc text và đóng gói API hoàn chỉnh.
- **Tài liệu tham chiếu:** Bảng mã TCVN3 chuẩn và các tệp settings gốc.
- **Đầu vào:** File nhị phân thô từ VFS.
- **Đầu ra:** File `crates/jx2-data/src/loader.rs` và `crates/jx2-data/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Hàm `load_ini_from_vfs(vfs, path)` và `load_tab_from_vfs(vfs, path)` chạy mượt mà.
  - [ ] Ký tự tiếng Việt có dấu sau khi đọc không bị biến dạng hoặc lỗi font.
  - [ ] Xuất bản bản build alpha của crate `jx2-data`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-data
  ```

