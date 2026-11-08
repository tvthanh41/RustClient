# Báo Cáo Đối Soát Hình Ảnh — FEAT-10 (DawnUI)

> **Ngày:** 2026-11-08 · **Branch:** `feat/FEAT-10-widget-framework` · **Task:** Task-10-10 (AC-3, AC-7)
>
> **Nguyên tắc:** chỉ ghi "khớp" khi có **ảnh gốc cùng màn hình** để so. Màn hình chưa có ảnh
> gốc ⇒ ghi **"chưa đối soát được"** kèm lý do. Không dùng chữ "khớp 100%".

---

## 1. Ảnh render của shell (3 màn hình thật)

| Màn hình | Hash | Ảnh render | Nguồn đối chứng | Kết luận |
| :--- | :--- | :--- | :--- | :--- |
| **Gộp 3 màn hình (z-order)** | 3 hash dưới | [`shell_multi.png`](../../assets/FEAT-10/shell_multi.png) | **Không có ảnh gốc** | **Chưa đối soát được** (dùng để chứng minh render đa tầng hoạt động) |
| Két đồ (kho thương hội) | `0x2B542C79` | [`shell_2B542C79.png`](../../assets/FEAT-10/shell_2B542C79.png) | **Không có ảnh gốc** | **Chưa đối soát được** |
| Bảng xếp hạng | `0x76CBE8C8` | [`shell_76CBE8C8.png`](../../assets/FEAT-10/shell_76CBE8C8.png) | **Không có ảnh gốc** | **Chưa đối soát được** + có lỗi đã biết (§3) |
| Hộp thoại nhập OTP | `0xEDFA442B` | [`shell_EDFA442B.png`](../../assets/FEAT-10/shell_EDFA442B.png) | **Không có ảnh gốc** | **Chưa đối soát được** + có lỗi đã biết (§3) |
| Màn hình tiêu đề (client gốc) | — | [`orig_client_title_screen_2560x1440.png`](../../assets/FEAT-10/orig_client_title_screen_2560x1440.png) | Ảnh chụp client gốc | Chỉ dùng tham chiếu phong cách, **không** phải layout trong `ui.pak` |

**Kết luận tổng quát:** trong 3 màn hình nghiệm thu, **0** màn hình có ảnh gốc cùng góc để so
pixel. Vì vậy báo cáo này **không** đưa ra bất kỳ tuyên bố "khớp" nào về mặt hình ảnh.

---

## 2. Số đo mỗi lần render (do `shell_demo` in ra)

> **Cập nhật 2026-11-08 (sau Task-10-12):** số liệu dưới đây là lần đo **đúng** gần nhất. Thay đổi so với
> Task-10-11: nhãn `Sàng lọc-->` của `[btnFilterWnd]` xuất hiện (inventory 4→5 chữ), khối `SOLID` của
> thanh cuộn được thay bằng sprite nút thumb thật (ranking 20→19 quad), `+8 µs/frame` cho
> `resolve_natural_sizes`/dời thumb/đo tooltip. Số cũ hơn (68.7 µs/frame, 248 quad inventory, 2 quad OTP)
> đo khi shell chỉ xử lý **một** màn hình và bỏ sót widget ảnh `Width=0/Height=0`; xem `Task-10-11.md` §7.3.

```text
loader: 221 layout (bỏ qua 270 entry không có widget)
CPU:    240 frame handle+tick+draw_list (3 màn hình): 103.8 ms ⇒ 432.7 µs/frame (≈ 2 311 FPS, chưa tính GPU)

multi (3 màn hình): 299 mục vẽ, 282 quad (thiếu 0), 17 chữ, 12 batch
inventory 0x2B542C79: 35 widget, 267 mục vẽ, 262 quad (thiếu 0), 5 chữ, 9 batch
ranking   0x76CBE8C8: 56 widget,  22 mục vẽ,  19 quad (thiếu 0), 3 chữ, 3 batch
otp_input 0xEDFA442B: 10 widget,  10 mục vẽ,   1 quad (thiếu 0), 9 chữ, 2 batch
```

- `thiếu sprite = 0` ở cả 3 màn hình và ở ảnh gộp ⇒ atlas phủ đủ sprite mà dữ liệu tham chiếu.
- FPS trên là **chi phí CPU** (logic + tick + draw list 3 màn hình), chưa gồm upload GPU; client gốc đặt
  `PaintFps=100` nên ngưỡng này dư rất nhiều.

---

## 3. Sai lệch/khiếm khuyết đã biết (không giấu)

