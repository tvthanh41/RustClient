# Danh Mục Task Chi Tiết — FEAT-08: Bộ Xử Lý Font Chữ, TCVN3/GBK & Định Dạng Text (`jx2-text`)

> [!IMPORTANT]
> **Chiến lược Tiết Kiệm Token:**
> Khi tiếp nhận yêu cầu làm việc trên `FEAT-08`, AI Agent **CHỈ ĐỌC FILE NÀY** để xác định task tiếp theo có trạng thái `[ ]` hoặc `[/]`, sau đó **CHỈ NẠP DUY NHẤT FILE `Task-08-YY.md` TƯƠNG ỨNG**. Tuyệt đối không đọc đồng loạt toàn bộ các file task đã hoàn thành `[x]`.

---

## 0. Kết Quả Nghiên Cứu Sâu (2026-11-06) — Tóm Tắt Bắt Buộc Đọc

Nghiên cứu trực tiếp trên **Client 2021** (`D:\Games\Volam\Client-2021-Offline-Original`) đã **đính chính nhiều giả định sai** trong tài liệu `FEAT-08` cấp cao ban đầu:

| Giả định ban đầu (FEAT-08 feature doc) | Sự thật đã kiểm chứng | Bằng chứng |
| :--- | :--- | :--- |
| Font là TrueType `.ttf` rasterize bằng `ab_glyph` | **Sai.** `data/font.pak` chứa 3 font **bitmap độc quyền `ASF\0`** (16×16, 12×12, 14×14), nén RLE nibble; KHÔNG có `.ttf` trong toàn bộ `data/*.pak`. | `font.pak` SHA-256 `3757442e…98b00`, 3 entry hash `0x0c4a456c`/`0x310f02b4`/`0x32e8e588`; loader `represent3.dll` VA `0x1000c4c0` (`cmpl $0x465341` tại `0x1000c547`), công thức `file_size == 16 + glyph_count*4 + data_size` |
| Thẻ rich-text kiểu `<color=...>…</color>` | **Sai cú pháp đóng.** Thực tế là `<color=Tên>` … `<color>` (thẻ đóng **không** có dấu `/`), ngoài ra còn `<enter>`, `<enter/>`, `<sex>`, `<ActionPoint=…,talk>`, `<URL=…>`, `<border=r,g,b>`, `<item=…>`, `<embedpic=n/>`, `<V>` | Quét toàn bộ `ui.pak` + `settings.pak`: 46 tên màu quan sát (bảng chuẩn 44), ~30 loại thẻ (xem Task-08-03) |
| Bảng màu tên `<color=Tên>` nằm trong `z.exe` bị pack | **Sai.** Bảng màu gốc gồm **44 mục, mỗi mục 11 byte** (`char name[8]` + `u8 r,g,b`) nằm tĩnh trong **`Shiina.dll`** tại VA `0x10102F00`..`0x101030E4` (file offset `0x102300`), 484 byte. So khớp tên bằng **`_stricmp`** (IAT `0x100ff3c8`, call tại `0x100E3196`) ⇒ **không phân biệt hoa/thường**; duyệt tuần tự `add $0xb` đến `0x101030E4`, dừng ở match **đầu tiên** (vì `Earth` xuất hiện 2 lần). | `Shiina.dll` SHA-256 `4ed82238…365d92`; RGB lấy tại `base+8/+9/+10` (`0x100E3222..0x100E323A`). 44 màu đã chép đầy đủ vào Task-08-03 mục 1.3. |
| Bảng TCVN3 hiện có trong `jx2-data` là "chuẩn" | **Sai 69/128 byte, thiếu 26 byte** (mất toàn bộ Ă Â Ê Ô Ơ Ư). Bảng chuẩn nằm trong `Shiina.dll` (libiconv `TCVN5712-1:1993`) tại file offset `0x10ab70` (VA `0x1010b770`). | `Shiina.dll` SHA-256 `4ed82238…365d92`, export `TranscodeTCVNToUtf8` VA `0x100e3e90` → `iconv_open("UTF-8","TCVN")` |
| Text gửi thẳng vào font | Mọi chuỗi hiển thị đi qua lớp `Transcode*ToUtf8` (TCVN/GBK) và lớp "EncodedText" (`TEncodeText`, `TGetEncodedTextLineCount`, …) của `Shiina.dll`/`Engine.dll` | Export table `Shiina.dll` ordinal 366–381 (`TEncodeText`, `TSplitEncodedString`, `TranscodeANSIToUtf8` RVA `0xe3e30`, `TranscodeTCVNToUtf8` RVA `0xe3e90`) |
| Cấu hình font do UI tự định nghĩa | Do `represent3.dll` đăng ký 34 khóa cấu hình: `max_char_size`, `font_texture_size`, `use_managed_texture_for_fonts`, `show_text_border`, `word_wrap`, `text_justification`, `install_fonts`, `clear_text_background`, `english_message`, `single_byte_char_set`, … | Chuỗi khóa VA `0x101174c0..0x101177fc`; giá trị thực tế trong `config.ini` (`word_wrap=1`, `text_justification=0`, `single_byte_char_set=1`, `install_fonts=0`, `clear_text_background=0`) |
| Chỉ có 1 bảng mã | Dữ liệu **trộn 3 bảng mã**: UTF-8 (header ASCII), **GBK** (đường dẫn/tên tài nguyên + bản Trung chưa dịch), **TCVN3** (toàn bộ chữ Việt). `settings.pak`: 115 UTF-8 / 49 GBK / 163 TCVN3 hỗn hợp; `ui.pak` trộn GBK + TCVN3 **trong cùng một file**. | Quét 351 entry `settings.pak`, 491 entry `ui.pak` |
| Ký tự rộng đều 1 ô (monospace) / nửa-ô | **Cả hai đều không dùng để vẽ.** `Shiina.dll` đếm 1–2 đơn vị phục vụ **đếm dòng**, nhưng nếu vẽ theo nửa-ô thì **57 glyph (font 16) / 58 (font 12) bị chồng lấn**. Chọn **`InkFit` = clamp(ink+1, min, cell)** → **0 chồng lấn** trên 193 glyph × 3 font. | mô phỏng ghép glyph thật + đếm overlap (Task-08-05 mục 1.3) |
| Font phủ đủ tiếng Việt | Font có **63 mã blank** giống hệt nhau ở cả 3 cỡ, gồm phần lớn **nguyên âm HOA có dấu** (À Ả Ã Á Ạ È Ệ Ì Ỉ Ĩ Í Ờ Ở Ủ Ũ Ằ Ẳ Ẵ Ề Ể Ễ Ổ Ỗ Ố) + 4 dấu tổ hợp. Dữ liệu thật **có dùng** các mã này ("Thanh Minh Sứ-**Á**m Vân Trang", "Nguyệt **Ả**nh Ma Tôn") ⇒ bản gốc hiển thị **rỗng**. | `offs[i]==0`; `settings.pak[5]`, `[30]`, `ui.pak[189]` |
| Chữ Trung chưa dịch chiếm nhiều | **Chỉ 79 ký tự CJK** trong khóa hiển thị của `ui.pak` (6 dòng), `settings.pak` = **0**; 327.902 ký tự CJK còn lại là đường dẫn/ghi chú cấu hình. | đếm theo khóa `$Text/$Tip/_Comment/Name/Desc/Title` |
| Rich-text chỉ là chuỗi thẻ | **Sai.** `Shiina.dll` còn sinh **encoded text** dạng byte điều khiển: `0x02/0x04`+RGB (màu chữ/nền), `0x03`/`0x05` (1 byte), `0x06`+u16 (pic), `0x0A` = xuống dòng, kèm **4 byte header**; bộ từ vựng thẻ còn có `bclr`, `pic`. | `TEncodeText` (ordinal 367, RVA `0xe4210`), decoder `0x100E2F50`/`0x100E32A0`, `TGetEncodedTextLineCount` (RVA `0xe32e0`) |

