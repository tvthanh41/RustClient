# Evidence: ASF Font 3+5-Bit RLE, Baked-In Border Channel, and Ink Metrics Parity

- **Binaries:**
  - `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` — 1,379,840 bytes — SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Archive:** `D:\Games\Volam\Client-2021-Offline-Original\data\font.pak` — 9,835 bytes — 3 `ASF\0` fonts (`0x0c4a456c` 27,747 B, `0x310f02b4` 19,483 B, `0x32e8e588` 22,905 B)
- **Date:** 2026-12-14
- **Confidence:** observed (`represent3.dll` + `z_unpacked.exe` disassembly + Rust source + screenshot inspection)
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x1000c130 --stop-address=0x1000c215 represent3.dll`
  - `objdump -d -M intel --start-address=0x1002d360 --stop-address=0x1002d4e0 represent3.dll`
  - `objdump -d -M intel --start-address=0x1000d480 --stop-address=0x1000d510 represent3.dll`
  - `objdump -d -M intel --start-address=0x1000d620 --stop-address=0x1000d875 represent3.dll`
  - `objdump -d -M intel --start-address=0x00689f90 --stop-address=0x00689fe3 z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x0068a33b --stop-address=0x0068a36d z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x0068b398 --stop-address=0x0068b3f5 z_unpacked.exe`
- **Used by:** TASK-22-91, R-16A, TASK-08-10-01, TASK-08-10-04

## 1. Legacy ASF RLE Decoder (`represent3.dll` `0x1000c130..0x1000c210`)

The ASF glyph RLE unpacker at `0x1000c130` takes `(fg_value=[ebp+0x8], border_value=[ebp+0xc], dst=[ebp+0x10], ...)` and decodes each byte using a **3-bit class + 5-bit run length** split (NOT 4+4):

| VA | Instruction | Meaning |
| :--- | :--- | :--- |
| `0x1000c1b8` | `mov al, BYTE PTR [esi]` | Read next RLE byte |
| `0x1000c1bd` | `shr ebx, 0x5` | **`class = byte >> 5`** (top **3 bits**, range `0..=7`) |
| `0x1000c1c0..0x1000c1c8` | `or ebx, ebx` / `jne 0x1000c1d6` | If `class == 0` (`0x00..0x1F`): skip `byte` (`0..=31`) transparent pixels |
| `0x1000c1d6` | `and eax, 0x1f` | **`run_len = byte & 0x1F`** (bottom **5 bits**, range `0..=31`) |
| `0x1000c1db..0x1000c1e5` | `cmp ebx, 0x7` / `jl 0x1000c1f6` / `mov eax, [ebp+0x8]` | If **`class == 7`** (`0xE0..0xFF`): write `run_len` pixels of **`fg_value`** |
| `0x1000c1f6..0x1000c1f9` | `mov eax, [ebp+0xc]` / `rep stos` | If **`class in 1..=6`** (`0x20..0xDF`, in `font.pak` `0x80..0x8F` → `class == 4`): write `run_len` pixels of **`border_value`** |

Note: `represent3.dll` (`0x1000c1c4..0x1000c1fc`) uses `run_len = byte & 0x1F` verbatim with **no `0 => 16` substitution** (under 3+5-bit decoding, a 16-pixel transparent skip is encoded directly as `0x10`, whereas `run_len == 0` makes zero cursor progress).

## 2. Legacy 3-State Glyph Atlas Encoding (`0x1002d360`, `0x1000d480`, `0x1000d7ea`)

1. **ASF Rasterize (`0x1002d3ee..0x1002d474`)**:
   - Zero-fills the `u16` glyph buffer `[this+0xe0]` (`memset(..., 0, ...)` at `0x1002d404..0x1002d410`).
   - Calls `0x1000c130` (`0x1002d468..0x1002d46c`) with `push 0x1` (`border_value = 1`) and `push 0x2` (`fg_value = 2`).
   - Result in `[this+0xe0]`: `0` = transparent, `1` = baked-in 1px border, `2` = solid 1px foreground stroke.
2. **GPU Texture Upload**:
   - **A8/L8 path (`0x1000d7ea..0x1000d86f`)** and **A4R4G4B4 path (`0x1000d480..0x1000d506`)** map the 3 states identically to the GDI 8-neighbor outline path (`0x1000d63f..0x1000d7e5`):

| Unpacked Value | Semantic | A8/L8 Texel (`0x1000d855..0x1000d868`) | A4R4G4B4 Texel (`0x1000d4e2..0x1000d501`) |
| :---: | :--- | :---: | :---: |
| `0` | Transparent background | `0x7F` | `0x7777` |
| `1` | **Baked-in 1px border / outline** | **`0x00`** | **`0x0000`** |
| `2` | **Solid 1px foreground stroke** | **`0xFF`** | **`0xFFFF`** |

In the original client screenshots (`character selection original.jpg`), every glyph renders as a crisp 1px opaque foreground stroke surrounded by its crisp 1px opaque black (`#000000`) baked-in outline — zero anti-aliasing blur.

