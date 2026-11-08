# FEAT-10 — BÁO CÁO NGHIÊN CỨU REVERSE ENGINEERING (DawnUI / KWnd)

> **Tài liệu bằng chứng** cho [FEAT-10: Khung Giao Diện KWnd](../features/FEAT-10-WIDGET-FRAMEWORK.md).
> Mọi kết luận đều ghi rõ mức tin cậy: **observed** (đo trực tiếp), **derived** (suy ra từ dữ liệu/bằng chứng khác), **inferred** (giả thuyết hợp lý, chưa kiểm chứng).
> - **Ngày nghiên cứu:** `2026-11-07`
> - **Người thực hiện:** AI Agent (DeepSeek Harness)
> - **Thư mục client gốc (duy nhất):** `D:\Games\Volam\Client-2021-Offline-Original`
> - **Công cụ:** Python 3 (parser PE/minidump tự viết), `jx2-vfs` + `jx2-text` của workspace, REA 6.8.0 (`inspect_pe_imports`, `open_binary` Ghidra 12.1.4), `dbghelp!MiniDumpWriteDump`, chụp màn hình client thật.
> - **Trạng thái:** Đã đủ dữ liệu để lập kế hoạch task; các câu hỏi còn mở ghi tại §10.

---

## 0. Bảng Trả Lời Câu Hỏi Nghiên Cứu (Checklist)

| # | Câu hỏi | Kết luận | Nguồn |
| :-- | :--- | :--- | :--- |
| Q1 | Định dạng file layout của DawnUI là gì? | **INI dạng `[Section]` + `._WndType` + `._Parent`**, toàn bộ nằm trong `data\ui.pak` (491 entry). Có 221/491 entry chứa `._WndType`. | §6 |
| Q2 | Có bao nhiêu lớp điều khiển? | **56 lớp `KWnd*` có tên** + các template `KWndTextLenT<>`, `KWndEditLenT<>` (≈ 57-60 lớp widget). Dữ liệu layout dùng **23 giá trị `_WndType`** (21 lớp thật). | §7 |
| Q3 | Cơ chế phân cấp widget? | `._Parent=<tên section>` (1148 lần), `._prototype=<tên section>` (24 lần, kế thừa thuộc tính), section `[Main]` là gốc mặc định. | §6.3 |
| Q4 | Có layout engine tự động? | **Có**: `UseLayout=1` (51 lần), `LayOut_Type` ∈ {`Dock`, `Stack`, `Canvas`}, `LayOut_Orientation`, `LayOut_Padding`, `LayOut_Margin`, `LayOut_LastChildFill`, `LayOut_HAlignment/VAlignment=Stretch`, `LayOut_Dock`. | §6.6 |
| Q5 | Render tích hợp ra sao? | Sprite `.spr` + `Frame`, `Strentch`, `Trans` (alpha), `ShadowFileName`, clip theo cha. Chưa decompile hàm vẽ. | §6.4, §8 |
| Q6 | Hit-test / Z-order / drag-drop? | **Chưa có bằng chứng mã máy** (z.exe bị pack, hàm chưa decompile). Đã có bằng chứng dữ liệu: `Moveable`, `Virtual`, `DummyWnd`, `IgnoreClick`, `Penetrable`, `EnableClickEmpty`, `SendHoldMsg`. | §10 (U1-U2) |
| Q7 | Tên file entry trong `ui.pak`? | **Chưa xác định được**: index PAK chỉ chứa hash, không có tên. Đã thử 200+ mẫu `\ui\ui32\*.ini` (ASCII + Trung) → **0 hit**. Chuỗi trong code cho thấy dạng `\ui\<thư mục>\...ini` (đoạn Trung văn GBK). | §10 (U5) |
| Q8 | Âm thanh & tooltip của nút? | Dữ liệu có `$Tip`, `NoOverSound`, `HelpTipIndex`, `Script=`; client thật phát SFX khi bấm (chưa đo tên file). | §6.5, §10 (U7) |

---

## 1. Phạm Vi & Phương Pháp

### 1.1. Phạm vi (đúng quy tắc dự án)

- **Client gốc 2021:** `D:\Games\Volam\Client-2021-Offline-Original` (chỉ đọc).
- **Không** tra cứu bất kỳ thư mục bản 2017/2008 hay ngoài workspace.
- **Không** sửa đổi bất kỳ file nào của client; mọi thao tác là đọc + dump tiến trình + chụp màn hình.

### 1.2. Quy trình đã thực hiện

1. Kiểm kê **28 binary** (`.exe/.dll`) và **15 gói `data\*.pak`** — SHA-256 ở §5.
2. Quét đa bảng mã (**ASCII + UTF-16LE + GBK**) toàn bộ 28 binary để tìm dấu vết DawnUI → **chỉ `z.exe` có `Enigma`**, 27 binary còn lại **0 hit** cho `WndScrollBar`, `._WndType`, `KWndWindow`, `DawnUI`.
3. Xác định `z.exe` **bị pack** bằng **5 dấu hiệu PE** (§3).
4. **Vượt pack bằng dynamic**: chạy client thật → chụp màn hình → **dump toàn bộ process (329 MB)** → parse minidump → **dựng lại PE đã unpack** từ bộ nhớ (§4).
5. Trích **RTTI class name** và **string literal** từ ảnh đã unpack (§7, §8).
6. Dump + giải mã toàn bộ **491 entry `ui.pak`** bằng `jx2-vfs` + `jx2-text`, thống kê schema layout (§6).
7. Thử **brute-force tên file** trong `ui.pak` bằng hàm băm của `jx2-vfs` (đã kiểm chứng hàm băm bằng vector `\settings\skill\skills.txt` = `0x0DE8E5E0`) (§10-U5).

---

## 2. Mục Tiêu Nghiên Cứu Được Xác Nhận

| Hạng mục | Giá trị |
| :--- | :--- |
| Client | Võ Lâm Truyền Kỳ 2 — bản offline 2021 (`Jx2 Shiina Offline by Eopi`) |
| Binary chứa DawnUI | `z.exe` (bản repack `JX2-VIP-2022` của `so2game.exe`, bảo vệ Enigma) |
| Dữ liệu layout | `data\ui.pak` — `EOPI` PAK, **491 entry**, 7.174.838 byte |
| Dữ liệu cấu hình UI phụ | `data\settings.pak` (351), `data\settings_c.pak` (777), `data\script.pak` (2122) |
| Cấu hình client | `config.ini` (`[Client] PaintFps=100`, `word_wrap=1`, `max_batched_quad_count=4096`, `RealVersion=309`) |
| Gói pak đang dùng | `EopiVip.ini` (`[Package] Path=\data`, 16 gói) — **không phải** `package.ini` (danh sách gốc VNG) |

---

## 3. Bằng Chứng `z.exe` Bị Pack (đo trực tiếp)

`SHA-256 = afe4528b548ac1d502b3c9f5308df42676679e78d1fd975e168d3a350ec74a52`, 5.243.392 byte, `TimeDateStamp = 0x6060A28F` (2021-03-29).

