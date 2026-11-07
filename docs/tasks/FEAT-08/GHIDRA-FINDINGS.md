# Đối Chứng Mã Máy Bằng Ghidra — FEAT-08 (2026-11-07)

- **Công cụ:** Ghidra **12.1.4** (REA bridge), JDK 25, `analyzeHeadless` (Windows x64)
- **Mục tiêu:** `Shiina.dll` SHA-256 `4ed822383bcaf499f9daa996e7a16720d8702374e8665488179670d4e3365d92`
- **Image base:** `0x10000000`; `.text` `0x10001000`–`0x100FF000`; 10.710 hàm
- **Mục đích:** dứt điểm 3 câu hỏi còn treo của FEAT-08 bằng **mã máy**, không suy luận.

---

## 0. Kết luận nhanh (TL;DR)

| # | Câu hỏi | Kết luận từ mã máy | Ảnh hưởng FEAT-08 |
| :--- | :--- | :--- | :--- |
| a | `<F3>`, `<sex>`, `<ActionPoint>`… được xử lý thế nào? | `Shiina.dll` chỉ hiểu **đúng 4 thẻ**: `enter`, `color`, `bclr`, `pic`. Mọi `<...>` khác bị in **nguyên văn** (chỉ ghi `'<'` rồi tiếp tục) | Đổi mặc định parser sang `UnknownTagPolicy::Literal`; các thẻ ngữ nghĩa mở rộng (`ActionPoint`, `URL`, `border`, `item`, `embedpic`, `sex`, key hint) là **lớp mở rộng của chúng ta**, ghi rõ trong doc |
| b | Quy tắc ngắt dòng gốc? | Ngắt theo **đơn vị**: ASCII = 1, byte ≥ 0x80 = 2 (1 đơn vị = `font_size/2` px); không để `! ) , : ; > ?` đứng đầu dòng; cắt dòng thêm **`..`** (2 dấu chấm) | Thêm `WrapMode::KingsoftUnits`, luật dấu câu, `ELLIPSIS_TEXT = ".."` |
| c | Bản gốc dùng advance nào? | `FUN_100e2d80`: **1 nếu byte < 0x80, 2 nếu ≥ 0x80** — mô hình **nửa ô cho ASCII, full ô cho byte cao** ⇒ `HalfCell` chính là mô hình gốc; ảnh nội tuyến = `2*width/font_size` đơn vị | Xác nhận `HalfCell` = mô hình gốc; `InkFit` vẫn là mặc định **có chủ ý** (tránh 57 glyph chồng lấn của font bitmap `ASF`) |

---

## 1. (a) Bộ thẻ thật sự của `Shiina.dll` — chỉ có 4

### 1.1. Bảng thẻ tại `0x10102ED0` (48 byte, mỗi entry 12 byte)

`read_bytes(0x10102ED0, 48)`:

| Offset | Name (8 byte) | `u16` len | `u16` control | Ý nghĩa |
| :--- | :--- | ---: | ---: | :--- |
| `0x10102ED0` | `enter\0\0\0` | 5 | `0x000A` | xuống dòng (LF) |
| `0x10102EDC` | `color\0\0\0` | 5 | `0x0002` | đổi màu chữ |
| `0x10102EE8` | `bclr\0\0\0\0` | 4 | `0x0004` | đổi màu nền |
| `0x10102EF4` | `pic\0\0\0\0\0` | 3 | `0x0006` | ảnh nội tuyến |

Bảng **kết thúc đúng tại `0x10102F00`** — nơi bắt đầu bảng 44 màu. Không có entry thứ 5.

### 1.2. Hàm phân tích thẻ `FUN_100e4080` (được `TEncodeText` gọi khi gặp `<`)

Pseudocode rút gọn:

```c
// quét tên thẻ tối đa 7 ký tự, dừng ở '>' hoặc '='
// so với bảng 4 entry (mỗi entry 12 byte) từ "enter" đến 0x10102F00
// nếu khớp:
//   nếu ký tự kế là '>'  -> gọi handler FUN_100e30e0(), trả 1
//   ngược lại (có '=')   -> quét đến '>' rồi gọi handler, trả 1
// nếu KHÔNG khớp (hết bảng):
LAB_100e40b7:
    *(out + *out_len) = '<';      // ghi nguyên ký tự '<'
    *out_len += 1;
    *in_pos  += 1;                // chỉ bỏ '<', phần còn lại xử lý như chữ thường
    return 0;
```