3. **`KWndText` Default `m_BorderColor` (`z_unpacked.exe` `0x00689f90`, `0x0068a33b`, `0x0068b398`)**:
   - `KWndText::KWndText()` (`0x00689fb8`) zero-initializes `m_BorderColor` (`[esi+0xcc] = 0`, opaque/black `[0, 0, 0]`).
   - `KWndText::Init` (`0x0068a33b..0x0068a36d`) overwrites `[esi+0xcc]` only when `BorderColor` is explicitly present in INI.
   - `KWndText::PaintWindow` (`0x0068b3a0..0x0068b3ec`) unconditionally passes `[esi+0xcc]` to `OutputRichText`.

## 3. Four Compounding Rust Defects

| # | Rust Location | Current Behavior | Visual Regression Observed (`character selection current.jpg`) |
| :---: | :--- | :--- | :--- |
| **F-1** | `crates/jx2-text/src/font/asf.rs` (`AsfFont::glyph`) | Splits RLE bytes 4+4 (`(byte >> 4) & 0x0F`, `byte & 0x0F`) and maps `level = 8` (`0x80..0x8F`, actually `class == 4` **border**) to foreground `alpha = 136` (`53%`), while mapping `level = 14` (`0xE0..0xEF`, actually `class == 7` **foreground**) to `alpha = 238` (`93%`, not `255`). | Every glyph's 1px dark outline is drawn as a **53%-opacity foreground-colored glow**, turning 1px strokes into fat, blurry 3px-wide translucent blobs. |
| **F-2** | `crates/jx2-render/src/text/atlas.rs` (`ring_alpha`, `build_glyph_atlas`), `crates/jx2-ui/src/widgets/text.rs` (`text_spec`) | `build_glyph_atlas` uploads both `136` (border) and `238` (foreground) into the single foreground alpha slot. When `BorderColor` is omitted (e.g., `SelPlayer` role-card labels), `text_spec` sets `border: None` and skips any dark outline; when `BorderColor` is present (e.g., buttons), `ring_alpha` dilates a second 8-neighbor ring around `alpha != 0` (already including the baked-in border!). (`emit_glyph` itself properly obeys `style.border: Option<Rgba8>`.) | Role-card text (`cbtest`, `Cái Bang Quyền`, `cấp 96`, `2026-12-14`) has **no black outline** and washes out over the teal highlight; button labels (`Tạo mới nhân vật`, `Bắt đầu`) get a bloated 5px double-halo. |
| **F-3** | `crates/jx2-text/src/font/asf.rs` (`GlyphBitmap::ink_width`), `crates/jx2-text/src/font/mod.rs` (`AsfMeasurer::ink_fit_advance`) | `ink_width()` scans `alpha != 0`, which counts the left and right baked-in border columns (`+2 px`), and `clamp_advance` adds `+ 1.0` on top. | Every character is `+2 px` wider than in the original client (`2026-12-14 06:31` wraps onto two lines instead of fitting on one; `Dương Gia Thương` overflows the role card). |
| **F-4** | `crates/jx2-screens/src/host.rs` (`startup_fonts`) | Encodes synthetic fallback font ink pixels as `0xF1` (4+4 `level=15, len=1`), which under 3+5-bit decoding becomes `class=7, len=17` and overflows the 12×12 cell (`CorruptedGlyph`). | Must encode 1 foreground pixel as `0xE1` (`(7 << 5) | 1`). |