| # | Section | VAddr | VSize | RawSize | Raw < VSize | Entropy | Flags |
| :-: | :--- | ---: | ---: | ---: | :---: | ---: | :--- |
| 0 | *(không tên)* | `0x00001000` | 4.579.328 | 1.595.392 | ✗ (2.9×) | **7.9999** | `0xE0000040` (**RWX**) |
| 1 | *(không tên)* | `0x0045F000` | 622.592 | 162.816 | ✗ (3.8×) | **7.9979** | RWX |
| 2 | *(không tên)* | `0x004F7000` | 3.219.456 | 36.864 | **✗ (87,4×)** | **7.9943** | RWX |
| 3 | *(không tên)* | `0x00809000` | 995.328 | 268.288 | ✗ (3.7×) | **7.9992** | RWX |
| 4 | `.rsrc` | `0x008FC000` | 32.768 | 32.256 | – | 5.2005 | R |
| 5 | *(không tên)* | `0x00904000` | 7.954.432 | 875.008 | **✗ (9,1×)** | **7.9997** | RWX |
| 6 | `.data` | `0x0109A000` | 2.273.280 | 2.271.744 | – | 7.9843 | RWX |

**Kết luận (observed): `z.exe` BỊ PACK — Enigma Protector.** Bằng chứng:
1. **6/7 section không tên**, 6 section **RWX** (`0xE0000000`).
2. **Entropy ≥ 7.99** trên cả 6 section không tên.
3. `RawSize ≪ VSize` (section 2: 36.864 ↔ 3.219.456).
4. Entry point `0x012C250C` nằm trong vùng `.data`/tail, không thuộc `.text`.
5. **7 chuỗi `Enigma`** trong file (ASCII).

> ⚠️ **Không** đồng nhất hành vi gameplay của `z.exe` (repack bên thứ ba) với client VNG chính thức. Tuy nhiên **định dạng dữ liệu `ui.pak`/`settings.pak` là dữ liệu VNG** và đáng tin để tái tạo.

---

## 4. Vượt Pack: Chạy Client, Dump Tiến Trình, Dựng Lại PE

### 4.1. Chạy client thật (observed)

```powershell
Start-Process -FilePath "D:\Games\Volam\Client-2021-Offline-Original\z.exe" `
              -WorkingDirectory "D:\Games\Volam\Client-2021-Offline-Original"
# → PID, WorkingSet ≈ 219 MB, MainWindowTitle = "Jx2 Shiina Offline by Eopi ()"
```

- Client khởi động tới **màn hình tiêu đề** và **chạy DawnUI thật**.
- Ảnh chụp màn hình 2560×1440 lưu tại [`docs/assets/FEAT-10/orig_client_title_screen_2560x1440.png`](../../assets/FEAT-10/orig_client_title_screen_2560x1440.png) — 3.260.972 byte.
  - 5 nút bấm dạng **`WndLabeledBtn`** (nền `.spr` + nhãn chữ): *Bắt đầu*, *Thoát*, *Đăng ký*, *Nạp thẻ*, *Trang chủ*.
  - Đây là **mẫu tham chiếu hình ảnh gốc** để nghiệm thu Task-10-10 (đối soát hiển thị).
- Lưu ý thao tác: cửa sổ game tạo ở `(-32000,-32000)` (minimized); phải `ShowWindow(SW_SHOWNORMAL)` + `MoveWindow(0,0,2560,1440)` mới chụp được.

### 4.2. Dump tiến trình (observed)

```csharp
// MiniDumpWriteDump qua dbghelp.dll — chạy khi process còn sống
IntPtr h = OpenProcess(0x1F0FFF, false, pid);
MiniDumpWriteDump(h, pid, fileHandle, 2 /* MiniDumpWithFullMemory */, 0,0,0);
```

- Kết quả: `%TEMP%\z_full.dmp`, **328,9 MB** (344.883.567 byte).
- Minidump hợp lệ: `signature = 0x504D444D`; `Memory64ListStream` (type 9) mô tả **845 range** bộ nhớ.

### 4.3. Dựng lại ảnh PE đã unpack (observed → artifact)

Quy trình (script tái lập ở §12.2):
1. Parse `Memory64ListStream` → bảng `(VA_start, size, file_offset)`.
2. Đọc header PE của **file trên đĩa** (vẫn còn nguyên MZ/PE tại `0x400000` trong bộ nhớ).
3. Với từng section: lấy **`VirtualSize` byte tại `ImageBase + RVA`** từ dump (bộ nhớ **đã giải mã**), ghi ra file sao cho **file offset = RVA** (`PointerToRawData := RVA`, `SizeOfRawData := VirtualSize`).
4. Sửa `SizeOfRawData`/`PointerToRawData` đúng thứ tự field (offset `+16` / `+20` trong section header).

**Kết quả:**
- Artifact: `%TEMP%\z_unpacked.exe` — **19.681.280 byte**, `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
- 7 section đọc được; `WndScrollBar` nằm tại file offset `0x48A628` ⇒ **VA `0x0088A628`**.
- `.rsrc` và `.data` trong bộ nhớ **trùng byte** với file trên đĩa (không bị mã hoá); 5 section còn lại **khác** ⇒ bộ nhớ chứa bản giải mã.
- REA `open_binary` **import thành công** (Ghidra 12.1.4, `format=pe`, `architecture=x86`, đúng SHA-256). ❌ Các truy vấn sâu (`binary_overview`, `search_strings`) **timeout phía client** — xem §10-U6.

---

## 5. Inventory & SHA-256 (observed)

| Tệp | Kích thước | SHA-256 |
| :--- | ---: | :--- |
| `z.exe` | 5.243.392 | `afe4528b548ac1d502b3c9f5308df42676679e78d1fd975e168d3a350ec74a52` |
| `Engine.dll` | 227.840 | `696d9051906fee0ca36f336be31e12902f10afcfba7cddc6a752f44e0395a3de` |
| `Shiina.dll` | 2.185.728 | `4ed822383bcaf499f9daa996e7a16720d8702374e8665488179670d4e3365d92` |
| `represent3.dll` | 1.379.840 | `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a` |
| `data\ui.pak` | 7.174.838 | `be00f3ec6cd1674b59cb5860e2f3169358ef3ae92d48e407a7fa7438d9f7444e` |
| `data\settings.pak` | 2.494.662 | `8ec328874c16c1c8bb1f9aa32e5f2e70e23cbe96e637a4087437e7adff249154` |
| `data\settings_c.pak` | 11.354.567 | `883907ad39fb1133243a46839918ecd45fc488a8a5f0bac619b0e94b5fa61d23` |
| `data\script.pak` | 1.397.176 | `a69f1c650baaa1923b1ef92fe727b75cbd28aad200b8b5155fda7f9c253d98da` |
| `data\uimage.pak` | 61.395.200 | `af29c2d8e2fa1e79286807e0698de6e39feedf223a20fd1dddbae18a7df12568` |
| `data\resource.pak` | 420.479.585 | `6abc7aaa57c693e05edabe5c59e54ff2c1bc2ccc92491582d947cf178b902d25` |
| `data\update.pak` | 140.249.478 | `3c8cc35ca4763cd38df4febba27b66019983c1ab2f795f357a0ef13ae08dbddd` |

**Kết quả quét 28 binary (ASCII + UTF-16LE)** cho các needle `WndScrollBar`, `WndObjectMatrix`, `DawnUI`, `KWndWindow`, `WndPageSet`, `WndEdit`, `._WndType`, `_Parent`, `LayOut_Type`, `WndLabeledBtn`, `Jigsaw`, `ui32`, `autoexec`:
- **`z.exe`: chỉ `Enigma` (7)** — code/string DawnUI bị mã hoá.
- **27 binary còn lại: 0 hit** (kể cả `Engine.dll`, `Shiina.dll`, `represent3.dll`, `So2Game.exe`, `jxq.exe`).
- ⇒ **DawnUI chỉ tồn tại trong `z.exe`** (observed). `jxq.exe` là **binary Go** của Kingsoft (`code.kingsoft.com/...`, `go-sql-driver/mysql`) — công cụ launcher/update, **không chứa DawnUI**.

