# FEAT-15 — Bộ màn hình giao diện người dùng KUi

- **Mã tính năng:** `FEAT-15`
- **Mức ưu tiên:** `P2` · Trải nghiệm người chơi
- **Độ phức tạp:** `9/10`
- **Mô-đun tham chiếu:** `z.exe`, các kiểu `KUi*` và cấu hình trong `ui.pak`
- **Crate đích:** `crates/jx2-screens`

## Mục tiêu

Cung cấp các màn hình để người chơi đăng nhập, chọn nhân vật, tương tác với thế giới và sử dụng các hệ thống của trò chơi. Ưu tiên 13 nhóm màn hình dưới đây. Danh mục các kiểu KUi của máy khách cũ dùng để khảo sát phạm vi. [Bằng chứng về các kiểu KUi](../evidence/kui-type-and-config-inventory.md)

## Màn hình ưu tiên

| Mã | Nhóm màn hình | Phạm vi chức năng |
| --- | --- | --- |
| `SCR-01` | Đăng nhập và chọn máy chủ | Chọn cụm máy chủ, nhập tài khoản và mật khẩu, gửi yêu cầu đăng nhập và hiển thị lỗi. |
| `SCR-02` | Chọn và tạo nhân vật | Hiển thị danh sách do máy chủ trả về, chọn nhân vật và vào thế giới. Tạo nhân vật theo các tham số đã xác minh. Xem trước và xóa nhân vật cần xác minh thêm. |
| `SCR-03` | Thuộc tính và trang bị (F3) | Hiển thị chỉ số và ô trang bị, kéo thả trang bị từ hành trang và cập nhật sau phản hồi của máy chủ. Thao tác cộng điểm cần xác minh thêm. |
| `SCR-04` | Hành trang (F4) | Hiển thị vật phẩm theo ô, các ngăn túi, chú giải vật phẩm và số bạc/vàng khi có dữ liệu. Các thao tác dùng, sắp xếp và khóa vật phẩm cần xác minh thêm. |
| `SCR-05` | Võ công (F5) | Hiển thị võ công đã học, cấp độ và mô tả đã có dữ liệu. Kéo võ công vào thanh phím tắt. Phân nhánh và cộng điểm võ công cần xác minh thêm. |
| `SCR-06` | Bản đồ nhỏ | Hiển thị vị trí người chơi và các thực thể có thể nhìn thấy. Phân loại dấu bản đồ theo dữ liệu thế giới. |
| `SCR-07` | Bản đồ khu vực (Tab) | Bật hoặc tắt bản đồ. Chọn một điểm hợp lệ để yêu cầu tìm đường trong khu vực hiện tại. |
| `SCR-08` | Nhật ký nhiệm vụ (F11) | Xem nhiệm vụ đang thực hiện, tiến độ và nhiệm vụ đã hoàn thành. Phối hợp với FEAT-16. |
| `SCR-09` | Trò chuyện đa kênh | Xem lịch sử, cuộn nội dung, chọn kênh và nhập tin nhắn. Phối hợp với FEAT-17. |
| `SCR-10` | Trình đơn hệ thống và tùy chọn (Esc) | Điều phối phím Esc, chỉnh chế độ hiển thị và âm lượng, lưu cài đặt và thoát. |
| `SCR-11` | Giao dịch và bày bán | Quản lý vật phẩm và tiền trong giao dịch, khóa và xác nhận theo trạng thái của máy chủ, cùng luồng mở và đóng quầy hàng. Phối hợp với FEAT-17. |
| `SCR-12` | Tổ đội và bang hội | Xem thành viên và thực hiện các thao tác quản lý mà hệ thống hỗ trợ. Phối hợp với FEAT-17. |
| `SCR-13` | Thương khố và cửa hàng | Mở thương khố hoặc cửa hàng, chuyển vật phẩm, xem danh sách hàng và xử lý kết quả mua bán. Phối hợp với FEAT-16. |

## Kiến trúc tích hợp

- **Bố cục giao diện.** Tái sử dụng bộ phân tích INI, `LayoutLoader` và cây điều khiển của `jx2-ui`. Khai báo bố cục gốc của dự án bằng dữ liệu để có thể điều chỉnh vị trí, kích thước và kiểu trình bày tập trung. Tra cứu cấu hình cũ theo mã băm đã xác minh khi cần phân tích định dạng. [Bằng chứng về kho bố cục](../evidence/kui-layout-archive-inventory.md)
- **Điều phối cửa sổ.** Dùng `DawnUiShell` làm nơi quản lý thứ tự cửa sổ, tiêu điểm và cửa sổ chặn tương tác. Phím Esc ưu tiên ô nhập và thao tác kéo, sau đó đóng một cửa sổ. Khi ngăn xếp trống, phím Esc mở trình đơn hệ thống. [Bằng chứng về lớp tích hợp](../evidence/screen-runtime-assembly.md)
- **Dữ liệu trò chơi.** `jx2-screens` kết nối vòng lặp ứng dụng, bộ kết xuất, phiên mạng và các bộ điều khiển màn hình. Giữ trạng thái nhân vật, vật phẩm, võ công và di chuyển ở các phân hệ hiện có. Bố cục, hình ảnh và nội dung hiển thị dùng thiết kế riêng của dự án.
- **Đăng nhập và cài đặt.** Dùng bộ mã hóa và giải mã Bishop hiện có cho các luồng đã có dữ liệu kiểm chứng. Dùng cấu hình Rust có tên rõ ràng cho các tùy chọn của ứng dụng. [Bằng chứng về phiên Bishop](../evidence/bishop-screen-session-seam.md) · [Bằng chứng về cài đặt](../evidence/kui-user-settings.md)

## Kế hoạch thực hiện

Bắt đầu bằng lớp tích hợp màn hình và điều phối phím Esc. Tiếp theo tích hợp trang bị, hành trang, võ công và bản đồ. Sau đó nối luồng đăng nhập, chọn và tạo nhân vật, cùng các tùy chọn hệ thống. Những nhóm cần hợp đồng dữ liệu bổ sung có nhiệm vụ khảo sát riêng trong danh mục.

Thứ tự, phụ thuộc, điều kiện dừng và tiêu chí nghiệm thu nằm trong các hồ sơ nhiệm vụ. [Danh mục nhiệm vụ FEAT-15](../tasks/FEAT-15/INDEX.md)
