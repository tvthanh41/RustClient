# Báo Cáo Đối Soát Trực Quan — Task-08-07

- **Ngày:** 2026-11-07
- **Phạm vi:** FEAT-08 (font `ASF`, bảng mã TCVN3/GBK, rich-text, layout, GPU text)
- **Công cụ:** `cargo run -p jx2-render --example text_demo -- --export`
- **Ảnh xuất:** `target/text_demo/page_1..5_*.png` (bản lưu trong repo: `docs/assets/FEAT-08/`)

> Đây là báo cáo **đối soát nội bộ** dựa trên số đo và ảnh render từ dữ liệu client thật.
> Việc so sánh với **ảnh chụp màn hình client gốc** cần người dùng cung cấp ảnh ở các màn hình
> tương ứng (xem mục 5 — câu hỏi cần xác nhận).

---

## 1. Độ rộng / khoảng cách chữ (`AdvanceMode`)

Đo trên font 16×16, dữ liệu thật:

| Chuỗi | `HalfCell` | `InkFit` | Ghi chú |
| :--- | ---: | ---: | :--- |
| `"ệ"` | 16 px | **9 px** | dấu tiếng Việt không bị giãn |
| `"AB"` | 16 px | **21 px** | |
| `"Võ Lâm 2"` | 80 px | **71 px** | |
| `"Hoàn thành chuỗi nhiệm vụ"` | 240 px | **228 px** | |

- **Chồng lấn glyph:** `InkFit` = **0** trên cả 3 font; `HalfCell` = **58 (12px) / 41 (14px) / 57 (16px)**.
- **Kết luận:** giữ `InkFit` làm mặc định (an toàn, không đè chữ, chữ Việt không bị giãn).
  `HalfCell` vẫn cấu hình được để so sánh A/B nếu người dùng thấy bản gốc giãn hơn.
- **Cần xác nhận:** ảnh chụp UI gốc (khung nhiệm vụ/hành trang) để so khoảng cách thực tế.

## 2. Màu sắc (44 màu Kingsoft)

- Bảng 44 màu trích từ `Shiina.dll` khớp **từng byte** (test `ac3_palette_matches_kingsoft_table`).
- Trang 5 của demo vẽ cả 44 tên màu + mã hex để đối chiếu bằng mắt.
- Dữ liệu thật dùng nhiều nhất: `Gold` (11.115 lần), `White` (7.757), `yellow` (7.055), `Blue1` (3.078).
- Các typo trong dữ liệu (`Glod` 8, `yelow` 5, `grey` 1) **không có trong bảng** → parser giữ màu
  hiện tại + cảnh báo `UnknownColor`, an toàn với dữ liệu gốc.

## 3. Viền chữ (`BorderColor` / `<border>`)

- Cài đặt: **ring 1 px** (8 hướng) tính sẵn trong atlas — chỉ tô pixel *ngoài* nét chữ.
- Demo: dòng `<border=255,255,0>chữ có viền vàng</border>` (trang 3) và `Ta là màu viền` (trang 2).
- Quan sát: ở cỡ 12–14 px, nét chữ dày ~2 px nên viền 1 px **hòa vào nhau** giữa các ký tự liền kề,
  trông giống "highlight" hơn là đường viền mảnh. Đây là giới hạn của font bitmap 14 px, không phải lỗi UV.
- **Phương án nếu người dùng muốn:** thêm `BorderMode::Shadow` (bóng lệch 1 px) hoặc giảm alpha viền;
  hiện chưa đổi mặc định vì chưa có ảnh gốc để so.

## 4. Cỡ font & 63 mã blank

- `Font=12/14/16` khớp chính xác 3 font `ASF`; `Font=13 → 12`, `Font=15 → 14` (tie → cỡ nhỏ hơn).
- **63 mã blank** mỗi trang 256 glyph (nguyên âm HOA có dấu + dấu tổ hợp) — font gốc **không có glyph**.
  Demo trang 1 hiển thị đúng như bản gốc: **rỗng**, không phải ô vuông.
- `MissingGlyphPolicy::BaseLetter` (Á → A) đã cài đặt và test, sẵn sàng bật nếu người dùng thấy bản gốc
  thay thế bằng chữ không dấu.

## 5. Câu hỏi cần người dùng xác nhận

1. Khoảng cách chữ trong ảnh demo (trang 1–2) so với client gốc: **giống / hẹp hơn / rộng hơn**?
   Nếu cần giống bản gốc tuyệt đối, có thể đổi mặc định sang `HalfCell` (1 dòng cấu hình).
2. Viền chữ: giữ **outline 1 px** hiện tại, hay chuyển sang **bóng lệch 1 px** (mảnh, ít bị dính)?
3. Nguyên âm HOA có dấu (Á, Ả, Ở…) trong game gốc: hiển thị **rỗng** hay **thay bằng chữ không dấu**?
4. Có thể cung cấp 1–2 ảnh chụp màn hình client gốc (khung nhiệm vụ + hành trang) để đối chiếu chính xác?

---

## 6. Ảnh render (dữ liệu thật)

| Trang | Nội dung | Ảnh |
| :--- | :--- | :--- |
| 1 | Bảng chữ TCVN3 × 3 cỡ | [`page_1_alphabet.png`](file:///d:/Games/Volam/RustClient/docs/assets/FEAT-08/page_1_alphabet.png) |
| 2 | Chuỗi thật `ui.pak[112]` | [`page_2_real_strings.png`](file:///d:/Games/Volam/RustClient/docs/assets/FEAT-08/page_2_real_strings.png) |
| 3 | Mọi loại thẻ rich-text | [`page_3_tags.png`](file:///d:/Games/Volam/RustClient/docs/assets/FEAT-08/page_3_tags.png) |
| 4 | Layout: căn lề / RowSpace / ellipsis | [`page_4_layout.png`](file:///d:/Games/Volam/RustClient/docs/assets/FEAT-08/page_4_layout.png) |
| 5 | 44 màu chuẩn | [`page_5_palette.png`](file:///d:/Games/Volam/RustClient/docs/assets/FEAT-08/page_5_palette.png) |

## 7. Kết luận kỹ thuật

- Toàn bộ pipeline FEAT-08 chạy đúng trên **dữ liệu thật**: TCVN3 + GBK, rich-text, layout, GPU.
- Không phát hiện lỗi hiển thị dấu tiếng Việt ở 3 cỡ font.
- Hai điểm còn phụ thuộc quyết định người dùng: `AdvanceMode` mặc định và kiểu viền chữ.