---

## 6. Định Dạng Layout DawnUI (observed trên 491 entry `ui.pak`)

### 6.1. Phân loại entry

| Nhóm | Số entry | Đặc điểm |
| :--- | ---: | :--- |
| Có `._WndType` (layout thật) | **221** | Định nghĩa widget/cửa sổ DawnUI |
| Có `[Main]` (gốc cửa sổ) | **202** | Giao nhau với nhóm trên: **175** file có cả hai |
| Không có cả hai (văn bản/cấu hình) | **243** | Text nhiệm vụ, bảng chữ, `$brief/$step_N`, danh sách kênh chat… |

Tổng số dòng `._WndType=` đo được: **3.705**.

### 6.2. Ngữ pháp INI (observed)

```ini
[Main]                                  ; tên section = tên widget (định danh trong file)
._WndType=WndImage                      ; lớp điều khiển
Left=1
Top=56
Width=232
Height=391
Image=\UImage\第三版\t通用\t图素\x小面版底图.spr
Frame=0
Trans=0                                  ; độ trong suốt
UseLayout=1                              ; bật layout engine
LayOut_Type=Dock                         ; Dock | Stack | Canvas
LayOut_LastChildFill=1
LayOut_HAlignment=Stretch
LayOut_Padding=30,30,30,5

; chú thích: dòng bắt đầu bằng ';' hoặc các dòng ';;;;'
[ImgBack]
._WndType=WndImage
._Parent=Main                            ; widget cha (tên section)
._prototype=ImgKeyBack_0                 ; kế thừa thuộc tính từ section khác
._Comment=...                            ; ghi chú (engine đọc, không hiển thị)
$Text=...                                ; chuỗi hiển thị (bản địa hoá)
$Tip=...                                 ; tooltip
$Label=...                               ; nhãn nút
#Left=10                                 ; tiền tố '#' = khoá BỊ VÔ HIỆU
```

**Quy ước tiền tố khoá (derived từ dữ liệu + string literal trong code):**

| Tiền tố | Ý nghĩa | Bằng chứng |
| :--- | :--- | :--- |
| `._` | Thuộc tính engine/thuộc tính nội bộ (`._WndType`, `._Parent`, `._prototype`, `._Comment`) | `._WndType` 3.705, `._Parent` 1.148, `._prototype` 24 |
| `$` | Chuỗi hiển thị / bản địa hoá (`$Text`, `$Tip`, `$Label`, `$PrefixText`, `$WndTitle`, `$0..$N`) | `$Text` 1.216, `$Tip` 781, `$Label` 532 |
| `_` | Tham số phụ thuộc control (`_XOffset`, `_YOffset`, `_SubWndDist`, `_Image00..`, `_Tip00..`, `_Label00..`) | 250+ khoá |
| `#` | Khoá bị **comment-out** (engine phải bỏ qua) | `#Left` 15, `#$Text` 12, `#Image` 8 |
| `;` / `//` | Chú thích dòng | 3.569 chú thích khác nhau |

**Kiểu giá trị (observed):** số nguyên; CSV số (`255,255,255`, `1,1,1,1`); bool `0/1`; enum chuỗi (`Stretch`, `Dock`, `Horizontal`); đường dẫn tài nguyên (`\UImage\...\*.spr`, `\image\effect\...\*.3e`, `\Sound\*.wav`); biểu thức script (`Script=Open("help", "...")`).

> **Quan trọng — khoảng trắng trong chuỗi hiển thị (đo khi làm Task-10-04):** trong **3.095** khoá `$…` của corpus, **77** giá trị bắt đầu bằng space và **156** kết thúc bằng space (ví dụ `$PrefixText=Tên: `). Đây là một phần nội dung hiển thị ⇒ parser **phải giữ nguyên** space cho khoá `$` (chỉ bỏ CR/LF), trong khi khoá khác vẫn trim. Đã sửa + có test (U17).

### 6.3. Phân cấp & kế thừa

- `._Parent=<section>` — **1.148 lần** khi đếm thô trên 248 file (gồm cả file không phải layout); trong **221 layout** parser đếm được **1.104** liên kết resolve được + **32** parent trỏ tới section không tồn tại. Giá trị là tên section trong **cùng file** (quan sát `Main` 177, `WndMain` 56, `ImgMain` 45, `MainHead` 46…).
- **Suy ra cha mặc định (phát hiện khi thực thi Task-10-01):** 27 file có `[Main]` nhưng control con **không** khai báo `._Parent` ⇒ engine gắn chúng vào cửa sổ chính. Parser mô hình hoá bằng cờ `implicit_parent` (**3.665** section trên corpus). Đây là hành vi **suy luận** (U1), đã ghi rõ trong `Task-10-01.md` §6.
- File **không có** `[Main]` ⇒ các section không cha là nhiều cửa sổ gốc độc lập (887 section thuộc nhóm này).
- `._prototype=<section>` — **24 lần**, dùng trong một file duy nhất (`0416_e4627a9b`): các nút `ImgKeyBack_1..N`, `ImgKey_N`, `TxtDescrib_N` khai báo `._prototype=ImgKeyBack_0`… ⇒ **kế thừa toàn bộ thuộc tính** từ section mẫu, chỉ ghi đè khoá khác.
- `._Comment` — **789 lần**: ghi chú tiếng Việt/Trung của người thiết kế (không hiển thị).

### 6.4. Thuộc tính hiển thị dùng chung (đếm toàn corpus)

| Khoá | Số lần | Ghi chú |
| :--- | ---: | :--- |
| `Height` / `Width` | 5.265 / 5.276 | |
| `Image` | 2.856 | đường dẫn `.spr` (GBK cho tên Trung) |
| `Frame` | 1.848 | chỉ số khung hình đầu |
| `Font` | 1.610 | cỡ chữ 12/13/14/15/16 |
| `Color` / `BorderColor` | 1.980 / 1.357 | `r,g,b` |
| `HAlign` / `VAlign` | 1.043 / 880 | 0=trái/trên, 1=giữa, 2=phải/dưới |
| `Up` / `Down` / `Over` | 594 / 1.155 / 1.106 | khung hình theo trạng thái chuột |
| `OverFrame` / `DisableFrame` | 987 / 1.125 | |
| `Strentch` | 374 | kéo giãn sprite theo kích thước |
| `Trans` | 190 | 0/1 (trong suốt) |
| `Moveable` | 1.784 | cho phép **kéo cửa sổ bằng chuột** |
| `MultiLine` | 213 | |
| `CheckBox` | 236 | nút dạng toggle |
| `Hide`, `Disable`, `Virtual`, `DummyWnd` | 116 / 154 / 40 / 32 | trạng thái/bản chất widget |

### 6.5. Thuộc tính theo từng lớp (observed — trích từ dữ liệu, dùng cho task spec)