⇒ `<F3>`, `<F5>`, `<PageUp>`, `<sex>`, `<ActionPoint>`, `<URL>`, `<border>`, `<item>`,
`<embedpic>`, `<V>`… **không nằm trong bảng** ⇒ được in ra **nguyên văn** (`<F3>`),
không bị bỏ, không bị thay icon.

### 1.3. Các hàm liên quan (đã decompile)

| Hàm | Địa chỉ | Vai trò |
| :--- | :--- | :--- |
| `TEncodeText` | `0x100E4210` | Chuẩn hoá CR/LF → `0x0A`; gặp `<` gọi `FUN_100e4080`; byte điều khiển `<0x20` (trừ `\n`,`\t`) bị bỏ |
| `TFilterEncodedText` | `0x100E3000` | Lọc chuỗi encoded: giữ `0x02/0x04` (+4 byte), `0x06` (+3), chuyển `\n`; các byte `<0x20` khác bị bỏ |
| `TFindSpecialCtrlInEncodedText` | `0x100E3B30` | Tìm byte điều khiển trong chuỗi encoded |
| `TGetEncodedTextLineCount` | `0x100E32E0` | Đếm dòng/độ rộng theo **đơn vị** |
| `TGetEncodeStringLineHeadPos` | `0x100E3630` | Vị trí đầu dòng sau N dòng |
| `TGetLimitLenEncodedString` | `0x100E38B0` | Cắt chuỗi + thêm `".."` |

### 1.4. Hệ quả cho FEAT-08

- `jx2-text` (parser của ta) **mặc định `UnknownTagPolicy::Literal`** — khớp `Shiina`.
- Các thẻ `ActionPoint/URL/border/item/embedpic/sex/key hint` vẫn được ta xử lý ngữ nghĩa:
  đây là **lớp mở rộng** (dữ liệu `ui.pak` có dùng, mang lại UI tốt hơn), không phải hành vi
  của `Shiina`; ghi rõ trong doc để không nhầm là "tái lập 1:1".
- Chưa xác định được liệu tầng `z.exe` (bị Enigma) có tiền xử lý các thẻ này trước khi gọi
  `TEncodeText` hay không — cần Frida dynamic nếu muốn chốt; **không chặn** quyết định trên.

---

## 2. (b) Ngắt dòng & cắt dòng của bản gốc

### 2.1. Đơn vị đo (`FUN_100e2d80`, `0x100E2D80`)

```c
undefined4 FUN_100e2d80(byte c) {
  return (c < 0x80) ? 1 : 2;     // ASCII = 1 đơn vị, byte >= 0x80 = 2 đơn vị
}
```

- `TGetEncodedTextLineCount` cộng `FUN_100e2d80(c)` vào **độ rộng dòng** (float),
  so với `param_3` (giới hạn đơn vị).
- Ảnh `0x06`: độ rộng = `2 * image_width / font_size` đơn vị
  (`font_size` = `param_5`, kẹp `4..0x40`).
- ⇒ **1 đơn vị = `font_size / 2` pixel**: ASCII nửa ô, byte ≥ 0x80 full ô.

### 2.2. Dấu câu không được đứng đầu dòng

`TIsCharacterNotAlowAtLineHead` (`0x100E2DF0`) dùng chế độ `DAT_10209C30`
(do export `LOC_SetLocalCharacterSet` @ `0x100E2DA0` đặt; client gọi qua export):

| Bảng | Địa chỉ | Số byte | Nội dung |
| :--- | :--- | ---: | :--- |
| Luôn áp dụng | `0x101FC360` | 7 | `!` `)` `,` `:` `;` `>` `?` |
| Mode 0 (DBCS) — lead `0xA3` | `0x101FC374` | 10 | trail `A1 A9 AC AE BA BB BE BF DD FD` (dấu câu GBK) |
| Mode 0 (DBCS) — lead `0xA1` | `0x101FC368` | 11 | trail `A2 A3 AF B1 B3 B5 B7 B9 BB BD BF` (dấu câu GBK) |
| Mode 1 | `0x101FC380` | 36 | bảng riêng (chưa xác định bảng mã) |
| Mode 2/3 (single-byte) | — | — | chỉ áp bảng 7 ký tự ASCII |

