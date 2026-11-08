# Quy Trình Nghiên Cứu Binary (RE) — Chống Kết Luận Sai

> **Vì sao có tài liệu này:** trong quá trình làm FEAT-08, agent đã **hai lần kết luận sai** kiểu "không đọc được":
>
> 1. Kết luận *"không tìm thấy bảng mã màu, phải suy luận"* → thực tế bảng **44 màu** nằm trong `Shiina.dll` (file offset `0x102300`), chỉ vì lần quét đầu bỏ sót file.
> 2. Kết luận *"z.exe bị pack nên không thể trích xuất"* như một câu chốt → thực tế `Shiina.dll`, `represent3.dll`, `Engine.dll` **hoàn toàn không pack**, và bản thân `z.exe` vẫn đọc được **imports, resources, version info**.
>
> Tài liệu này chốt lại **quy trình bắt buộc** để không lặp lại, kèm inventory 28 binary và bằng chứng đo được.

---

## 1. Kiểm Kê Binary — Trạng Thái Pack (đo 2026-11-07)

Thư mục client: `D:\Games\Volam\Client-2021-Offline-Original` (28 file `.exe/.dll`, không tính `data/`).

| File | Kích thước | Dạng | Section | Pack? | Bằng chứng |
| :--- | ---: | :--- | --- | :--- | :--- |
| `Shiina.dll` | 2.185.728 | PE32 x86 | 5 (.text/.rdata/.data/.rsrc/.reloc) | **Không** | .text entropy 6.32; import 11 DLL; chứa TCVN3/44 màu/ASF/iconv |
| `represent3.dll` | 1.379.840 | PE32 x86 | 5 | **Không** | entropy 6.58; 34 khóa cấu hình; loader `ASF`; `gdiplus` |
| `Engine.dll` | 227.840 | PE32 x86 | 5 | **Không** | entropy 6.47; `WS2_32`/`LuaLibDll` |
| `localization.dll` | 172.032 | PE32 x86 | 5 | **Không** | entropy 5.46 |
| `LuaLibDll.dll` | 118.784 | PE32 x86 | 5 | **Không** | entropy 5.95 |
| `So2Game.exe` | 1.771.008 | **.NET (CLR v4.7)** | 3 | **Không** | assembly `Jx2ShiinaClient`, 5 type/54 method; import `mscoree.dll` |
| `jxq.exe` | 5.267.048 | PE32 x86 (TCC) | 12 (`.text`, `.data`, `/4`, `/18`, … `.symtab`) | **Không** | entropy .text 5.67; section kiểu TinyCC |
| `z.exe` | 5.243.392 | PE32 x86 | 7 (6 không tên; 5 **RWX**) | **CÓ — Enigma Protector** | entropy 8.00; raw 875 KB ↔ vsize 7,95 MB; entry trong `.data`; 7 chuỗi `Enigma` |
| `data.dll` | 1.922.232 | PE32 x86 | 7 tên rác (`vnugisrl`…) | **CÓ** | entropy 7.90; section không tên hợp lệ |
| `cfeapplt.exe` | 1.554.640 | PE32 x86 | 7 (4 raw = 0, `.csm0/.csm1`) | **CÓ** | entropy 8.0; section rỗng |
| `mfc71/msvcr*/msvcp*` | — | PE32 | chuẩn MS | Không | runtime Microsoft |

**Kết luận quan trọng:** *không phải "client bị pack"* — chỉ **3 file** bị pack (`z.exe`, `data.dll`, `cfeapplt.exe`); toàn bộ logic engine/text/font nằm ở các DLL **đọc được**.

### 1.1. `z.exe` — thực chất là gì?

Version info trích từ `.rsrc` (UTF-16):

| Trường | Giá trị |
| :--- | :--- |
| CompanyName | `TuyetPhanIT` |
| FileDescription | `JX2-VIP-2022` |
| FileVersion | `1.0.0.17` |
| ProductVersion | `1.0.0.11` |
| InternalName / OriginalFilename | `so2game.exe` |
| Comments | `Tuyet Phan Love Eopi Noriko` |

⇒ Đây là **bản repack private server ("JX2-VIP-2022")** của `so2game.exe`, được bảo vệ bằng **Enigma Protector**. Import table vẫn đọc được và cho thấy nó nạp `shiina.dll` (hàm `TGetLimitLenString`), `LuaLibDll`, `MSVCP90`, `WS2_32`… ⇒ **z.exe là client game**, không phải launcher.