| Lớp (`._WndType`) | Số lần | Bộ thuộc tính riêng (ngoài Left/Top/Width/Height/`._Parent`) |
| :--- | ---: | :--- |
| `WndImage` | 1.064 | `Image`, `Frame`, `Strentch`, `Trans`, `ShadowFileName`(50), `ImgType`, `PartType`, `FromSkill/ToSkill/LeadType/LevelRequire`(412 — cây kỹ năng), `AutoAglin`(43), `XAglinType/YAglinType`(35) |
| `WndText` | 956 | `$Text`, `Font`, `Color`, `BorderColor`, `HAlign`, `VAlign`, `MultiLine`, `$PrefixText`(71), `PrefixColor`(46), `MaxLen`(38), `Type`(31), `RowSpacing`(17), `Password`(6), `TabStop/TabIndex`, `SelectedTextBkColor`, `FocusBKColor(Alpha)`, `HelpTipIndex`, `ShortShow`, `LackColor`, `CantBuyColor` |
| `WndWindow` | 549 | `Moveable`, `SkillId/PlayerLevel/LevelInterval`(297), `Virtual`(31), `BGBtn`(20), `LayOut_*`, `MeshFile/MtlFile/AniFile/CameraPos`(mô hình 3D), `ShadowColor(Alpha)`, `PartType`, `EnableClickEmpty`, `MsgLineCount/MsgColor` |
| `WndLabeledBtn` | 479 | `$Label`, `Image`, `Up/Down/Over/OverFrame/DisableFrame`, `Font`, `Color`, `OverColor`, `BorderColor`, `OverBorderColor`, `LabelYOffset`, `CheckBox`(80), `CheckOver`(38), `CheckedColor`(114), `NoOverSound`(64), `SendHoldMsg`(51), `SuitID`(50), `Param`, `Trans` |
| `WndButton` | 464 | `Image`, `Up/Down/Over/OverFrame/DisableFrame`, `$Tip`, `Script`(48), `CheckBox`(83), `SendHoldMsg`(92), `IntervalX/IntervalY`, `_XCount`, `ShadowFileName`, `IgnoreClick`(2), `DisableColor` |
| `WndObjectBox` | 82 | `$Tip`(26), `BorderColor`, `Hide` — **ô chứa vật phẩm** |
| `WndLabeledButton` | 24 | Biến thể của `WndLabeledBtn` (cùng bộ khoá) — **hai tên cùng tồn tại trong dữ liệu** |
| `Jigsaw2` / `Jigsaw` | 22 / 2 | `Segment`(22), `AnchorX/AnchorY`, `Image` — widget ghép mảnh |
| `WndObjectMatrix` | 18 | `HUnits`, `VUnits`, `UnitBorder`, `HaveBgColor`, `Moveable`, `Hide` — **lưới ô** |
| `WndRichText` | 15 | `$Text`, `ScrollOffsetX`(8), `ScrollOffsetY`, `LeftAlign`, `Font`, `MultiLine`, `RowSpace` |
| `WndList` | 15 | `Font`, `Color`, `SelColor`, `SelBorderColor`, `SelItemBgColor`, `BorderColor`, `HighLight`, `HighLightColor`, `HighLightBorderColor`, `OffLineColor`, `RowSpace`, `MaxRoleNameSpaceLength`… |
| `WndScrollBar` | 11 | `Type`, `PageSize`, `Min`, `Max`, `SlideBegin`, `SlideEnd` |
| `WndPrefixText` | 8 | `$PrefixText`, `PrefixColor`, `PrefixBorderColor`, `$Text` |
| `WndImageEffect` | 5 | `Penetrable`(3) — nhận click xuyên qua |
| `WndScrollPanel` | 4 | `WheelDelta` (mặc định 120), `Image` |
| `WndEdit` | 4 | `Type`, `MaxLen`, `Color`, `BorderColor`, `$Text`, `Font` |
| `WndHelpButton` | 3 | `Image`, `Over/Down/OverFrame/DisableFrame`, `$Tip` |
| `WndProcess` | 3 | `Image`, `Frame`, `Strentch`, `ShowLabel` — thanh tiến trình |
| `WndNpcView` | 2 | `_ModuleOffsetX/_ModuleOffsetY/_ModuleScale`, `Up/Down/Over` — khung xoay mô hình NPC |
| `WndRoomMatrix` | 1 | `HUnits`, `VUnits`, `UnitBorder`, `LockImg` |
| `RichTextBox` | 1 | `MultiLine`, `$Text`, `ScrollOffsetX` |

**Phân bố hành vi đo lại bằng code (Task-10-05, 2026-11-08) — 5.657 widget:**

| Hành vi | Số | | Hành vi | Số |
| :--- | ---: | :--- | :--- | ---: |
| `Window` (gồm section **không** có `._WndType`) | 2.502 | | `Jigsaw` | 24 |
| `Image` (`WndImage`+`Bg`+`Effect`) | 1.066 | | `RichText` | 16 |
| `Button` (6 lớp nút) | 964 | | `List` | 15 |
| `Text` | 937 | | `ScrollBar` | 11 |
| `ObjectGrid` (Box/Matrix/RoomMatrix) | 101 | | `PrefixText` | 8 |
| | | | `Edit` / `ScrollPanel` / `Progress` / `ModelView` | 4 / 4 / 3 / 2 |

Số khác: **2.622** widget có sprite (287 `Strentch=1`, 3 `Penetrable`); **1.313** lệnh chữ (**22.007** ký tự); **2** widget dùng `_ImageNN` (**12** khung); **8** rich-text có nội dung.

> **Quan trọng:** số `Window` (2.502) lớn hơn hẳn `WndWindow` khai báo (549) vì **mọi section thiếu `._WndType` đều mặc định `WndWindow`** (parser Task-10-01 + 1 `._WndType` rỗng). Đây là lý do `[PetViewBgs]` (dùng `_ImageNN`) vẫn là `Window` — xem U20.

> **Quan trọng (derived):** `WndEdit` chỉ có 12 khoá riêng và **kế thừa toàn bộ `WndText`** (`Password`, `MaxLen`, `TabStop`, `SelectedTextBkColor` xuất hiện trong khối `WndText`) ⇒ trong Rust nên thiết kế `TextWidget` là **base**, `EditWidget` **mở rộng** (hoặc dùng composition `TextField`).
> Tương tự `WndLabeledBtn`/`WndLabeledButton` là **cùng một lớp với 2 bí danh**; `WndScrollPanel`/`WndScrollBar`/`WndList` chia sẻ mô hình cuộn.

### 6.6. Layout Engine (observed)

| Khoá | Số lần | Giá trị đo được |
| :--- | ---: | :--- |
| `UseLayout` | 51 | `1` (45) / `0` (6) |
| `LayOut_Type` | 63 | **`Dock` 37**, **`Stack` 20**, `Canvas`/`canvas` 5 |
| `LayOut_Orientation` | 22 | `Horizontal` 11, `Vertical` 9 (không phân biệt hoa/thường) |
| `LayOut_Padding` | 52 | CSV 4 số (`1,1,1,1`, `30,30,30,5`) |
| `LayOut_Margin` | 54 | CSV 4 số (`0,2,0,0`) |
| `LayOut_LastChildFill` | 37 | `1` |
| `LayOut_HAlignment` / `LayOut_VAlignment` | 16 / 19 | `Stretch`… |
| `LayOut_Dock` | 26 | giá trị dock |
| `AutoAglin` | 124 | `1` 119 / `0` 5 |
| `XAglinType` / `YAglinType` | 94 / 97 | `0`..`3` |
| `Strentch` | 374 | `1` 372 / `0` 2 |
| `FollowMove` / `FollowSize` | 4 / 3 | CSV (`1,1`) |
| `DummyWnd` / `Virtual` | 32 / 40 | widget không vẽ / ảo |