**Hệ quả kiến trúc:** `jx2-text` phải là crate **thuần dữ liệu** (bảng mã, parser rich-text, layout, giải mã ASF bitmap font — test 100% offline). Phần GPU (glyph atlas + WGPU pipeline) đặt trong `jx2-render` để tái dùng `GraphicsContext` hiện có, tránh dựng pipeline wgpu thứ hai.

---

## Tổng Quan Lộ Trình 5 Phase (`FEAT-08`) — 9 Task

### Phase 1: Bảng Mã & Chuyển Đổi Văn Bản (`Encoding`)
| Mã Task | Trạng Thái | Tên Task | Tóm Tắt 1 Câu | File Chi Tiết |
| :--- | :---: | :--- | :--- | :--- |
| **Task-08-01** | `[x]` | **Khởi Tạo Crate `jx2-text` & Bảng Mã TCVN3 Chuẩn 128 Byte** | Dựng crate, nhúng bảng TCVN→Unicode trích từ `Shiina.dll` (`0x10ab70`), API chuyển đổi 2 chiều, thay thế bảng sai trong `jx2-data::encoding` (69 lệch/26 thiếu). **Hoàn thành 2026-11-07: 13 test + workspace PASS.** | [`Task-08-01.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-08/Task-08-01.md) |
| **Task-08-02** | `[x]` | **Nhận Diện Bảng Mã, GBK (CP936) & Giải Mã Chuỗi Hỗn Hợp** | `encoding_rs` cho GBK, heuristic **hình dạng cụm Hán** phân biệt GBK/TCVN3, `decode_mixed` theo dòng, tích hợp `jx2_data::decode_text`. **Hoàn thành 2026-11-07: 12 test + chốt phân loại 115/68/168 (settings) & 7/42/424 (ui).** | [`Task-08-02.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-08/Task-08-02.md) |