> Lưu ý phạm vi: vì `z.exe` là bản repack của bên thứ ba, **không được đồng nhất** nó với client VNG chính thức khi kết luận về hành vi gameplay.

---

## 2. Ma Trận Công Cụ (kiểm tra thực tế 2026-11-07)

| Công cụ | Trạng thái | Ghi chú |
| :--- | :--- | :--- |
| **Python + parser PE tự viết** | ✅ có | dùng xuyên suốt; script mẫu ở mục 4.1 |
| **objdump (msys64)** + `inspect_with_objdump` (REA) | ✅ có | disassembly/symbols/sections, **không có xref tự động** |
| **REA `inspect_pe_imports` / `inspect_pe_exports` / `inspect_pe_resources`** | ✅ có | bằng chứng import/export/resource có cấu trúc |
| **REA managed (`inspect_managed_artifact/members`)** | ✅ có | đọc metadata .NET, user strings, call edges |
| **Frida (REA `start_frida_session` / `instrument_with_frida`)** | ✅ có (đã test spawn `cmd.exe`) | dùng cho **dynamic extraction** |
| **Ghidra** | ✅ có (2026-11-07) | `GHIDRA_INSTALL_DIR=C:\Ghidra\ghidra_12.1.4_PUBLIC`, `JAVA_HOME=JDK 25`; REA 6.8.0 **chỉ nhận dòng 12.1.x** (verified 12.1.4) và Java ≥ 21 64-bit. **Ghidra 12.2 bị từ chối** (version gate). `rea doctor` báo healthy; import headless đã test thành công |
| **Rizin** | ✅ có (2026-11-08) | execute_rizin_command / izin_debug_command khả dụng; disassembly tại VA **tức thời**, không cần auto-analysis (dùng cho câu hỏi nhanh trước khi bật Ghidra) |
| **IDA / JEB** | ❌ chưa cấu hình | `REA_IDA_MCP_CONFIG` / JEB MCP |
| **Hopper** | ❌ macOS-only | không dùng trên Windows |
| **Kuna** | ❌ chưa hỗ trợ PE | chỉ ELF/Mach-O |

⇒ Không có decompiler **không** đồng nghĩa "không thể": vẫn còn objdump + đọc byte + quét mẫu lệnh + Frida.

### 2.1. Vì sao lệnh Ghidra qua MCP hay `Request timed out` — và cách khắc phục triệt để (2026-11-08)

**Triệu chứng:** `open_binary` chạy được nhưng `search_procedures` / `list_procedures` / `analyze_function` trả
`Error: Request timed out`. Thử lại nhiều lần vẫn vậy, càng thử càng chậm.

**Nguyên nhân (đo được, không suy đoán):**

| Tầng | Hạn mặc định | Điều xảy ra |
| :--- | :--- | :--- |
| DSH MCP client (`@deepseek-ai/dsh-mcp-client`) | **60.000 ms** (`toolCallTimeoutMs`) | cắt `tools/call` khi Ghidra còn đang import + auto-analysis |
| REA (`ghidra.startup_timeout_ms`) | 330.000 ms | REA vẫn đang chờ Ghidra nên chưa kịp trả lỗi |
| Ghidra headless | — | import + auto-analysis `z_unpacked.exe` (19,6 MB) **vượt 60 s** |

**Điểm chí tử:** REA ghi rõ *"Cancelling an active Ghidra request terminates its ephemeral database… the next provider
query imports the original artifact again"*. Client cắt call ⇒ REA **vứt database tạm** ⇒ lần sau phân tích **lại từ
đầu** ⇒ lại vượt 60 s ⇒ vòng lặp không bao giờ xong. Vì thế "thử lại" không bao giờ cứu được.

**Cách khắc phục (đã áp dụng, hot-reload không cần khởi động lại app):** thêm vào
`%USERPROFILE%\.dsh\profiles\<profile>\cordis.patch.yml` (patch layer của profile, tính theo `id` nên **phải restate
đủ config** của row):

