# FEAT-01: Hệ Thống Tệp Ảo (VFS) & Quản Lý Gói Dữ Liệu PAK
## Virtual File System, PAK Archive Manager & Decompression Pipeline

> **Metadata:**
> - **Mã tính năng:** `FEAT-01`
> - **Mức độ ưu tiên:** `P0 (Critical - Bắt buộc làm trước)`
> - **Độ phức tạp:** `7/10`
> - **Tổng số session ước tính:** `4 sessions (~20 giờ)`
> - **Module gốc Kingsoft:** `engine.dll` / `Shiina.dll` (`g_OpenFile`, `g_FileNameHash`, `g_LoadPackageFiles`)
> - **Crate đích trong Rust:** `crates/jx2-vfs`

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Toàn bộ tài nguyên của game Võ Lâm Truyền Kỳ 2 (ảnh, âm thanh, map, mô hình, font, dữ liệu INI/TXT, kịch bản) được lưu trữ trong các tệp lưu trữ nén mang phần mở rộng `.pak` trong thư mục `\data`.

Hệ thống tệp ảo (Virtual File System - VFS) chịu trách nhiệm:
1. Đọc tệp cấu hình `package.ini` tại thư mục gốc của game client để xác định danh sách các tệp `.pak` và thứ tự ưu tiên (khóa nhỏ hơn ưu tiên cao hơn, từ `0=` đến `31=`).
2. Tự động kiểm tra tệp rời ngoài ổ đĩa trước (`g_nFindFileMode`), nếu không tìm thấy mới tra cứu trong các tệp `.pak`.
3. Băm chuỗi đường dẫn tệp (chuẩn hóa gạch chéo `/` thành `\`, chuyển chữ in hoa thành thường) bằng thuật toán băm đa thức cuốn vòng `g_FileNameHash` XOR với hằng số `0x12345678`.
4. Tìm kiếm nhị phân $O(\log N)$ trên bảng chỉ mục đã sắp xếp trong từng gói PAK.
5. Giải nén luồng bitstream aPLib (LZ77 cải tiến) ra bộ nhớ để cấp cho các phân hệ đồ họa, âm thanh và dữ liệu.

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P0 (Tuyệt đối quan trọng).** Không có VFS, game không thể nạp được bất kỳ tệp dữ liệu nào và sẽ văng ngay khi khởi động.
- **Tác động đa nền tảng:**
  - Trên Windows, hệ thống tệp không phân biệt hoa thường (`Case-Insensitive`), nhưng trên Linux và macOS, đường dẫn phân biệt hoa thường (`Case-Sensitive`).
  - Đường dẫn trong game gốc sử dụng dấu gạch chéo ngược Win32 (`\settings\serverlist.ini`). Crate Rust `jx2-vfs` sẽ chuẩn hóa toàn bộ đường dẫn nội bộ sang định dạng chung độc lập với hệ điều hành, đảm bảo chạy mượt mà trên Linux và macOS mà không gặp lỗi "File not found".
  - Sử dụng cơ chế ánh xạ bộ nhớ (`memmap2`) để đọc file PAK cực nhanh và tiết kiệm RAM tối đa.

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-01.1: Thuật Toán Băm Đường Dẫn & Chuẩn Hóa Tên Tệp**
   - Chuẩn hóa ký tự phân cách đường dẫn (`/` $\rightarrow$ `\`).
   - Chuyển toàn bộ chuỗi sang chữ thường (lowercase).
   - Thuật toán băm đa thức cuốn vòng modulo `0x8000000B` và phép XOR `0x12345678`.
2. **SUB-01.2: Định Dạng Gói PAK & Tra Cứu Chỉ Mục Nhị Phân**
   - Phân tích cấu trúc Header 32 bytes (`Magic: PACK = 0x4B434150`, `uCount`, `uIndexOffset`, `uDataOffset`).
   - Phân tích bản ghi Index Table 16 bytes (`uHash`, `uOffset`, `uUncompressedSize`, `uCompressedSize`).
   - Tìm kiếm nhị phân nhị thức $O(\log N)$ theo mã băm `uHash`.
3. **SUB-01.3: Bộ Giải Nén Dữ Liệu aPLib Thuần Rust**
   - Giải nén luồng bitstream aPLib (cờ nén `0x20000000`).
   - Hỗ trợ dữ liệu không nén (`uCompressedSize == uUncompressedSize`).
   - Bộ đệm an toàn, kiểm tra kích thước đầu ra chống lỗi tràn bộ nhớ.
4. **SUB-01.4: Bộ Điều Phối VFS & Cơ Chế Ghi Đè (VFS Pipeline & Overrides)**
   - Phân tích `package.ini` nạp danh sách gói theo thứ tự ưu tiên.
   - Cơ chế kiểm tra tệp thực ngoài ổ đĩa trước (Disk Fallback / Override).
   - Cung cấp API đọc tệp đồng bộ và bất đồng bộ (`read_file`, `read_to_string`).

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-01-01: Cài đặt thuật toán g_FileNameHash & Chuẩn hóa đường dẫn
- **Thời lượng ước tính:** `2.5 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Tạo crate `jx2-vfs` và cài đặt hàm `hash_file_name(path: &str) -> u32` đạt độ chính xác 100% so với Kingsoft.
- **Tài liệu tham chiếu:** `docs/02_PAK_FORMAT_AND_PROCESSING.md` trong `Jx2_2017_Research`.
- **Đầu vào:** Chuỗi kiểm thử: `\settings\serverlist.ini`, `\ui\ui32\base.ini`, `\data\thuong1.pak`.
- **Đầu ra:** File `crates/jx2-vfs/src/hash.rs` và unit test tương ứng.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Hàm băm xử lý đúng ký tự UTF-8 và ANSI.
  - [ ] Bộ 50 test case so sánh với mã băm trích xuất từ `scripts/jx2_hasher.py` đạt tỷ lệ khớp 100%.
  - [ ] Chạy `cargo test -p jx2-vfs --test hash_tests` vượt qua không cảnh báo.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-vfs --test hash_tests
  ```

---

### TASK-01-02: Cài đặt bộ giải nén aPLib Bitstream Decompressor thuần Rust
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Viết bộ giải nén bitstream aPLib thuần Rust không phụ thuộc vào thư viện C bên ngoài.
- **Tài liệu tham chiếu:** Thuật toán giải nén aPLib trong `engine.dll` và script `verify_decompress.py`.
- **Đầu vào:** Các khối dữ liệu nén mẫu trích xuất từ `settings_c.pak` và `serverlist.pak`.
- **Đầu ra:** File `crates/jx2-vfs/src/aplib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Giải nén thành công khối dữ liệu nén thành nội dung gốc.
  - [ ] Khớp SHA-256 sau giải nén với file gốc chuẩn trên đĩa.
  - [ ] Xử lý an toàn các khối dữ liệu hỏng hoặc cụt đuôi (trả về `Result<Vec<u8>, VfsError>` thay vì panic).
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-vfs --test aplib_tests
  ```

---

### TASK-01-03: Xây dựng cấu trúc Parser đọc Header và Index Table của file .PAK
- **Thời lượng ước tính:** `4.0 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Đọc và parse cấu trúc tệp `.pak` từ đĩa, xây dựng bảng chỉ mục trong bộ nhớ và hàm tìm kiếm nhị phân $O(\log N)$.
- **Tài liệu tham chiếu:** Cấu trúc 32 bytes header và 16 bytes record trong `docs/02_PAK_FORMAT_AND_PROCESSING.md`.
- **Đầu vào:** File `D:\Games\Volam\Client-2021-Offline-Original\data\thuong1.pak`.
- **Đầu ra:** File `crates/jx2-vfs/src/pak.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Ánh xạ mmap hoặc đọc buffer an toàn.
  - [ ] Parse đúng số lượng tệp `uCount` và mảng bản ghi `PakEntry`.
  - [ ] Hàm `PakArchive::find_entry_by_hash(hash: u32) -> Option<&PakEntry>` tìm kiếm trong $O(\log N)$.
  - [ ] Đọc thử 1 file bất kỳ trong PAK và giải nén thành công.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-vfs --test pak_tests
  ```

---

### TASK-01-04: Tích hợp VFS hoàn chỉnh, đọc package.ini và cơ chế ghi đè
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P0`
- **Mục tiêu phiên:** Hoàn thiện struct `VirtualFileSystem` nạp danh sách PAK theo thứ tự ưu tiên từ `package.ini`, kiểm tra file đĩa trước và cung cấp API đọc tệp toàn diện cho cả client.
- **Tài liệu tham chiếu:** `package.ini` trong `Client-2021-Offline-Original`.
- **Đầu vào:** Thư mục gốc `D:\Games\Volam\Client-2021-Offline-Original`.
- **Đầu ra:** File `crates/jx2-vfs/src/vfs.rs` và `crates/jx2-vfs/src/lib.rs`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Nạp thành công toàn bộ danh sách PAK trong `package.ini`.
  - [ ] Đọc thử tệp rời trên đĩa (ví dụ `settings/serverlist.ini`) và kiểm tra tính năng override tệp trong PAK.
  - [ ] API bất đồng bộ và đa luồng an toàn (`Send + Sync`).
  - [ ] Xuất bản bản build alpha của crate `jx2-vfs`.
- **Lệnh kiểm thử:**
  ```powershell
  cargo test -p jx2-vfs
  ```