| # | Hiện tượng | Màn hình | Bằng chứng | Giả thuyết nguyên nhân | Trạng thái |
| :--- | :--- | :--- | :--- | :--- | :--- |
| D1 | ~~Chữ tiếng Việt bị mất dấu thành `?`~~ — **ĐÍNH CHÍNH 2026-11-08: KHÔNG PHẢI LỖI** | `0x76CBE8C8` | Ảnh phóng to 5× (`rank_text_zoom.png`) cho thấy rõ **`Tổng`** và **`Thuyết minh`** đúng dấu; ký tự `ổ`/`ế` ở font bitmap 6 px trông giống `?` khi xem ở tỉ lệ 1:1 | Tôi đọc sai glyph nhỏ, kết luận vội | **Đã rút** — U29 chuyển thành "không phải lỗi" |
| D2 | ~~Tiêu đề cột chỉ còn 1 glyph `T`~~ — **ĐÃ SỬA 2026-11-08** | `0x76CBE8C8` | Trước: `T` (1 glyph/cột). Sau: [`ranking_headers_after_fix.png`](../../assets/FEAT-10/ranking_headers_after_fix.png) hiện đủ **`Tên  Tên  Tên  Tên`** | **Đã tìm ra nguyên nhân** (xem §8) | **Đã sửa** — U30 chuyển "resolved" |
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
| Cuộn | 11 `WndScrollBar`; U4 đã chốt; **9 thanh có nút thumb thật** | 11 test + ảnh thumb (neo đúng theo `ScrollModel`) |
| Lưới ô | 18/18 `WndObjectMatrix` dựng hình học | 6 test + ảnh `matrix_2B542C79` |
| Tooltip | 781 section khai báo `$Tip=` (726 không rỗng; **252 ngoài họ button**) | 10 test, gồm `every_tip_property_is_readable_for_any_class` + đo hộp bằng `TextMetrics` |
| Script | 64 lệnh → 58 `OpenScreen` | 3 test + test end-to-end `Open("help")` |

---

## 5. Việc cần làm để chuyển "chưa đối soát" → "khớp"

1. Chụp client gốc ở **đúng 3 màn hình** trên (két đồ F4, bảng xếp hạng F3, hộp thoại OTP),
   cùng độ phân giải 1280×720 hoặc 1920×1080, rồi so pixel (script so sánh đã có: đọc PNG +
   đếm pixel lệch).
2. Chụp lại ảnh gốc để chốt D2 (tiêu đề cột).
3. Quay màn hình F4 khi kéo đồ để chốt U2 (ngưỡng kéo/ghost) và U27 (thả vào khe ô).
4. Đo chu kỳ caret (U3) và `WheelDelta` (U4b) bằng video 60 fps.

---

## 6. Kết luận

- **Đã xong:** shell chạy được, 3 màn hình thật render không lỗi, hiệu năng CPU ~69 µs/frame,
  sprite phủ đủ 100% cho 3 màn hình này.
- **Chưa xong:** đối soát **pixel** với client gốc (không có ảnh gốc), và 2 khiếm khuyết chữ
  (D2) cần điều tra thêm; D1 đã được rút.
- **Không tuyên bố "khớp 100%".**

---

## 7. Đính chính (2026-11-08, sau phản hồi của User)

- **D1 rút lại:** User chỉ ra ảnh `shell_76CBE8C8.png` hiển thị **đúng** "Tổng hạng" và "Thuyết minh".
  Tôi đã phóng to vùng chữ **5×** và xác nhận: các glyph `ổ`, `ế`, `ạ` đều có dấu đầy đủ. Ở tỉ lệ 1:1
  trên font bitmap ~6 px, `ổ` trông giống `?` nên tôi kết luận sai. **Không có lỗi giải mã.**
  Bài học: khi nghi ngờ mất dấu phải **zoom đủ lớn** trước khi kết luận (đã ghi vào U29 → "không phải lỗi").
- **D2 giữ nguyên, mô tả chặt hơn:** phóng to **10×** cho thấy mỗi tiêu đề cột chỉ có đúng **1 glyph `T`**
  (không phải "Tên" bị nhoè). Đây là sai lệch thật cần đối chứng ảnh gốc hoặc kiểm tra `ellipsis`/chia cột.

---

## 8. Điều tra D2 **không cần ảnh gốc** (theo yêu cầu User, 2026-11-08)

### 8.1. Đo hình học (kết luận: khung **đủ rộng**, không phải ellipsis)

| Thông số | Giá trị | Nguồn |
| :--- | :--- | :--- |
| Widget | `[txtRankColumn]`, `WndText` | RE dump `0439...`/`76cbe8c8` |
| Khung | `Left=135, Top=64, Width=360, Height=22`, font 12 | INI gốc |
| Chuỗi | `$Text=Tên` + 8 space × 4 cụm | INI gốc |
| Bề rộng đo được (font ASF 12, InkFit) | **200 px** (36 glyph) | `layout()` trong probe |
| Kết luận | 200 < 360 ⇒ **không hề bị cắt**, lỗi ở tầng **giải mã chữ** | |