### Phase 2: Phân Tích Rich-Text
| Mã Task | Trạng Thái | Tên Task | Tóm Tắt 1 Câu | File Chi Tiết |
| :--- | :---: | :--- | :--- | :--- |
| **Task-08-03** | `[x]` | **Bộ Phân Tích Thẻ Rich-Text, Bảng 44 Màu & Encoded Text** | Tokenizer/parser cho `<color>`, `<enter>`, `<sex>`, `<ActionPoint>`, `<URL>`, `<border>`, `<item>`, `<embedpic>`, `<bclr>`, `<pic>`, key hint; **bảng 44 màu RGB chính xác** (khớp `_stricmp`); giải mã **encoded text**. **Hoàn thành 2026-11-07: 14 test + 824 entry thật, 0 panic.** | [`Task-08-03.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-08/Task-08-03.md) |

### Phase 3: Font Bitmap ASF & Dàn Trang
| Mã Task | Trạng Thái | Tên Task | Tóm Tắt 1 Câu | File Chi Tiết |
| :--- | :---: | :--- | :--- | :--- |
| **Task-08-04** | `[x]` | **Giải Mã Font Bitmap `ASF\0` & RLE Nibble (3 Font 12/14/16)** | Parser `ASF` (header 16B, bảng offset `u32`, độ dài glyph = **next-nonzero − offset**, RLE nibble 2 mức mực 8/14), **63 mã blank** + 3 chính sách thay thế, `FontSet` chọn font theo cỡ; golden test ASCII cho `A B a g ?`. **Hoàn thành 2026-11-07: 10 test, 1.158 glyph giải mã đúng khung.** | [`Task-08-04.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-08/Task-08-04.md) |
| **Task-08-05** | `[x]` | **Đo Lường, Ngắt Dòng, Căn Lề & Xếp Dòng Văn Bản** | `AdvanceMode` (mặc định **InkFit**: `clamp(ink+1, min, cell)`, space = `cell*0.4`, blank = advance chữ gốc), `AsfMeasurer`, `line_height = cell_height + RowSpace`, `HAlign`/`VAlign`, `word_wrap`, ngắt CJK, `<enter>`, ellipsis `"..."`. **Hoàn thành 2026-11-07: 15 test, 0 chồng lấn trên 3 font.** | [`Task-08-05.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-08/Task-08-05.md) |

### Phase 4: GPU Glyph Atlas & Renderer
| Mã Task | Trạng Thái | Tên Task | Tóm Tắt 1 Câu | File Chi Tiết |
| :--- | :---: | :--- | :--- | :--- |
| **Task-08-06** | `[x]` | **Glyph Atlas R8 + WGPU Text Pipeline + `text_demo`** | Atlas `R8Unorm` 1024×1024 (1.158 slot, shelf packing), pipeline alpha-blend + tint theo span, nền `<bclr>`, viền `<border>`, gạch chân URL, `TextRenderer` một draw call/khối; `text_demo` headless ghi PNG + cửa sổ tương tác. **Hoàn thành 2026-11-07: 8 test, ảnh demo xác nhận.** | [`Task-08-06.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-08/Task-08-06.md) |
| **Task-08-07** | `[x]` | **Ví Dụ `text_demo` 5 Trang & Đối Soát Trực Quan** | 5 trang: bảng chữ TCVN3, chuỗi thật `ui.pak`, mọi thẻ rich-text, gallery layout, 44 màu; `--export` xuất PNG; phím `1..5`/`F12`/`ESC`; báo cáo đối soát 4 điểm. **Hoàn thành 2026-11-07: 5 ảnh PNG, chờ người dùng xác nhận (AC-6).** | [`Task-08-07.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-08/Task-08-07.md) · [`report`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-08/Task-08-07-report.md) |

### Phase 5: Dự Phòng CJK & Tương Thích
| Mã Task | Trạng Thái | Tên Task | Tóm Tắt 1 Câu | File Chi Tiết |
| :--- | :---: | :--- | :--- | :--- |
| **Task-08-08** | `[x]` | **CJK: Phương Án D+ (0 dependency) + Cổng Cắm `FallbackFont`** | `CompositeFont` + `NoFallbackFont`: CJK **trống** nhưng `advance = cell`, `FontReport` đếm/mẫu + log 1 dòng; cổng cắm `FallbackFont` chứng minh bằng fake impl; **không đổi `Cargo.toml`**. **Hoàn thành 2026-11-07: 7 test.** | [`Task-08-08.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-08/Task-08-08.md) |
| **Task-08-09** | `[x]` | **Hiển Thị Thẻ Phím (`<F3>`, `<F5>`, `<PageUp>`) Dạng "Key Cap"** | `KeyHint` span giữ nhãn làm text để layout cấp advance; renderer vẽ **1 nền + 4 viền** quanh cụm nhãn (padding 2 px); `KeyHintStyle` cấu hình được. **Hoàn thành 2026-11-07: 2 test mới, demo trang 3 hiển thị `[F3]`/`[F5]`.** | [`Task-08-09.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-08/Task-08-09.md) |

### Phase 6: Parity (`R-16A`)
| Task ID | Status | Title | Complexity | Depends on | Task Document |
| :--- | :---: | :--- | :---: | :--- | :--- |
| **Task-08-10-01** | `[x]` | **Load `FONT_HASHES` Through `jx2_vfs::Vfs` and Wire Runtime Font Loading** (`Origin: R-16A`) | Medium | None | [`Task-08-10-01.md`](./Task-08-10-01.md) |
| **Task-08-10-02** | `[ ]` | **Add `InlinePicMetrics` and `LaidOutInlinePic` Layout Reservations for `SpanKind::EmbeddedPic`** (`Origin: R-16A`) | Medium | None | [`Task-08-10-02.md`](./Task-08-10-02.md) |
| **Task-08-10-03** | `[ ]` | **Add `CharSetMode::{Tcvn3, Gbk}` Encoded-Text Decoding and Backwards-Compatible Color/Background Stacks** (`Origin: R-16A`) | Medium | Task-08-10-02 | [`Task-08-10-03.md`](./Task-08-10-03.md) |
| **Task-08-10-04** | `[ ]` | **Add `FallbackFont::glyph_at_height`, `SystemFallbackFont` (`ab_glyph`), and `FontSet::composite_with_fallback`** (`Origin: R-16A`) | Medium | Task-08-10-01, Task-08-10-03 | [`Task-08-10-04.md`](./Task-08-10-04.md) |
| **Task-08-10-05** | `[ ]` | **Add Dynamic Unicode Fallback Glyph Caching in `GlyphAtlas` and `TextRenderer`** (`Origin: R-16A`) | Medium | Task-08-10-04 | [`Task-08-10-05.md`](./Task-08-10-05.md) |

- **Aggregate Counts (2026-12-17):** Total: 14 | Completed: 10 | In Progress: 0 | Planned: 4

---

## Thứ Tự Thực Thi & Phụ Thuộc

```mermaid
flowchart LR
    T1["08-01<br/>TCVN3 table"] --> T2["08-02<br/>GBK + mixed"]
    T1 --> T4["08-04<br/>ASF font"]
    T2 --> T3["08-03<br/>Rich-text"]
    T4 --> T5["08-05<br/>Layout"]
    T3 --> T5
    T5 --> T6["08-06<br/>WGPU atlas"]
    T6 --> T7["08-07<br/>Demo + đối soát"]
    T2 --> T8["08-08<br/>CJK fallback"]
    T5 --> T8
```

- **Bắt buộc:** `Task-08-01` trước tất cả (mọi task sau dùng bảng mã).
- `Task-08-04` có thể làm song song `Task-08-02` (độc lập hoàn toàn).
- `Task-08-07` là **cửa nghiệm thu trực quan** của tính năng; 5 ảnh đã xuất trong `docs/assets/FEAT-08/`, đang chờ người dùng xác nhận (AC-6).
### Đối Chứng Bằng Ghidra (2026-11-07)

- Ghidra **12.1.4** đã hoạt động (`GHIDRA_INSTALL_DIR=C:\Ghidra\ghidra_12.1.4_PUBLIC`, JDK 21+).
- Đã decompile `Shiina.dll` (10.710 hàm) và **dứt điểm 3 câu hỏi treo**:
  bộ thẻ thật sự chỉ có 4 (`enter/color/bclr/pic`, thẻ lạ in nguyên văn);
  ngắt dòng theo **đơn vị 1/2** (ASCII=1, byte ≥ 0x80=2) + luật dấu câu `! ) , : ; > ?`;
  cắt dòng bằng `".."`; `HalfCell` đúng là mô hình gốc.
- Chi tiết + địa chỉ hàm/bảng: [`GHIDRA-FINDINGS.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-08/GHIDRA-FINDINGS.md).
- Mã đã cập nhật theo kết luận: `UnknownTagPolicy` (mặc định `Literal`), `WrapMode::KingsoftUnits`,
  luật dấu câu, `ELLIPSIS_TEXT = ".."`.