```yaml
- id: rea-mcp
  config:
    serverName: rea
    transport: stdio
    command: npx
    args: [-y, rea-agents@6.8.0, mcp]   # pin version, tránh @latest đổi ngầm
    toolCallTimeoutMs: 1800000          # 30 phút: đủ cho lần phân tích đầu
    failOnStartupError: false
```

Và hạn nội bộ của REA (phiên, không cần restart app):

```text
update_analysis_settings  ghidra.startup_timeout_ms = 540000   (9 phút; phải THẤP hơn client)
update_analysis_settings  ghidra.decompile_timeout_seconds = 120  (chặn 1 hàm decompile treo)
```

**Quy tắc vận hành (bắt buộc):**
1. **Mở đúng artifact** — mọi VA trong [`docs/tasks/FEAT-10/RE-FINDINGS.md`](tasks/FEAT-10/RE-FINDINGS.md) ứng với
   `%TEMP%\z_unpacked.exe`, **19.681.280 byte**, `SHA-256 = 83BA1862E3D9ADC0651ED794B7F22F1BAA4A55E207C362ABCE6E1CCB8EC5421E`.
   `D:\Games\Volam\Dev2021\Client2021\z_unpacked.exe` (9.475.072 byte, `07A95F98…`) là **bản unpack khác**, không có
   cùng VA/symbol. Kiểm tra `binary_session`/`open_binary` trả đúng SHA trước khi kết luận.
2. **Không huỷ call Ghidra đang chạy** (trừ khi chấp nhận mất toàn bộ phần đã phân tích).
3. **Làm ấm session một lần** rồi giữ mở: call Ghidra đầu tiên trả giá auto-analysis (có thể vài phút), các call sau
   trả trong vài giây. Đừng `close_binary` giữa chừng.
4. **Việc nhẹ thì dùng đường nhanh, không cần Ghidra**: `inspect_with_objdump` (headers/sections/symbols/disassembly,
   tức thời) và `read_bytes`/`inspect_pe_imports`/`inspect_pe_resources`.
5. **Tên hàm trong tài liệu là nhãn do analyst đặt, không phải symbol của binary** — bản `z_unpacked.exe` **không có
   PDB**, Ghidra hiển thị `FUN_00xxxxxx`. Vì Windows Ghidra P0 **không cho sửa database** (`annotate_native_function`
   unsupported), nhãn không lưu lại giữa các session. Vì vậy **luôn đối chiếu bằng VA + SHA-256**, đừng grep theo tên.
   Ví dụ đã xác nhận lại 2026-11-08: `0x00717100` = constructor `KWndScrollBar` (đặt vtable `PTR_FUN_00897324`, zero
   `[this+0x194..0x1ac]`/`[this+0x3dc]`, gọi `FUN_0063add0(this + 0x1b0)` = `m_SlideBtn`) — khớp RE-FINDINGS §1.1.

**Bảng chọn công cụ cho câu hỏi thường gặp:**

| Câu hỏi | Công cụ | Thời gian |
| :--- | :--- | :--- |
| "Hàm này nhận/trả gì, gọi ai?" | `analyze_function <VA>` (sau khi session ấm) | ~giây |
| "Đoạn mã tại VA này là gì?" | `procedure_assembly` / `read_function_instructions` | ~giây |
| "Có chuỗi/import này không?" | `search_strings`, `inspect_pe_imports` | tức thời |
| "Section/layout/entropy?" | `inspect_with_objdump`, `inspect_pe_*` | tức thời |
| "Toàn bộ pseudocode?" | `procedure_pseudo_code` (giới hạn 120 s/hàm) | ~giây–phút |



---

## 3. Quy Trình Chuẩn (làm theo thứ tự)

### Bước 0 — Kiểm kê toàn bộ binary
Liệt kê **tất cả** `.exe/.dll` (kể cả thư mục con), không chỉ file đang nghi ngờ. Ghi kích thước + SHA-256.

### Bước 1 — Phân loại pack bằng bằng chứng PE
Một file chỉ được gọi là "packed" khi có **≥3 dấu hiệu**:
- Tên section rỗng/rác; section **RWX**;
- entropy ≥ 7.9 trên section code;
- `raw_size` ≪ `virtual_size` (giải nén runtime);
- entry point nằm trong section dữ liệu;
- có chuỗi nhận diện packer (`Enigma`, `Themida`, `VMProtect`, `UPX`, `ASPack`…).