**Phát hiện khi thực thi Task-10-03 (derived):** bộ khoá layout trùng khớp **WPF panel** —
`LayOut_Type` = `DockPanel`/`StackPanel`/`Canvas`; `LayOut_LastChildFill`, `LayOut_Dock`
(`Top/Left/Right/Bottom`), `LayOut_Orientation`, `LayOut_HAlignment/VAlignment`
(`Left/Center/Right/Stretch`, `Top/Center/Bottom/Stretch`) đúng như `System.Windows.Controls`.
Đặc biệt: `UseLayout=1` và `LayOut_Type` **không bao giờ xuất hiện cùng một section**
(45 section chỉ có `UseLayout`; 62 section chỉ có `LayOut_Type`) ⇒ đây là **hai cơ chế độc lập**,
`UseLayout` không bật layout engine (xem U16). Container lồng nhau có thật trong dữ liệu
(file `0x6890F23A`: Dock chứa một khối Canvas).

### 6.7. Đa độ phân giải (observed)

| Khoá | Số lần |
| :--- | ---: |
| `Left_1024` / `Top_1024` | 29 / 26 |
| `Left_1280` / `Top_1280` | 27 / 26 |
| `Left_1920` / `Top_1920` | 17 / 17 |

⇒ Layout gốc hỗ trợ **ghi đè toạ độ theo 3 độ phân giải** (1024/1280/1920). Client chạy 2560×1440 nhưng dữ liệu chỉ có tới 1920 ⇒ **derived**: công thức chọn mốc gần nhất/scale, cần chốt ở Task-10-03 (đối chiếu ảnh chụp).

### 6.8. Trường hợp biên phát hiện được (bắt buộc parser phải chịu)

| # | Hiện tượng | Ví dụ | Xử lý đề xuất |
| :-: | :--- | :--- | :--- |
| E1 | Khoá gõ sai chính tả vẫn tồn tại trong dữ liệu | `Heigh=23` (`[Book]`, 31 lần) | Bỏ qua + cảnh báo `UnknownKey` |
| E2 | `._WndType` **rỗng** hoặc dính giá trị khác | `._WndType=` rỗng: **1** mẫu thật (đo khi thực thi Task-10-01). Dòng `._WndType=Left=550` **không tồn tại** — đó là lỗi script thống kê cũ (đính chính §11) | Rỗng ⇒ `WndWindow` + warning; giá trị chứa `=` ⇒ `Unknown` + warning (chỉ có trong test tổng hợp) |
| E3 | Khoá bị vô hiệu bằng `#` | `#Image=`, `#$Text=` | Bỏ qua hoàn toàn (không ghi đè prototype) |
| E4 | Thứ tự section không đảm bảo cha trước con | `._Parent` trỏ tới section khai báo **sau** | Parse 2 lượt: thu thập hết rồi mới nối cha-con |
| E5 | `._Parent` trỏ tới tên không tồn tại | cần đo thêm (Task-10-01) | Gắn vào root + warning |
| E6 | Trùng tên section trong một file | cần đo thêm | Warning, lấy section cuối |
| E7 | Chuỗi trộn GBK (đường dẫn Trung) + TCVN3 (chữ Việt) **trong cùng file** | `ui.pak` entry `0x3fe8b771` | Dùng `jx2_text::decode_mixed(LineLevel)`; **giữ raw byte** cho `Image=` để băm đường dẫn |
| E8 | Giá trị chứa `;` (chú thích dán sau giá trị, kể cả tab) | `Moveable=0\t;Không cho kéo chuột` | Cắt tại `;` đầu tiên **chỉ khi** khoá không thuộc `$Text/$Tip/$Label/Script` |
| E9 | Số thực/âm | `Left=-3`, `Top=-13` | Dùng `i32` |
| E10 | Giá trị CSV không đồng nhất độ dài | `LayOut_Padding=30,30,30,5` | Parser CSV tổng quát 1..4 |

---

## 7. Danh Mục Lớp Điều Khiển (RTTI trong bộ nhớ tiến trình — observed)

Trích **3.673 tên RTTI** duy nhất từ dump; trong đó **249 lớp `KUi*`** và **67 tên liên quan `*Wnd*`**.

### 7.1. Lớp widget `KWnd*` (56 tên — khớp "57 lớp" trong tài liệu FEAT-10)

```
KWndWindow        KWndButton        KWndButtonList    KWndLabeledButton KWndFlashLabeledButton
KWndPureTextBtn   KWndText          KWndTextLenT<0,0xCA>/<0,0xBAA>/<0,0xCAA>/<0,0xEAA>/<0,0xFA>
KWndPrefixText    KWndPrefixText32  KWndImage         KWndImageBg       KWndImageEffect
KWndImage_Piece   KWndInvisibleBoundaryImage        KWndMovingImage   KWndShadow
KWndShadowMaskValueImage          KWndValueImage     KWndPicFrameShadow
KWndEdit          KWndEditLenT<0,0xCA>              KWndIE           KWndList
KWndList2         KWndList3         KWndListTong      KWndStackList     KWndScrollTreeList
KWndTreeList      KWndTreeItem      KWndMessageListBox KWndDropDownList KWndPopupButtonList
KWndPopupButtonMenu               KWndObjectBox     KWndObjectMatrix  KWndRoomMatrix
KWndPage          KWndPageSet       KWndScrollBar     KWndScrollPanel   KWndChessBoard
KWndChessInfo     KWndModel         KWndModel_Dice    KWndNpcView       KWndProcess
KWndProcessShadowMask             KWndEffect        KWndFadeOutText   KWndShowAnimate
KWndJigsaw        KWndJigsawSingle  KWndHelpButton    KWndMsgPeeker     KWndDefaultHelpResponder
KWndTypeManager   KWndHelpCenterData
```

Hạ tầng (không phải widget): `KWndTypeManager` (đăng ký lớp), `KWndMsgPeeker` (+`TWndMsgPeeker<>`), `TWndTipBinder<>`, `KWndDefaultHelpResponder`, `KWndHelpCenterData`, shell `KDawnUiShell`/`UIDawnUiShell`, `KMyWndImage`, `KReconnectWnd`.

### 7.2. Lớp `KUi*` — **249 lớp** (khớp con số 249 màn hình trong tài liệu)

Ví dụ (đầy đủ trong dump): `KUiBag`, `KUiEquipPad`, `KUiChatCentre`, `KUiESCDlg`, `KUiSysNoticeWnd`, `KUiNvnRoom`, `KUiMissionAward`, `KUiBookAppendix`, `KUiHealthGame`, `KUiRoleStatusVirtualWnd`, `KUiInputDynamicPassword`, `KUiGetMoneyWndEdit32`, `KUiNumberWndEdit32`, `KUiSetNewPasswordWndEdit32`…

### 7.3. Tên file mã nguồn gốc còn trong ảnh (observed)

```
\ui\uicase\UiRegDialogData.cpp      (KUiRegAwardData::LoadConfig)
\ui\uicase\UiSecretSkillPad.cpp     (KUiBookAppendix::OnLoadScheme)
```