---

## Ước Lượng Thời Lượng

| Phase | Task | Giờ |
| :--- | :--- | ---: |
| 1 | 08-01 (3.5h) + 08-02 (3.0h) | 6.5 |
| 2 | 08-03 (4.0h) | 4.0 |
| 3 | 08-04 (4.0h) + 08-05 (3.5h) | 7.5 |
| 4 | 08-06 (4.0h) + 08-07 (2.5h) | 6.5 |
| 5 | 08-08 (3.0h) | 3.0 |
| **Tổng** | **9 task** | **~28.5h (≈ 6 session)** |

> **Ghi chú lệch ước lượng:** Tài liệu `FEAT-08` cấp cao ước lượng 3 session/15h. Nghiên cứu sâu cho thấy khối lượng thực tế lớn hơn do: (1) font là định dạng bitmap độc quyền `ASF` phải dịch ngược từ đầu, (2) dữ liệu trộn 3 bảng mã, (3) bộ tag rich-text thực tế gồm ~30 loại thẻ (không phải 3), (4) nhánh CJK chưa dịch chưa từng được tính. Đề xuất giữ 9 task (bổ sung `Task-08-09` key hint), chia 6 session.

---

## Quyết Định Đã Chốt (2026-11-06) & Điểm Cần Review Lần Cuối