Nếu chỉ "scan không thấy chuỗi" thì **không** được kết luận packed.

### Bước 2 — Ưu tiên binary KHÔNG pack (nơi chứa logic)
Thứ tự tra cứu chuẩn cho JX2:

| Cần tìm | Nơi đúng |
| :--- | :--- |
| Bảng mã TCVN3, GBK, transcode | `Shiina.dll` (iconv nhúng; `TranscodeTCVNToUtf8`/`TranscodeANSIToUtf8`) |
| Bộ 44 màu, phân tích rich-text, encoded text | `Shiina.dll` (`0x102300`; `TEncodeText`, `TFilterEncodedText`, `TGetEncodedTextLineCount`) |
| Cấu hình font/text, loader `ASF`, GDI/ClearType | `represent3.dll` (34 khóa cấu hình; loader `0x1000C4C0`) |
| Mạng, Lua, vòng lặp game | `Engine.dll`, `z.exe` (nếu cần), `LuaLibDll.dll` |
| Launcher .NET | `So2Game.exe` (assembly `Jx2ShiinaClient`) |
| Bảng dữ liệu/template/tag | `data/*.pak` (script.pak, ui.pak, settings.pak…) |

### Bước 3 — Tìm dữ liệu bằng nhiều cách (không bỏ sót)
- Quét **ASCII**, **UTF-16LE**, **GBK**;
- Quét **toàn bộ file** (kể cả `.rsrc`, `.data`, overlay), không chỉ `.rdata`;
- Đối chiếu **file offset ↔ VA** (section table) trước khi kết luận;
- Nếu có VA từ disassembly: `read_bytes`/objdump tại đúng địa chỉ.

### Bước 4 — Khi binary thật sự packed
1. Trích phần **còn đọc được**: import table, export, resource/version info, overlay, chuỗi UTF-16 trong `.rsrc`.
2. **Dynamic**: chạy dưới Frida, chờ unpack, dump memory (mục 4.4). Ghi rõ giới hạn anti-dump/anti-debug.
3. Tìm **bản không pack tương đương**: DLL engine, bản .NET, hoặc bản build khác trong thư mục.

### Bước 5 — Kết luận có bằng chứng
Mọi kết luận ghi kèm: SHA-256, offset/VA, lệnh/script tái lập, mức tin cậy (`observed`/`derived`/`inferred`).

---

## 4. Công Thức Tái Lập

### 4.1. Kiểm tra pack + inventory

```python
import struct, math, os
def ent(b):
    if not b: return 0.0
    f=[0]*256
    for x in b: f[x]+=1
    return -sum((c/len(b))*math.log2(c/len(b)) for c in f if c)
d=open(path,'rb').read()
pe=struct.unpack_from('<I',d,0x3c)[0]
nsec=struct.unpack_from('<H',d,pe+6)[0]; opt=struct.unpack_from('<H',d,pe+20)[0]
sec=pe+24+opt
for i in range(nsec):
    off=sec+40*i
    name=d[off:off+8].rstrip(b'\x00')
    vsize,vaddr,rsize,raddr=struct.unpack_from('<IIII',d,off+8)
    chars=struct.unpack_from('<I',d,off+36)[0]
    print(name, hex(vaddr), vsize, rsize, round(ent(d[raddr:raddr+rsize]),2),
          'RWX' if chars & 0xE0000000 == 0xE0000000 else '')
```

### 4.2. Tìm chuỗi đa bảng mã

```python
needles=[b'<sex>', b'<F3>', b'PageUp', b'<color']
for nd in needles:
    ascii_hits=d.count(nd)
    utf16_hits=d.count(nd.decode().encode('utf-16le'))
    print(nd, ascii_hits, utf16_hits)
```

### 4.3. Disassembly không cần Ghidra

```powershell
objdump -d -M intel Shiina.dll > shiina.asm
objdump -p Shiina.dll            # imports/exports/sections
objdump -h z.exe                 # section headers + flags
```

Tìm xref thủ công: quét `E8 rel32` (call) và `FF 15 [IAT]` (call gián tiếp), cộng `VA + 5 + rel32`.

### 4.4. Frida — dump module sau khi unpack (Enigma)