⇒ Cây nguồn gốc của tầng UI là `ui/` + `ui/uicase/` (áp dụng cho FEAT-15). Các module gameplay khác: `\Src\Charm\`, `\Src\Item\gem\`, `\Src\Skill\SkillAdjust\`, `\Src\Team\`…

---

## 8. Bằng Chứng Mã Máy (ảnh đã unpack — observed)

### 8.1. Bảng literal tên lớp & khoá INI

| Chuỗi | VA trong ảnh | Ghi chú |
| :--- | ---: | :--- |
| `WndScrollBar` | `0x0088A628` | literal dùng trong dispatcher `._WndType` |
| `WndList` | `0x0088A638` | |
| `WndPureTextBtn` | `0x0088A640` | |
| `WndLabeledBtn` | `0x0088A650` | |
| `WndButton` | `0x0088A660` | |
| `WndText` | `0x0088A66C` | |
| `WndImage` | `0x0088A674` | |
| `WndWindow` | `0x0088A680` | |
| `._Parent` | `0x0088A730` | |
| `._WndType` | `0x0088A73C` | |
| `_prototype` | `0x0088AB85` | |
| `LayOut_Type` | `0x0088AA9C` | |
| `UseLayout` | `0x0088AAE0` | |
| `KWndWindow` (RTTI) | `0x008FB6D0` | |

- **`._Parent`**: 19 lần xuất hiện, 2 con trỏ căn lề 4 → **2 site `push 0x0088A730`** trong code (`68 30 A7 88 00`), mỗi site thuộc một hàm parse layout khác nhau (`0x00676D84`, `0x0073C8A4`).
- **`._WndType`**: 20 lần, 4 con trỏ căn lề 4 → **4 site** (`0x00647C84`, `0x0071D110`, `0x0071F9E4`, `0x0071FE84`).
- Các tên lớp (`WndButton`, `WndLabeledBtn`, `WndWindow`, `WndScrollBar`) xuất hiện dưới dạng `push imm32` ngay cạnh lệnh so sánh chuỗi ⇒ **dispatcher so khớp tên lớp bằng so khớp chuỗi trực tiếp**, không phải bảng ảo duy nhất (derived).

### 8.2. Chuỗi định dạng đường dẫn & thông điệp

| Chuỗi (GBK, hiển thị dạng đọc được) | VA | Ý nghĩa |
| :--- | ---: | :--- |
| `\ui\<…>.ini` (đoạn giữa là byte GBK) | `0x0088A6F0` | Format nạp layout; **tên thư mục là chữ Trung** |
| `\ui\common\portrait_list.ini` | `0x0088A00C` | |
| `\UserData\uiCommon.ini` | `0x0088A070` | |
| `\Ui\Setting.ini`, `UiConfig.ini` | `0x0088A374` | Cấu hình UI toàn cục |
| `\Ui\DefaultMessage.ini` | `0x0088E494` | |
| `\ui\Icons.ini` | `0x0088DA88` | |
| `\ui\common\role_resource.ini` | `0x00889BD?` / `0x0088D05C` | |
| `\ui\common\url_setting_vn.ini` | `0x0088CBBC` | |
| `\ui\common\help\help_tips.txt` | `0x0088C6B8` | |
| `\ui\common\task.F11_right.txt` | `0x0089543C` | |
| `\ui\common\maps\map_list.ini` | `0x00896E70` | |
| `\Ui\autoexec.lua` | `0x0088BC6C` | Kịch bản khởi tạo phím (FEAT-18) |
| `Rect:%d,%d-%d,%d` | `0x0088AC…` | Log layout (derived) |
| `Pos:%d,%d,Size:%d,%d` | `0x0088AC…` | Log layout (derived) |

### 8.3. Giới hạn hiện tại

- **Chưa decompile** được hàm: Ghidra import thành công nhưng truy vấn sâu bị **timeout phía MCP client** (§10-U6). Vì vậy các kết luận về *thuật toán* hit-test, z-order, drag-drop, blink của caret… hiện là **inferred**, phải kiểm chứng trong lúc làm task.

---

## 9. Bằng Chứng Runtime Khác (observed)

| Quan sát | Giá trị |
| :--- | :--- |
| Tiêu đề cửa sổ | `Jx2 Shiina Offline by Eopi ()` |
| Kích thước | 2560×1440 (fullscreen), `WorkingSet` ≈ 219-338 MB |
| Nút trên màn hình tiêu đề | *Bắt đầu*, *Thoát*, *Đăng ký*, *Nạp thẻ*, *Trang chủ* — đúng mô hình `WndLabeledBtn` (`Image` nền `.spr` + `$Label`) |
| Chữ tiếng Việt có dấu | Hiển thị đúng ⇒ tầng text (FEAT-08) + DawnUI phối hợp tốt với TCVN3 |
| `config.ini` | `PaintFps=100`, `max_batched_quad_count=4096`, `word_wrap=1`, `text_justification=0` |
| Tiến trình phụ | Khi chạy có thể sinh `logs/`, `UserData/`, `minidump/` (client tự ghi) |

---

## 10. Điều Chưa Biết & Kế Hoạch Kiểm Chứng

| ID | Điều chưa biết | Mức tin cậy hiện tại | Cách kiểm chứng (task) |
| :-- | :--- | :--- | :--- |
| **U1** | Thứ tự duyệt **hit-test / z-order**: duyệt con cuối→đầu? widget `Virtual`/`DummyWnd` có nhận chuột? *(đã cài theo suy luận ở Task-10-02: z-order = thứ tự khai báo, duyệt ngược; `Hide/DummyWnd` chặn cả cây, `Virtual/Disable/Penetrable` chỉ chặn bản thân)* | inferred (đã cài, chưa đối chứng) | Task-10-10: so khớp hành vi bằng ảnh chụp khi click; nếu cần: decompile `KWndWindow` trong `z_unpacked.exe` bằng Ghidra (script §12.3) |
| **U2** | Chi tiết **drag-drop vật phẩm**: ngưỡng bắt đầu kéo, ảnh ghost, huỷ khi thả ngoài, kéo giữa 2 ma trận khác nhau. *(kéo **cửa sổ** `Moveable` đã cài ở Task-10-02 — không ngưỡng, theo delta chuột)* | inferred | Task-10-09: dựng mô hình + đối chiếu hành vi client thật (quay màn hình F4) |
| **U3** | **WndEdit**: chu kỳ nhấp nháy caret, phím tắt chọn/xoá, `Type` nghĩa là gì (số/chữ/mật khẩu?) | inferred | Task-10-07: đối chiếu ô đăng nhập client thật; đo blink bằng chụp liên tiếp |
| **U4** | Công thức **thumb** của `WndScrollBar` (`Min/Max/PageSize/SlideBegin/SlideEnd`) | inferred | Task-10-08: đo bằng dữ liệu thật + so sánh vị trí thumb trên ảnh chụp F3 |
| **U5** | **Tên entry `ui.pak`** (index chỉ có hash). Đã thử 200+ mẫu `\ui\ui32\<tên>.ini` (ASCII + ~50 tên Trung) → **0 hit**; `\ui\common\*.ini` (ASCII) thì có trong code nhưng **không kiểm tra được** vì chưa biết tên chính xác | unknown | Task-10-10: hook `CreateFile`/hash bằng Frida **hoặc** đoán theo `\ui\<category>\<name>.ini` với danh mục Trung lấy từ string trong ảnh |
| **U6** | Decompile hàm DawnUI | blocked tạm thời | Mở `z_unpacked.exe` bằng Ghidra **local headless** (script §12.3) hoặc tăng deadline client; phân tích `0x00647C84` (parse `._WndType`), `0x00676D84`/`0x0073C8A4` (parse `._Parent`) |
| **U7** | Tên file âm thanh click/hover (`NoOverSound` tắt gì?) | inferred | Task-10-06: quét `sound.pak` + hook; dữ liệu `[Sound] CoureSound=\Sound\sound_i013.wav` cho thấy SFX khai báo trong chính file layout |
| **U8** | `PartType`, `FromSkill/ToSkill/LeadType/LevelRequire` (412 lần) thuộc cơ chế cây kỹ năng (WndImage) | unknown | Không thuộc phạm vi FEAT-10 (thuộc FEAT-13/15) — chỉ cần parser **không làm hỏng** dữ liệu |
| **U9** | Thứ tự 4 số của `LayOut_Padding`/`LayOut_Margin` | inferred — **giả thuyết đã chọn**: `Left,Top,Right,Bottom` (Thickness kiểu WPF, vì toàn bộ API layout trùng tên WPF panel); Task-10-03 đã cài + test | Task-10-10: đối soát ảnh chụp màn hình có `Padding=30,30,30,5` |
| **U10** | Nghĩa `XAglinType`/`YAglinType` (0..3) | inferred — **giả thuyết đã chọn**: 0=Trái/Trên, 1=Giữa, 2=Phải/Dưới, 3=Stretch; Task-10-03 đã cài | Task-10-10: đối soát ảnh các cửa sổ cây kỹ năng (dùng nhiều `AutoAglin`) |
| **U11** | `Strentch=1` (372 lần) nghĩa là gì | inferred — **không phải layout**: engine bỏ qua; giả thuyết là kéo giãn UV của 1 khung `.spr` theo khung widget. Task-10-04 đang phủ UV toàn khung, **chưa đối chứng** | Task-10-10: đối soát ảnh chụp khi so với client gốc |
| **U12** | `Trans` (190 lần) nghĩa là gì (alpha đều? colorkey?) | unknown — Task-10-04 **giữ tint trắng đục** để không làm sai màu | Task-10-10: so ảnh crop vùng có `Trans=1` |
| **U16** | Ý nghĩa `UseLayout=1` (45 section, **không bao giờ** đi cùng `LayOut_Type`) | unknown | Task-10-15 (FEAT-15) khi dựng màn hình cụ thể; engine hiện chỉ ghi nhận cờ |
| **U17** | **Khoảng trắng trong chuỗi hiển thị là có nghĩa** (77 giá trị có space đầu, 156 có space cuối trên 3.095 khoá `$`) | observed — Task-10-04 sửa parser để **giữ nguyên** space của `$…` | Đã sửa + test; không cần kiểm chứng thêm |
| **U18** | Ngữ nghĩa `_ImageSpeed=5` (2 section, 12 khung `_ImageNN`) | unknown — Task-10-05 tạm hiểu là **ms/khung**, nhưng 5 ms ⇒ 200 fps (vô lý) ⇒ có thể là tick 50 ms hoặc hệ số chia | Task-10-10: quay video/so 2 khung liên tiếp trên client thật |
| **U19** | `Frame=255` (257 mẫu; 218 trên nút) là **sentinel "không có khung"** hay khung thật? | unknown — Task-10-05 **giữ nguyên** giá trị, chỉ kẹp theo `sprite.frame_count()`; các giá trị lớn khác (179/184/185/192/197/198/202/233/254) chắc chắn là khung thật | Cần kiểm tra `frame_count()` của đúng các `.spr` đó; nếu < 256 ⇒ 255 là sentinel |
| **U20** | `_ImageNN` xuất hiện ở section **không** khai báo `WndMovingImage` (ví dụ `[PetViewBgs]` không có `._WndType`) | observed — Task-10-05 dò `_ImageNN` cho **mọi** lớp có sprite thay vì dựa vào lớp | Đã sửa; giữ làm quy tắc |
| **U21** | Chu kỳ lặp `SendHoldMsg` (`SendMsgInterval`) | observed — giá trị thật: 1000 (3), 2000 (2), 3000 (16), 10000 (21), 15000 (1), 0 (1); **không** có 100 như giả thuyết ⇒ Task-10-06 dùng mặc định **1000 ms** khi thiếu | Đã dùng; Task-10-10 đo lại bằng client thật nếu có thể |
| **U22** | `Over` và `OverFrame` cùng tồn tại và **khác nhau** (`[Confirm]` của `0x002F184F`: `Over=1`, `OverFrame=2`, `Down=1`) — cái nào là khung hover thật? | unknown — Task-10-06 ưu tiên `Over` ⇒ hover trùng khung `Down` | Cần ảnh chụp trạng thái hover của client gốc (Task-10-10) |
| **U23** | Widget **không tương tác** che nút thì click có xuyên qua? | observed qua lỗi thật (layout `0x8EFD473E [btnHelp]` không bấm được) ⇒ Task-10-06 thêm `hit_test_interactive`: chỉ widget `INTERACTIVE` mới nhận chuột | Đã sửa; cần đối chứng hành vi `ClickEmpty`/`EnableClickEmpty` ở Task-10-10 |
| **U24** | `$Text` của `WndEdit` là **nội dung ban đầu** hay **placeholder** (gợi ý)? | unknown — 2/4 ô thật có `$Text="Nhập tên chiến đội"` (giống gợi ý), 1 ô có `$Text=test` (giống nội dung mẫu). Task-10-07 tạm coi là **nội dung ban đầu** | Cần 1 ảnh chụp màn hình có ô nhập **trống** để chốt (Task-10-10) |
| **U3** | Chu kỳ nháy caret của `WndEdit` | unknown — Task-10-07 dùng **500 ms** (giả thuyết, giống Windows) | Đo bằng 2 ảnh chụp liên tiếp client gốc (Task-10-10) |
| **U4** | `SlideBegin/SlideEnd` của `WndScrollBar` là toạ độ tuyệt đối hay tương đối trong widget? | **Đã chốt (Task-10-08): tương đối trong widget.** Bằng chứng: **11/11** scrollbar thật có `slide_end ≤ chiều cao widget` (ví dụ `0x76CBE8C8 [scrollListData]` cao 216, slide `7..210`) | Không cần kiểm chứng thêm |
| **U4b** | Đơn vị `WheelDelta` (dữ liệu `12`, tài liệu gốc "mặc định 120") | unknown — Task-10-08 để cấu hình được, 1 nấc wheel = 1 đơn vị | Task-10-10: cuộn bằng bánh lăn trên client thật, đếm số dòng dịch |
| **U26** | `Type` của `WndScrollBar` (1/2) là trục nào? | unknown — tạm coi `Type=2` = ngang, còn lại dọc; dữ liệu chưa có thanh ngang | Cần layout có scrollbar ngang (thanh trượt dưới) để đối chiếu |
| **U27** | Điểm rơi đúng **khe** giữa hai ô (`UnitBorder`) của `WndObjectMatrix` thì thuộc ô nào? | unknown — Task-10-09 trả `None` (không đoán ô gần nhất) | Quay màn hình F4 gốc, thả vật phẩm đúng khe, xem ô nào sáng |
| **U2** | Ngưỡng kéo, alpha ghost, hành vi thả ngoài của drag-drop | unknown — Task-10-09 dùng **4 px**, alpha **200**, thả ngoài = huỷ an toàn (theo mô hình giả thuyết) | Cần quay màn hình F4 gốc; chưa đối chứng ⇒ không được nói "khớp 100%" |
| **U28** | Bấm vào **rãnh** (không phải thumb) của `WndScrollBar` thì cuộn bao nhiêu? | unknown — Task-10-10 chọn **1 trang** (`PageSize`) | Quay client gốc, bấm rãnh, đếm dòng dịch |
| **U29** | ~~Mất dấu tiếng Việt ở `0x76CBE8C8`~~ | **ĐÍNH CHÍNH: không phải lỗi.** Phóng to 5× ảnh render cho thấy "Tổng hạng"/"Thuyết minh" đúng dấu; glyph bitmap 6 px của `ổ` trông giống `?` ở tỉ lệ 1:1 | Đã rút kết luận; không cần hành động |
| **U30** | Tiêu đề cột xếp hạng chỉ hiện 1 glyph `T` | **RESOLVED 2026-11-08.** Byte gốc `54 AA 6E` là TCVN3 (`0xAA`='ê'); GBK đọc `AA 6E` thành `猲` và ăn mất `n`; `looks_like_gbk_text` lại coi `T猲` là tiếng Trung (cjk 4/8) ⇒ font thiếu U+7332 ⇒ chỉ vẽ `T` | Đã sửa heuristic (yêu cầu cụm CJK ≥ 2 hoặc không có Latin); thêm 3 unit test; ảnh `ranking_headers_after_fix.png` |
| **U15** | `WndPageSet`/`WndPage`: tab F3 dựng thế nào? | **observed: 0/3.705** section trong `ui.pak` ⇒ tab do code C++ tạo bằng tay | API `PageSetModel` đã có; nối dữ liệu thật ở FEAT-15 |
| **U25** | Vì sao màn hình `0xEDFA442B` ("Nhập mật mã động thái") có **chữ chồng lên nhau**? | **observed — không phải lỗi engine.** Đo hình học: `[Description]` là `WndText` `Top=50, Height=100, MultiLine=1`; text của nó (**191 ký tự**, 1 `<enter>`) giãn thành **6 dòng × 12 px = 72 px** ⇒ chiếm `y 60..132`. Các nhãn `[LastError]` (abs `y 130..150`) và `[Series]` (abs `y 151..171`) nằm **bên trong** khung đó (dữ liệu đặt vậy). `Height=100` ≈ chỗ cho 8 dòng ⇒ **tác giả dữ liệu dự định bật wrap**; các nhãn này là **nhãn động** (chỉ hiện khi có lỗi/số thứ tự) nên bình thường không cùng hiện | Demo của ta vẽ **tất cả** trạng thái cùng lúc vì chưa chạy logic game ẩn/hiện ⇒ thấy chồng. Cần 1 ảnh chụp client gốc ở màn hình này để xác nhận nhãn bị ẩn (Task-10-10) |

---

## 11. Đính Chính So Với Tài Liệu Cũ

| Ngày | Kết luận cũ (trong tài liệu) | Sự thật đo được | Nguồn |
| :--- | :--- | :--- | :--- |
| 2026-11-07 | `FEAT-15` liệt kê đường dẫn `Ui/ui32/f3_attrib.ini`, `Ui/ui32/base.ini`, `Ui/ui32/login.ini`… | **Không tồn tại** trong `ui.pak`: băm của `\ui\ui32\base.ini` = `0xA6482042` **không có** trong index. Tên thật có dạng `\ui\<thư mục tiếng Trung>\<tên>.ini` (string trong `z.exe`) | §6, §10-U5 |
| 2026-11-08 | Đếm thô 3.705 lần `._WndType` được hiểu là "số lần xuất hiện = số section" và `._Parent` 1.148 là "số liên kết resolve được" | Parser chốt lại **theo section**: **3.705** section khai báo `._WndType` (khớp), **1.104** liên kết `._Parent` resolve được + **32** `ParentNotFound`; 14 dòng `#._WndType` bị vô hiệu đúng quy tắc | `Task-10-01.md` §7.2, `tests/real_ui_pak_tests.rs` |
| 2026-11-08 | Dữ liệu có 1 dòng `._WndType=Left=550` | **Không có** — quét lại đúng ranh giới dòng: 0 mẫu lỗi cú pháp; chỉ có 1 `._WndType=` **rỗng** | `Task-10-01.md` §7.4 |
| 2026-11-08 | (chưa biết) quan hệ cha khi file không khai báo `._Parent` | 27 file `[Main]` không có `._Parent` cho control con ⇒ engine suy ra cha = `[Main]`; parser cài `implicit_parent` (3.665 section) | `Task-10-01.md` §6 |
| 2026-11-07 | `FEAT-10` nói "57 lớp kế thừa `KWndWindow`" | Đúng **~57**: đo được **56 tên `KWnd*`** + template `KWndTextLenT<>`/`KWndEditLenT<>` | §7.1 |
| 2026-11-07 | `ui.pak` chỉ chứa layout UI | Thực tế **243/491 entry là văn bản/cấu hình** (nhiệm vụ, mô tả), 221 entry mới là layout | §6.1 |
| 2026-11-07 | (chưa ai nói) `_prototype` | Tồn tại cơ chế **kế thừa section mẫu** (`._prototype`) — 24 lần | §6.3 |