### 8.2. Byte gốc (bằng chứng quyết định)

```text
@1646: 54 AA 6E 20 20 20 20 20 20 20 20 54 AA 6E ...
       T  ê  n  ␠␠␠␠␠␠␠␠  T  ê  n
       (TCVN3 đơn byte: 0xAA = 'ê')
```

- `54 AA 6E` **không phải UTF-8 hợp lệ** ⇒ `decode_line` rơi xuống nhánh GBK.
- GBK đọc cặp `AA 6E` thành **một** ký tự CJK `猲` (U+7332) và **ăn mất chữ `n`** ⇒ `T` + `猲`.
- `looks_like_gbk_text("T猲  T猲  T猲  T猲")`: `cjk = 4`, `non_space = 8` ⇒ `cjk*2 >= non_space` (4·2 = 8 ≥ 8) ⇒ **nhận nhầm là tiếng Trung**.
- Font ASF 12 không có glyph U+7332 ⇒ chỉ còn `T` được vẽ. **Đó chính là "1 glyph T".**

### 8.3. Sửa

`crates/jx2-text/src/encoding/detect.rs` — `looks_like_gbk_text`:

```rust
// trước: if s.cjk * 2 >= s.non_space { return true; }
if s.cjk * 2 >= s.non_space && (s.max_run >= 2 || s.latin == 0) { return true; }
```

- CJK **lẻ loi** cạnh chữ Latin ⇒ **không** phải tiếng Trung ⇒ rơi xuống TCVN3 ⇒ `Tên` đúng.
- Tiếng Trung thật vẫn giữ: `失去连接` (run 4), `取消` (run 2), `是` (không có Latin).

### 8.4. Kiểm chứng

| Kiểm tra | Kết quả |
| :--- | :--- |
| 3 unit test mới trong `detect.rs` | pass |
| Toàn bộ test `jx2-text` | pass (0 failed) |
| Text trong cây widget | `"Tên        Tên        Tên        Tên"` (36 ký tự), rộng 200 px |
| Ảnh sau sửa | [`ranking_headers_after_fix.png`](../../assets/FEAT-10/ranking_headers_after_fix.png) — đọc rõ `Tên` |

> **Lưu ý trung thực:** đây là sửa **heuristic giải mã**, ảnh hưởng mọi chuỗi TCVN3 có cụm `T` + ký tự cao
> (ví dụ `Tên`, `Tổng`). Đã chạy lại toàn bộ test của `jx2-text` và `jx2-ui` để kiểm tra hồi quy.

---

## 9. Cập nhật sau Task-10-11 (2026-11-08) — những gì báo cáo này từng **bỏ sót**

Báo cáo §1–§8 được viết khi shell chỉ vẽ **một** màn hình và **chưa nối** nhiều capability đã code.
Task-10-11 phát hiện 8 bug + 2 bug phát sinh. Các tuyên bố cũ cần đọc kèm đính chính sau:

| Tuyên bố cũ | Thực tế trước Task-10-11 | Nay |
| :--- | :--- | :--- |
| §4 "Tooltip: 474 `$Tip` — 6 test" | `TooltipManager` có tính delay nhưng **chưa từng vẽ hộp**; `place_tooltip` chỉ được test/example gọi | Đã vẽ trong `DawnUiShell::draw_list_with` + test `edit_overlay_and_tooltip_render_in_shell_draw_list` |
| §4 "Ô nhập: 23 test + ảnh caret" | Caret/vùng chọn chưa được vẽ trong shell (chỉ example `edit_demo`) | Đã vẽ overlay theo từng màn hình + test trên draw list |
| §2 "68.7 µs/frame" | Chỉ xử lý **1** màn hình, không `tick` | 417 µs/frame cho **3** màn hình + `tick` (vẫn ≪ 16 ms) |
| "Modal chặn input" | Đúng **do may mắn**: shell chỉ xử lý màn hình trên cùng nên không có gì để chặn | Rào chắn thật theo mốc modal + test 2 chiều |
| "Sprite thiếu = 0" | Đúng, nhưng `Strentch`/offset `.spr`/`Jigsaw2 Segment`/`Width=0` **chưa được xử lý** | `quad_destination` + `src` cho `Jigsaw2` + offset trong `AtlasEntry` |
| "SmartEsc 3 lần đóng 3 màn hình" | `stack` đúng nhưng `screens` bị xoá **màn hình đáy** (trùng `WidgetId(0,0)`) | Bỏ `ScreenStack`, một nguồn sự thật duy nhất |

Chi tiết nguyên nhân gốc từng lỗi + bảng nối dây: [`Task-10-11.md`](Task-10-11.md) §6–§7.
Quy trình chống tái phát: [`docs/ENGINEERING_QUALITY_GATE.md`](../../ENGINEERING_QUALITY_GATE.md).
