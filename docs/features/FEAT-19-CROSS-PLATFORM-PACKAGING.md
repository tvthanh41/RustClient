# FEAT-19: Đa Nền Tảng (Windows, Linux, macOS) & Đóng Gói Binary Hoàn Chỉnh
## Cross-Compilation Toolchain, Platform Packaging & Standalone Single Binary

> **Metadata:**
> - **Mã tính năng:** `FEAT-19`
> - **Mức độ ưu tiên:** `P3 (Refinement - Mở rộng tương lai & Đóng gói)`
> - **Độ phức tạp:** `6/10`
> - **Tổng số session ước tính:** `3 sessions (~15 giờ)`
> - **Crate đích trong Rust:** `crates/jx2-desktop` (tệp thực thi chính `z.exe` hoặc `jx2-client`)

---

## 1. Tổng Quan Cấp Cao (High-Level Overview)

Mục tiêu lớn cuối cùng của dự án tái xây dựng Game Client bằng Rust là **giải phóng hoàn toàn trò chơi khỏi sự phụ thuộc vào hệ điều hành Windows cổ điển và kiến trúc 32-bit x86**:

1. **Thống Nhất Thành Một Tệp Thực Thi Duy Nhất (Single Standalone Executable):**
   - Loại bỏ hoàn toàn mô hình tách rời phức tạp trước đây (không còn cần một loader nhỏ 168KB để chắp vá vào file lớn 5.24MB bị khóa VMProtect).
   - Xuất bản một tệp thực thi duy nhất (`z.exe` trên Windows hoặc `jx2-client` trên Linux/macOS) được biên dịch 100% từ mã nguồn Rust của dự án.
2. **Biên Dịch Đa Nền Tảng Nguyên Bản (Native Cross-Compilation):**
   - **Windows:** Biên dịch cả bản 32-bit (`i686-pc-windows-msvc`) và 64-bit (`x86_64-pc-windows-msvc`).
   - **Linux:** Biên dịch nguyên bản (`x86_64-unknown-linux-gnu`), cho phép người chơi chạy game mượt mà trên Ubuntu, Fedora, Arch Linux và đặc biệt là **máy chơi game cầm tay Steam Deck (SteamOS)** mà không cần cài đặt Wine hay Proton!
   - **macOS:** Biên dịch nguyên bản cho dòng máy Mac chip Apple Silicon (`aarch64-apple-darwin`) và Intel (`x86_64-apple-darwin`), tận dụng trực tiếp Metal API đồ họa.
3. **Quy Trình Đóng Gói & Tự Động Hóa (Packaging & Deployment):**
   - Thiết lập kịch bản đóng gói tự động: Chỉ cần copy tệp thực thi mới vào thư mục cài đặt game chứa `data/`, `settings/` và `config.ini` là game chạy tức thì (Zero-configuration).

---

## 2. Đánh Giá Mức Độ Quan Trọng & Chiến Lược Đa Nền Tảng

- **Mức độ quan trọng: P3 (Mở rộng).** Được tiến hành sau khi các tính năng cốt lõi đã chạy ổn định. Mang lại giá trị chiến lược to lớn, mở rộng tệp người chơi trên mọi thiết bị hiện đại.
- **Chiến lược kỹ thuật trong Rust:**
  - Nhờ việc toàn bộ các crate nền tảng (`jx2-vfs`, `jx2-app`, `jx2-render`, `jx2-net`, `jx2-audio`, `jx2-text`) đều được xây dựng trên các thư viện chuẩn đa nền tảng (`wgpu`, `winit`, `tokio`, `kira`, `cosmic-text`), việc hỗ trợ hệ điều hành mới chỉ đơn giản là thêm target biên dịch trong Cargo mà không cần viết lại mã nguồn!

---

## 3. Danh Sách Tính Năng Nhỏ (Sub-Features Breakdown)