---

## 12. Phụ Lục Tái Lập

### 12.1. Dump & giải mã `ui.pak`

```powershell
# Crate nháp (ngoài repo) dùng chính jx2-vfs/jx2-text của workspace
cargo run --release -q -- "…\data\ui.pak" "$env:TEMP\jx2re-ui"
# → 491 file <index>_<hash>.bin + _manifest.tsv (index, hash, size)
```

### 12.2. Dựng lại PE đã unpack (giả mã Python, đã chạy)

```python
# 1) memory map từ Memory64ListStream của minidump
ranges = parse_memory64(dump)                 # [(va_start, size, file_offset)] sorted
# 2) đọc header PE của file trên đĩa; ImageBase = 0x400000
hdr = memory_bytes(image_base, size_headers)
# 3) với mỗi section: raw = memory_bytes(image_base + RVA, VirtualSize)
out = bytearray(0x1000); out[:len(hdr)] = hdr
for sec in sections:
    mem = memory_bytes(image_base + sec.rva, sec.vsize)
    out += align(out, 0x1000); start = sec.rva
    out[start:start+len(mem)] = mem
    write_u32(section_header, +16, len(mem))   # SizeOfRawData
    write_u32(section_header, +20, start)      # PointerToRawData (file offset == RVA)
```

### 12.3. Decompile (việc còn lại — Task-10-10/U6)