- Client cấu hình `single_byte_char_set=1` ⇒ dùng **mode single-byte** ⇒ luật thực tế:
  **7 ký tự `! ) , : ; > ?` không đứng đầu dòng**.
- `TGetEncodeStringLineHeadPos` khi sắp ngắt mà ký tự kế tiếp thuộc nhóm cấm → xử lý nhánh
  ngắt đặc biệt (không đẩy dấu câu xuống đầu dòng sau).

### 2.3. Cắt dòng bằng `".."`

`TGetLimitLenEncodedString` sau khi cắt ghi:

```c
*(out + len)     = 0x2E;   // '.'
*(out + len + 1) = 0x2E;   // '.'
len += 2;
```

⇒ Bản gốc dùng **hai dấu chấm**, không phải ba.

### 2.4. Hệ quả cho FEAT-08

- Thêm `WrapMode::KingsoftUnits` (1 đơn vị = `line_height/2` px) để tái lập cách ngắt gốc.
- Luật "dấu câu không đứng đầu dòng" áp dụng **mặc định** (kể cả `WrapMode::Pixels`).
- `ELLIPSIS_TEXT = ".."` (đổi từ `"..."`).

---

## 3. (c) Advance của bản gốc — HalfCell được xác nhận

| Thành phần | Bằng chứng |
| :--- | :--- |
| Đơn vị ký tự | `FUN_100e2d80` = 1 / 2 theo `byte < 0x80` |
| Giới hạn dòng | so sánh float với `param_3` (đơn vị) |
| Ảnh nội tuyến | `2*width/font_size` đơn vị |
| Kết luận | Mô hình đo/ngắt của `Shiina` = **nửa ô cho ASCII, full ô cho byte ≥ 0x80** ⇒ trùng khớp `AdvanceMode::HalfCell` |

- **Vẽ glyph** không nằm trong `Shiina` (chỉ đo/đếm); renderer là `represent3.dll`/GDI.
  Vì vậy `InkFit` (pixel thực) vẫn là lựa chọn **có chủ ý** của chúng ta để tránh 57 glyph
  chồng lấn của font bitmap `ASF`; `HalfCell` được giữ làm chế độ "giống mô hình gốc".
- **AC-8 của Task-08-05 đã có kết luận**: `HalfCell` = mô hình gốc; `InkFit` = mặc định
  của crate (an toàn hiển thị), đổi bằng 1 dòng cấu hình.

---

## 4. Điều còn chưa xác định (ghi rõ, không hứa quá)

1. **Mode 1** của `TIsCharacterNotAlowAtLineHead` (bảng `0x101FC380`) thuộc bảng mã nào —
   cần biết client gọi `LOC_SetLocalCharacterSet(mode)` với giá trị nào (nằm trong `z.exe`
   bị Enigma). Với dữ liệu TCVN3 hiện tại, mode single-byte là đủ.
2. **Tầng `z.exe`** có tiền xử lý `<F3>/<sex>` trước `TEncodeText` hay không — cần Frida
   dynamic. Không ảnh hưởng quyết định `Literal` cho parser (khớp `Shiina`).
3. **Vẽ glyph** dùng font GDI/ClearType hay bitmap `ASF` trong `represent3.dll` — cần mở
   `represent3.dll` bằng Ghidra (bước tiếp theo nếu muốn đối chiếu pixel tuyệt đối).

---

## 5. Cách tái lập

```powershell
# 1. Mở Shiina.dll bằng REA (Ghidra 12.1.4 + JDK >= 21)
#    GHIDRA_INSTALL_DIR=C:\Ghidra\ghidra_12.1.4_PUBLIC
#    JAVA_HOME=C:\Program Files\Java\jdk-25.0.5.0.3
# 2. Đọc dữ liệu
read_bytes 0x10102ED0 48      # bảng 4 thẻ
read_bytes 0x10102F00 66      # bảng 44 màu
read_bytes 0x101FC360 72      # bảng dấu câu
# 3. Decompile
batch_decompile [0x100E2D80, 0x100E2DF0, 0x100E2E30, 0x100E3000, 0x100E3B30,
                 0x100E4210, 0x100E4080, 0x100E3630, 0x100E38B0, 0x100E3C70]
```