```js
// dump.js  — chạy: frida -f z.exe -l dump.js
const m = Process.getModuleByName('z.exe');
const base = m.base;
console.log(JSON.stringify({base: base.toString(), size: m.size}));
setTimeout(() => {
  const chunks = [];
  for (let off = 0; off < m.size; off += 0x10000) {
    try { chunks.push(Array.from(new Uint8Array(base.add(off).readByteArray(0x10000) || new ArrayBuffer(0)))); }
    catch (e) { chunks.push([]); }
  }
  send({ dump: chunks });
}, 8000);   // chờ Enigma unpack xong
```

- Dùng `send()` (không phải `console.log`) để nhận dữ liệu qua REA.
- Nếu Enigma bật anti-dump: thử `Memory.protect(base, m.size, 'rwx')` trước khi đọc, đọc theo `Process.enumerateRanges('rwx')`, hoặc hook tại OEP.
- Sau khi có dump: kiểm tra lại import table/strings trong dump để xác nhận đã unpack.

### 4.5. .NET

```text
inspect_managed_artifact(path) -> assembly/module/MVID/types count
inspect_managed_members(path)  -> types, methods, call edges, user strings
```

`So2Game.exe` = `Jx2ShiinaClient` (5 type, 54 method, 40 user string) — launcher WinForms, **không** chứa logic game.

---

## 5. Case Study: `<F3>` / `<sex>` — Bằng Chứng và Giả Thuyết

| Kiểm tra | Kết quả |
| :--- | :--- |
| Quét 28 binary (ASCII + UTF-16LE) cho `<sex>`, `<F3>`, `<F5>`, `PageUp` | **0 hit** |
| `ui.pak` | 3 `<F3>`, 1 `<PageUp>` (trong `$Tip`/`$Text`) |
| `settings.pak` | 1 `<sex>` (hội thoại NPC) |
| `script.pak` (2.122 entry) | 0 hit |
| Bộ từ vựng parser của `Shiina.dll` | chỉ `enter`, `color`, `bclr`, `pic` |

**Giả thuyết (chưa chốt):**
1. Code xử lý tag trong `z.exe` (bị Enigma mã hoá) so sánh **từng ký tự**, nên không có literal string;
2. Tag được thay ở tầng dữ liệu/kịch bản trước khi vào renderer;
3. Renderer gốc in nguyên văn `<F3>` (vì không nằm trong bộ từ vựng).

**Kế hoạch kiểm chứng (khi cần):**
- Dynamic: Frida hook `TEncodeText`/`TextOutA`, truyền chuỗi `<F3>` và xem output;
- Hoặc chụp màn hình client gốc ở màn hướng dẫn có `<F3>` (người dùng cung cấp).

Trong FEAT-08, chọn giải pháp an toàn: hiển thị **key cap** `[F3]` (Task-08-09) — đúng nghĩa câu, không phụ thuộc kết luận dynamic.

---

## 6. Quy Tắc Phủ Định (Negative-Result Protocol)

Trước khi viết *"không có / không tìm thấy / không thể"*:

1. Đã kiểm kê **tất cả** binary + data chưa?
2. Đã thử **ASCII + UTF-16LE + GBK**, cả `.rsrc`/`.data`/overlay chưa?
3. Đã thử **2 công cụ độc lập** (byte scan + disassembly/objdump) chưa?
4. Đã kiểm tra **binary không pack tương đương** chưa?
5. Nếu binary packed: đã trích phần đọc được (imports/resources) + lên kế hoạch dynamic chưa?

Nếu vẫn không thấy, ghi: **"chưa thấy, giả thuyết …, kế hoạch kiểm chứng …"** — tuyệt đối không ghi "không thể".

---

## 7. Đính Chính Lịch Sử

| Ngày | Kết luận cũ (sai) | Sự thật | Nguồn |
| :--- | :--- | :--- | :--- |
| 2026-11-06 | "Không đọc được bảng màu, phải suy luận" | 44 màu nằm trong `Shiina.dll` @ `0x10102F00` (file `0x102300`), bản ghi 11 byte, so khớp `_stricmp` | Task-08-03 |
| 2026-11-07 | "z.exe bị pack nên không thể trích xuất" | Chỉ 3/28 binary bị pack; `Shiina.dll`/`represent3.dll`/`Engine.dll` đọc được; `z.exe` vẫn đọc được imports/resources/version info | tài liệu này, mục 1 |
