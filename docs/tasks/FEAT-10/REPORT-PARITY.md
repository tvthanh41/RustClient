# Báo Cáo Đối Soát Hình Ảnh — FEAT-10 (DawnUI)

> **Ngày:** 2026-11-08 · **Branch:** `feat/FEAT-10-widget-framework` · **Task:** Task-10-10 (AC-3, AC-7)
>
> **Nguyên tắc:** chỉ ghi "khớp" khi có **ảnh gốc cùng màn hình** để so. Màn hình chưa có ảnh
> gốc ⇒ ghi **"chưa đối soát được"** kèm lý do. Không dùng chữ "khớp 100%".

---

## 1. Ảnh render của shell (3 màn hình thật)

| Màn hình | Hash | Ảnh render | Nguồn đối chứng | Kết luận |
| :--- | :--- | :--- | :--- | :--- |
| Két đồ (kho thương hội) | `0x2B542C79` | [`shell_2B542C79.png`](../../assets/FEAT-10/shell_2B542C79.png) | **Không có ảnh gốc** | **Chưa đối soát được** |
| Bảng xếp hạng | `0x76CBE8C8` | [`shell_76CBE8C8.png`](../../assets/FEAT-10/shell_76CBE8C8.png) | **Không có ảnh gốc** | **Chưa đối soát được** + có lỗi đã biết (§3) |
| Hộp thoại nhập OTP | `0xEDFA442B` | [`shell_EDFA442B.png`](../../assets/FEAT-10/shell_EDFA442B.png) | **Không có ảnh gốc** | **Chưa đối soát được** + có lỗi đã biết (§3) |
| Màn hình tiêu đề (client gốc) | — | [`orig_client_title_screen_2560x1440.png`](../../assets/FEAT-10/orig_client_title_screen_2560x1440.png) | Ảnh chụp client gốc | Chỉ dùng tham chiếu phong cách, **không** phải layout trong `ui.pak` |

**Kết luận tổng quát:** trong 3 màn hình nghiệm thu, **0** màn hình có ảnh gốc cùng góc để so
pixel. Vì vậy báo cáo này **không** đưa ra bất kỳ tuyên bố "khớp" nào về mặt hình ảnh.

---

## 2. Số đo mỗi lần render (do `shell_demo` in ra)

```text
loader: 221 layout (bỏ qua 270 entry không có widget)
CPU:    240 frame handle+draw_list: 16.5 ms  ⇒ 68.7 µs/frame (≈ 14.5k FPS, chưa tính GPU)

inventory 0x2B542C79: 35 widget, 252 mục vẽ, 248 quad (thiếu 0), 4 chữ, 7 batch
ranking   0x76CBE8C8: 56 widget,  23 mục vẽ,  20 quad (thiếu 0), 3 chữ, 3 batch
otp_input 0xEDFA442B: 10 widget,  11 mục vẽ,   2 quad (thiếu 0), 9 chữ, 3 batch
```

- `thiếu sprite = 0` ở cả 3 màn hình ⇒ atlas phủ đủ sprite mà dữ liệu tham chiếu.
- FPS trên là **chi phí CPU** (logic + draw list), chưa gồm upload GPU; client gốc đặt
  `PaintFps=100` nên ngưỡng này dư rất nhiều.

---

## 3. Sai lệch/khiếm khuyết đã biết (không giấu)

| # | Hiện tượng | Màn hình | Bằng chứng | Giả thuyết nguyên nhân | Trạng thái |
| :--- | :--- | :--- | :--- | :--- | :--- |
| D1 | Chữ tiếng Việt bị mất dấu thành `?`: "T?ng h?ng", "Thuy?t minh" | `0x76CBE8C8` | ảnh `shell_76CBE8C8.png`; chuỗi trong INI: `$Text=Tổng hạng`, `$Text=<color=green>Thuyết minh<color>` | Nghi `jx2_text::decode_mixed` chọn nhánh TCVN3/GBK cho dòng này và không ánh xạ được `ổ`/`ế` ⇒ thay bằng `?`. **Chưa xác định**, cần đo byte gốc của đúng dòng đó | **Mở** — ghi U29 |
| D2 | Tiêu đề cột chỉ còn 1 ký tự `T` | `0x76CBE8C8` | ảnh trên; `$Text=Tên        Tên        Tên        Tên` | Widget hẹp + `ellipsis` ⇒ cắt còn 1 ký tự; hoặc cột dùng `Max*SpaceLength` mà tầng vẽ chưa chia cột | **Mở** — U30 |
| D3 | Chữ chồng ở hộp thoại OTP (nhãn động nằm trong khung `[Description]`) | `0xEDFA442B` | ảnh `shell_EDFA442B.png`, `RE-FINDINGS` U25 | Dữ liệu đặt nhãn động bên trong khung mô tả; demo vẽ mọi trạng thái cùng lúc | **Đã giải thích**, chờ ảnh gốc |
| D4 | Nút `go`/`exit` từng lệch 3 px | `0x002F184F` | Task-10-06 §6 | `LabelYOffset` bị tính 2 lần | **Đã sửa** (commit `4923809`) |

---

## 4. Những gì **đã** kiểm chứng được (không phải "khớp hình ảnh")

| Hạng mục | Cách kiểm chứng | Kết quả |
| :--- | :--- | :--- |
| Bố cục Dock/Stack/Canvas | 63 layout container, test `layout_engine_tests` + `layout_real_data_tests` | 20 + 4 test xanh |
| Sprite | 2.622 widget có sprite; atlas 2048² | `thiếu sprite = 0` khi render 3 màn hình |
| Nút bấm | 964 `WndButton`, hover/pressed/checked | 10 test + ảnh `button_002F184F_*` |
| Ô nhập | 4/4 `WndEdit` thật | 23 test + ảnh caret |
| Cuộn | 11 `WndScrollBar`; U4 đã chốt | 9 test + ảnh thumb |
| Lưới ô | 18/18 `WndObjectMatrix` dựng hình học | 6 test + ảnh `matrix_2B542C79` |
| Tooltip | 474 `$Tip` | 6 test |
| Script | 64 lệnh → 58 `OpenScreen` | 3 test + test end-to-end `Open("help")` |

---

## 5. Việc cần làm để chuyển "chưa đối soát" → "khớp"

1. Chụp client gốc ở **đúng 3 màn hình** trên (két đồ F4, bảng xếp hạng F3, hộp thoại OTP),
   cùng độ phân giải 1280×720 hoặc 1920×1080, rồi so pixel (script so sánh đã có: đọc PNG +
   đếm pixel lệch).
2. Đo byte gốc của dòng `$Text=Tổng hạng` trong `ui.pak` (offset + hex) để chốt D1.
3. Quay màn hình F4 khi kéo đồ để chốt U2 (ngưỡng kéo/ghost) và U27 (thả vào khe ô).
4. Đo chu kỳ caret (U3) và `WheelDelta` (U4b) bằng video 60 fps.

---

## 6. Kết luận

- **Đã xong:** shell chạy được, 3 màn hình thật render không lỗi, hiệu năng CPU ~69 µs/frame,
  sprite phủ đủ 100% cho 3 màn hình này.
- **Chưa xong:** đối soát **pixel** với client gốc (không có ảnh gốc), và 2 khiếm khuyết chữ
  (D1, D2) cần điều tra thêm.
- **Không tuyên bố "khớp 100%".**