1. **SUB-19.1: Cấu Hình Cargo Workspace Đa Target (`Toolchain & Targets`)**
   - Thiết lập `.cargo/config.toml` hỗ trợ biên dịch Windows, Linux và macOS.
   - Quản lý các cờ biên dịch tối ưu kích thước và tốc độ (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`).
2. **SUB-19.2: Tích Hợp Toàn Bộ Crate Vào Tệp Thực Thi Chính (`jx2-desktop`)**
   - Điểm vào chương trình `main.rs`: Khởi tạo VFS $\rightarrow$ Khởi tạo Mạng $\rightarrow$ Khởi tạo Cửa sổ Winit & WGPU $\rightarrow$ Nạp giao diện Đăng nhập $\rightarrow$ Chạy Game Loop.
3. **SUB-19.3: Kịch Bản Đóng Gói Phát Hành Tự Động (Release Packaging Script)**
   - Script tự động thu thập binary và kiểm tra tính toàn vẹn với thư mục `Client-2021-Offline-Original`.

---

## 4. Kế Hoạch Phân Rã Nhiệm Vụ 5 Tiếng (Session Task Decomposition)

### TASK-19-01: Cài đặt crate chính jx2-desktop kết nối toàn bộ hệ thống
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P3`
- **Mục tiêu phiên:** Tạo crate `jx2-desktop`, viết `main.rs` kết nối trọn vẹn 18 crate thành phần vào chu trình khởi động của Game Client.
- **Tài liệu tham chiếu:** Hàm `WinMain` trong client gốc.
- **Đầu vào:** Toàn bộ các crate trong `crates/`.
- **Đầu ra:** File `crates/jx2-desktop/src/main.rs`, `crates/jx2-desktop/Cargo.toml`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Khởi chạy tiến trình, nạp `package.ini`, mở cửa sổ đồ họa, nạp màn hình Đăng nhập và sẵn sàng nhận click chuột.
  - [ ] Đóng ứng dụng an toàn khi người chơi bấm nút Thoát.
  - [ ] Chạy `cargo run -p jx2-desktop` hoạt động ổn định.
- **Lệnh kiểm thử:**
  ```powershell
  cargo run -p jx2-desktop
  ```

---

### TASK-19-02: Thiết lập cấu hình biên dịch chéo Cross-Compilation (Linux & macOS)
- **Thời lượng ước tính:** `5.0 giờ`
- **Mức độ ưu tiên:** `P3`
- **Mục tiêu phiên:** Cấu hình toolchain `cross` hoặc `cargo zigbuild` để biên dịch binary Linux x86_64 và macOS từ môi trường phát triển Windows.
- **Tài liệu tham chiếu:** Tài liệu Cargo target triples.
- **Đầu vào:** Mã nguồn `jx2-desktop`.
- **Đầu ra:** File `.cargo/config.toml`, script `scripts/build_all_platforms.ps1`.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Biên dịch thành công binary Linux `target/x86_64-unknown-linux-gnu/release/jx2-client`.
  - [ ] Kiểm tra nhị phân ELF bằng `file` hoặc máy ảo Linux không bị thiếu thư viện phụ thuộc.
  - [ ] Kích thước tệp nhị phân release sau khi strip < 15 MB.
- **Lệnh kiểm thử:**
  ```powershell
  cargo build --release -p jx2-desktop
  ```

---

### TASK-19-03: Kịch bản Đóng gói Phát hành & Thử nghiệm Tương thích Client Gốc
- **Thời lượng ước tính:** `4.5 giờ`
- **Mức độ ưu tiên:** `P3`
- **Mục tiêu phiên:** Viết script tự động copy tệp nhị phân `z.exe` vừa biên dịch vào thư mục `D:\Games\Volam\Client-2021-Offline-Original` và kiểm thử tương thích 100% với tài nguyên gốc.
- **Tài liệu tham chiếu:** Cấu trúc thư mục client gốc.
- **Đầu vào:** Thư mục `D:\Games\Volam\Client-2021-Offline-Original`.
- **Đầu ra:** File `scripts/package_release.ps1` và báo cáo kiểm thử.
- **Tiêu chuẩn hoàn thành (DoD):**
  - [ ] Script tự động sao chép binary vào thư mục client.
  - [ ] Khởi động game trực tiếp bằng `z.exe` mới thay thế file gốc.
  - [ ] Hoàn thành xuất sắc toàn bộ bộ tài liệu kiến trúc của dự án.
- **Lệnh kiểm thử:**
  ```powershell
  powershell -ExecutionPolicy Bypass -File scripts/package_release.ps1
  ```