1. ✅ **Kiến trúc GPU:** đồng ý đặt phần GPU trong `jx2-render/src/text/`; `jx2-text` thuần dữ liệu (test offline 100%).
2. ✅ **Bảng màu:** đã giải quyết triệt để — **44 màu RGB ground-truth** từ `Shiina.dll` (VA `0x10102F00`..`0x101030E4`), so khớp `_stricmp` gọi tại `0x100E3196` (IAT `0x100ff3c8`), RGB đọc tại `base+8/+9/+10` (`0x100E3222..0x100E323A`). Đã chép đủ vào Task-08-03 mục 1.3.
3. ✅ **CJK:** chọn **D+ (0 dependency)** — chữ Trung thiếu glyph hiện **trống** nhưng vẫn chiếm `advance = cell`; có trait `FallbackFont` để nâng cấp sau. Không đổi `Cargo.toml`, không ảnh hưởng server. (79 ký tự CJK hiển thị trong `ui.pak`.)
4. ✅ **Blank glyph (nguyên âm HOA có dấu):** `MissingGlyphPolicy::Blank` — **giống bản gốc** (hiện trống, vẫn cộng advance theo chữ gốc không dấu).
5. ✅ **Advance:** chọn **`AdvanceMode::InkFit`** (proportional `ink+1`) thay vì half-cell, vì:
   - Half-cell **chồng lấn 57 glyph** (font 16) / 58 glyph (font 12) trên chính glyph thật;
   - InkFit **0 chồng lấn** trên 193 glyph × 3 font; chữ Việt không còn bị giãn 16 px;
   - chỉ sửa client: **không đổi byte giao thức**, chữ hẹp hơn 5–6 % nên không tràn khung UI cố định;
   - vẫn giữ `HalfCell`/`Cell` làm chế độ so sánh A/B (đổi bằng 1 dòng cấu hình).
6. ⏳ **Cần review lần cuối:** danh sách 9 task + các thay đổi tài liệu. Sau khi duyệt, tôi tạo branch `feat/FEAT-08-font-and-rich-text`, triển khai **Task-08-01** (bảng TCVN3 chuẩn) rồi **dừng lại báo cáo** trước khi sang task kế tiếp.