```powershell
# Ghidra headless local (đã cài: C:\Ghidra\ghidra_12.1.4_PUBLIC)
& "C:\Ghidra\ghidra_12.1.4_PUBLIC\support\analyzeHeadless.bat" `
  "$env:TEMP\ghidra_proj" feAT10 -import "$env:TEMP\z_unpacked.exe" `
  -postScript ExportFunctions.py
# Sau đó tìm xref tới 0x0088A73C (._WndType) / 0x0088A730 (._Parent)
```

---

## 13. Kết Luận Cho Bước 4 (Plan Review)

1. **Đủ dữ liệu để đặc tả** parser + widget tree + layout engine + toàn bộ control dùng trong dữ liệu (21 lớp thật, 23 giá trị `_WndType`).
2. **Chưa đủ để đặc tả chính xác 100%** ngữ nghĩa runtime (hit-test, drag-drop, caret, thumb) ⇒ các task tương ứng phải bao gồm **bước kiểm chứng hành vi** và ghi rõ giả thuyết.
3. Tài liệu FEAT-10 gốc (6 task, 30 h) **quá thô** so với khối lượng thực tế: cần **10 task (~44-48 h)** vì phải làm thêm layout engine, render pipeline, list/scrollbar, shell/loader và đối soát hình ảnh.
