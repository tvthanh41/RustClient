# Evidence: Rich-Text Typography, Inline Pictures, Link Dispatch & CJK/GBK Fallback Contract (`R-16A`)

- **Date:** `2026-12-16`
- **Sources:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`), `D:\Games\Volam\Client-2021-Offline-Original\Shiina.dll` (`2,185,728` bytes, SHA-256 `4ed822383bcaf499f9daa996e7a16720d8702374e8665488179670d4e3365d92`), `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` (`1,379,840` bytes, SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`), `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`ui.pak`, `shiina.pak`, `update_c.pak`, `settings.pak`, `font.pak`), RustClient workspace @ `03c38b9` (`feat/FEAT-23-full-legacy-parity`)
- **Confidence:** `observed` (disassembly of `z_unpacked.exe`, `Shiina.dll`, and `represent3.dll`, PAK corpus scan/hash verification, and Rust workspace source audit); `derived` for task boundary assignments
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  $shiina = "D:\Games\Volam\Client-2021-Offline-Original\Shiina.dll"
  $rep = "D:\Games\Volam\Client-2021-Offline-Original\represent3.dll"
  objdump -d -M intel --start-address=0x006260e0 --stop-address=0x00627380 $exe
  objdump -d -M intel --start-address=0x00745000 --stop-address=0x00745400 $exe
  objdump -d -M intel --start-address=0x100e2d00 --stop-address=0x100e3300 $shiina
  objdump -d -M intel --start-address=0x10001000 --stop-address=0x10002000 $rep
  objdump -d -M intel --start-address=0x10117400 --stop-address=0x10117980 $rep
  ```
- **Used by:** `R-16A`, `TASK-08-10-01`, `TASK-08-10-02`, `TASK-08-10-03`, `TASK-08-10-04`, `TASK-08-10-05`, `TASK-10-20-01`, `TASK-10-20-02`, `TASK-10-20-03`

---

## 1. Resolved Unknowns

| Unknown | Status | Resolution |
| :--- | :---: | :--- |
| **`U-GAP-7` (Rich-Text Sprite & Click Payloads)** | **Resolved (100%)** | `<pic=N>`, `<embedpic=N/>`, and `0x06` resolve through `KInlinePicSink` (`0x627220`/`0x6260e0`/`0x626500`) -> `\ui\表情大全.ini` (`0x02a39b43`, `[List] Count=159`, `[Face1..159]` `Spr=`/`Frame=`; `index < 0x1000` static, `index >= 0x1000` dynamic `this+0x38`; missing/out-of-range `0` at `0x626122`). Link payloads in `KRichText` are `<ActionPoint>` -> Lua `ActionPoint('%s')` (`0x7450cf`), `<URL>` -> Lua `Open([[%s]])` (`0x74519e -> 0x644770`, in-game opener, NOT `ShellExecuteA`), and `<item=g,d,p>` -> item catalog inspection/tooltip (`0x89ac18`). |
| **`U-10-17-1` (Nested Color Stack in `jx2-text`)** | **Resolved** | Legacy `Shiina.dll` `0x100e314a..0x100e324d` emits flat restore bytes `0x03`/`0x05` for `<color>`/`<bclr>` and strictly accepts named colors only (len `< 8`). A backwards-compatible color/background stack in `jx2-text/src/rich_text/parser.rs` (pop on `<color>`/`<bclr>`, fallback to default when empty) resolves nested tooltip color tags without breaking flat tags or adding non-legacy numeric RGB tags. |

---

## 2. Claim Validation Matrix (R-16A)

| # | Claim | Verdict | Evidence Anchors |
| :-: | :--- | :---: | :--- |
| 1 | `<pic=N>`, `<embedpic=N>`, and `0x06` are parsed as `EmbeddedPic` but reserve `0 px` in layout and emit no draw command (`crates/jx2-text/src/layout.rs:225-226`). | **Confirmed** (`U-GAP-7` resolved) | `z_unpacked.exe` `KInlinePicSink` (RTTI `0x8fb8dc`, vtable `0x889f8c`, `Init 0x627220`, `DrawPic 0x6260e0`, `GetPicSize 0x626500`, `0x6260f3..0x626148`, `0x626122`, `0x627238`); `\ui\表情大全.ini` (`0x02a39b43`, `Count=159`); workspace `parser.rs:399-420`, `encoded.rs:56-65`, `layout.rs:225-226`. |
| 2 | `<item=...>`, `<url=...>`, `<actionpoint=...>` produce `SpanKind::Link` spans with zero UI hit-test, tooltip, or click callers across `jx2-ui` and `jx2-screens`. | **Partially Confirmed** (`U-GAP-7` resolved) | Workspace already has `RichSpec::link_at` (`crates/jx2-ui/src/widgets/rich_text.rs:44-81`, called at `shell/mod.rs:1776-1789`) but naive single-line walk with no hover; `link_target_script` (`rich_text.rs:85-91`) emits dead-end `OpenUrl`/`OpenItem`/`ActionPoint` with 0 handlers in `jx2-script`/`jx2-screens`. Legacy `z_unpacked.exe` `KRichText` `0x7450cf`, `0x74519e`, regexes `0x89ac18..0x89ad80`, `0x89b3e0`. |
| 3 | `<color=R,G,B>` and `<bclr=R,G,B>` numeric RGB values are unsupported and there is no nested color stack (`parser.rs:195-211`). | **Refuted** (numeric RGB is non-legacy); **stack note resolved** (`U-10-17-1`) | `Shiina.dll 0x100e314a..0x100e324d`: `<color=...>` (`0x100e3162: cmp $0x8, %esi; jge fail`) and `<bclr=...>` (`0x100e31d1: cmp $0x8, %esi; jge fail`) reject length `>= 8` and strictly look up the 44-entry named table at `0x10102f00..0x101030e4`; `0` `<color=R,G,B>` and `0` `<bclr=R,G,B>` hits in `ui.pak` + `settings.pak`. |
| 4 | `FONT_HASHES` is loaded from `font.pak` directly instead of through the VFS (`crates/jx2-text/src/font/mod.rs:23, 87-112`). | **Confirmed** | `font/mod.rs:23, 87-112` (`load_from_pak`/`load_from_dir` hardcode `"font.pak"` + `FONT_HASHES`), called from `crates/jx2-screens/src/host.rs:12960-12971`, bypassing `jx2_vfs::Vfs` even though `Vfs` already mounts `font.pak` (`Vfs::read_file_by_hash`). |
| 5 | GBK double-byte encoded strings are unsupported (`crates/jx2-text/src/rich_text/encoded.rs:76-78`). | **Partially Confirmed** | `encoded.rs:76-79` unconditionally decodes non-control bytes as 1-byte TCVN3 (`parse_encoded`/`parse_auto` have 0 prod callers); legacy `Shiina.dll` `LOC_SetLocalCharacterSet` (`0x100E2DA0`) switches DBCS GBK (mode 0) vs single-byte TCVN3 (mode 2/3; VN client sets `single_byte_char_set=1`). |
| 6 | Only `NoFallbackFont` exists (`crates/jx2-text/src/font/fallback.rs:35-50`) and `crates/jx2-render/src/text/renderer.rs:260-267` maps only TCVN3 bytes. | **Confirmed** | `NoFallbackFont` only in production (`CompositeFont` 0 prod callers); `GlyphAtlas` packs TCVN3 codes `0..512` only (`atlas.rs:201-321`); `TextRenderer::glyph_slot`/`emit_glyph` hardcode `char_to_tcvn3` (`renderer.rs:229-267`); legacy `represent3.dll` imports `CreateFontIndirectA` (`0x10138d06`) with `install_fonts` (`0x10117764`). |
| 7 | No text drop-shadow offset style exists in the rich-text style or renderer. | **Refuted as legacy parity defect** | Exhaustive audit of all `49` `represent3.dll` config keys (`0x101174c0..0x10117900`) and `show_text_border` (`0x100017d5 -> 0x101485c0`) confirms `0` text drop-shadow `(dx, dy)` offset pass; glyph contrast uses solely baked-in 0-offset ASF border (`TASK-22-91`); `KUiNewsMessage` `ShadowColor` is a backdrop rectangle. |

---

## 3. Inline Pictures (`<pic=N>`, `<embedpic=N/>`, `0x06`) & `U-GAP-7` Atlas Resolution

### 3.1 Legacy `KInlinePicSink` (`z_unpacked.exe`)

| Symbol / Anchor | VA | Observed Behavior |
| :--- | :--- | :--- |
| `KInlinePicSink` RTTI / vtable | RTTI `0x8fb8dc`, vtable `0x889f8c` | Inline picture sink used by rich-text layout/paint. |
| `KInlinePicSink::Init` | `0x627220` | Loads `\ui\表情大全.ini` (`0x02a39b43`, `10,639` B in `ui.pak`, `10,810` B in `shiina.pak`/`update_c.pak`): `[List] Count=159`, sections `[Face1]`..`[Face159]` with `Spr=` and optional `Frame=` (e.g. `[Face1]` `\UImage\表情符等\01.spr`, `[Face46]` `46.spr`, `[Face60]` `性别.spr`, `[Face61]` `铜板.spr` copper coin, `[Face62]` `银两.spr` silver). |
| `KInlinePicSink::DrawPic` | `0x6260e0` | Index split (`0x6260f3..0x626148`): `index < 0x1000` indexes the static `表情大全.ini` table; `index >= 0x1000` indexes dynamic runtime pictures (`this+0x38`). Missing/out-of-range indices return `0` (`0x626122`, safe `0 px` no-op). |
| `KInlinePicSink::GetPicSize` | `0x626500` | Returns natural `.spr` canvas `(width, height)` used for layout reservation. |

String/format anchors in `z_unpacked.exe`: `%d<pic=60>`, `%d<pic=61>`, `%d<pic=62>` at `0x89fddc..0x89fe00` match `[Face60]` `性别.spr`, `[Face61]` `铜板.spr`, `[Face62]` `银两.spr`; `<embedpic=\d{1,3}/>` at `0x89acf8` uses the same 1-based `[FaceN]` indices.

### 3.2 Workspace State (`03c38b9`)

- `EmbeddedPic { index: u16 }` is parsed from `<embedpic=N/>`/`<pic=N>` with empty `text: String::new()` (`crates/jx2-text/src/rich_text/parser.rs:399-420`) and from encoded `0x06` (`crates/jx2-text/src/rich_text/encoded.rs:56-65`).
- `layout()` skips it (`0 px`) at `crates/jx2-text/src/layout.rs:225-226` because `span.text` is empty and `SpanKind::EmbeddedPic` is never queried.
- `crates/jx2-render/src/text/renderer.rs` and `crates/jx2-ui/src/render/renderer.rs` ignore `SpanKind::EmbeddedPic` (`0` production consumers).

---

## 4. Clickable Links (`<item=...>`, `<url=...>`, `<actionpoint=...>`) & `U-GAP-7` Payload Resolution

### 4.1 Legacy `KRichText` (`z_unpacked.exe`)

| Tag / Regex | VA | Legacy Action |
| :--- | :--- | :--- |
| `<ActionPoint=.*?>.*?</ActionPoint>` | regex `0x89ac44`, handler `0x7450cf`, `0x89b3e0` | Executes Lua `ActionPoint('%s')` (`0x7450cf`) or `ActionPoint('%s,talk')` (`0x89b3e0`). |
| `<URL=.*?>.*?</URL>` | regex `0x89ad80`, handler `0x74519e -> 0x644770` | Executes Lua `Open([[%s]])` (`0x74519e -> 0x644770`, in-game UI opener; NOT blind `ShellExecuteA`/browser launch). |
| `<item=\d{1,5},\d{1,5},\d{1,5}>.*?</item>` | regex `0x89ac18` | Opens item catalog inspection/tooltip (`g,d,p` = genre, detail, particular; see [`chat-commands-itemlinks-and-news.md`](chat-commands-itemlinks-and-news.md) §3). |

### 4.2 Workspace State (`03c38b9`)

- `RichSpec::link_at` (`crates/jx2-ui/src/widgets/rich_text.rs:44-81`) already exists and is called from `DawnUiShell` (`crates/jx2-ui/src/shell/mod.rs:1776-1789`), but it performs a naive single-line cursor walk ignoring word-wrap, alignment, scrolling offsets, and inline-pic advances, with no hover cursor/tooltip feedback.
- `link_target_script` (`rich_text.rs:85-91`) emits `OpenUrl("{url}")`, `OpenItem("{id}")`, and `ActionPoint("{name}","{kind}")`, which have `0` handlers in `jx2-script`/`jx2-screens` (dead-end Lua errors).
- Separate ad-hoc parsers exist for chat `<item=g,d,p>` (`crates/jx2-social/src/grammar.rs:191`, tooltip in `crates/jx2-screens/src/host/chat.rs:1588` + click lookup `host.rs:6953-6985`) and F11 `<ActionPoint>` (`crates/jx2-quest/src/catalog.rs:979`, navigation via `GameSession::navigate_to_quest_action_point` `crates/jx2-app/src/game_session.rs:2942`).

---

## 5. Color Tags & Nested Color Stack (Claim 3)

- **Legacy encoder (`Shiina.dll 0x100e314a..0x100e324d`):** both `<color=...>` (`0x100e3162: cmp $0x8, %esi; jge fail`) and `<bclr=...>` (`0x100e31d1: cmp $0x8, %esi; jge fail`) reject any value of length `>= 8` and strictly look up the 44-entry named color table at `0x10102f00..0x101030e4`; `<color>`/`<bclr>` emit flat restore bytes `0x03`/`0x05`.
- **PAK corpus scan (`ui.pak` + `settings.pak`):** `0` occurrences of `<color=R,G,B>` and `0` occurrences of `<bclr=R,G,B>`.
- **Verdict:** numeric RGB tags are **NOT** a legacy parity gap (do not add them). However, adding a backwards-compatible color/background stack in `crates/jx2-text/src/rich_text/parser.rs:112-211` (push on `<color=Name>`/`<bclr=Name>`, pop on `<color>`/`<bclr>`/closing tag, fall back to `TextContext` defaults when empty) resolves `U-10-17-1` for nested tooltip color tags while preserving flat tag semantics.

---

## 6. VFS Font Loading (Claim 4)

- `crates/jx2-text/src/font/mod.rs:23` defines `FONT_HASHES: [u32; 3] = [0x0c4a_456c, 0x310f_02b4, 0x32e8_e588]`.
- `FontSet::load_from_pak` / `FontSet::load_from_dir` (`font/mod.rs:87-112`) hardcode `"font.pak"` and call `PakArchive::open`, and `crates/jx2-screens/src/host.rs:12960-12971` (`load_runtime_fonts`) calls `FontSet::load_from_dir` directly, bypassing `jx2_vfs::Vfs` even though `Vfs` already mounts `font.pak` and supports `Vfs::read_file_by_hash(hash)` in PAK priority order.
- **Fix seam:** add `FontSet::load_from_vfs(vfs: &Vfs, mode: AsfAlphaMode)` reading each `FONT_HASHES` entry via `vfs.read_file_by_hash(hash)` and wire `load_runtime_fonts` / `main.rs:206, 225` through it (falling back to `load_from_dir` / `startup_fonts` only when `font.pak` is not mounted).

---

## 7. DBCS GBK Encoded Text (Claim 5)

- `crates/jx2-text/src/rich_text/encoded.rs:76-79` unconditionally decodes non-control bytes as 1-byte TCVN3 (`tcvn3_byte_to_char(other)`); `RichText::parse_encoded` / `parse_auto` have `0` production callers.
- Legacy `Shiina.dll` `LOC_SetLocalCharacterSet` (`0x100E2DA0`) switches between DBCS GBK (mode 0) and single-byte TCVN3 (mode 2/3); the VN client sets `single_byte_char_set=1` (`represent3.dll` config key).
- **Fix seam:** add `CharSetMode::{Tcvn3, Gbk}` to encoded parsing (default `Tcvn3`), where `Gbk` consumes a lead byte `0x81..=0xFE` plus valid trail byte `0x40..=0xFE` (`!= 0x7F`) and decodes via `jx2_text::encoding::gbk::gbk_to_utf8`, while preserving control bytes `0x02/0x03/0x04/0x05/0x06/0x0A`.

---

## 8. CJK / Non-TCVN3 Fallback & Dynamic Glyph Cache (Claim 6)

- `crates/jx2-text/src/font/fallback.rs:35-50` defines only `NoFallbackFont`; `CompositeFont` (`fallback.rs:72-221`, `font/mod.rs:147-152` `FontSet::composite`) has `0` production callers.
- `crates/jx2-render/src/text/atlas.rs:201-321` (`build_glyph_atlas`) packs only TCVN3 codes `0..512` (`GlyphKey { font_height: u16, code: u16 }`), and `crates/jx2-render/src/text/renderer.rs:229-267` (`glyph_slot`/`emit_glyph`) hardcode `char_to_tcvn3(ch)` -> `atlas.slot(font_height, byte)`.
- Legacy `represent3.dll` imports `CreateFontIndirectA` (`0x10138d06`) and uses `install_fonts` (`0x10117764`) for OS/ClearType font fallback when glyphs are absent from the ASF bitmap fonts.
- **Fix seam:** extend `GlyphAtlas` with dynamic Unicode fallback slot caching (`ensure_fallback_glyph(font_height, code, &dyn FallbackFont)` + dirty tracking for texture re-upload), add fallback-aware `TextRenderer`/`emit_glyph` variants, and implement a real system/TTF `FallbackFont` wired into `CompositeFont` (with `NoFallbackFont` as CI-safe fallback).

---

## 9. Drop-Shadow Offset Style Refutation (Claim 7)

- Exhaustive audit of all `49` `represent3.dll` config keys (`0x101174c0..0x10117900`) and `show_text_border` (`0x100017d5 -> 0x101485c0`) confirms legacy JX2 has **`0` text drop-shadow `(dx, dy)` offset pass**.
- Glyph contrast uses solely the baked-in 0-offset ASF border (`show_text_border` + `BorderColor`, already fixed in `TASK-22-91`); `KUiNewsMessage` `ShadowColor` is a backdrop rectangle, not a text offset shadow.
- **Verdict:** do **NOT** add text drop-shadow `(dx, dy)` offset passes to `jx2-text` or `jx2-render`.

---

## 10. Workspace Gap -> Output Task Mapping

| Workspace Gap | Anchor | Output Task |
| :--- | :--- | :--- |
| `FONT_HASHES` direct `font.pak` load bypassing VFS | `crates/jx2-text/src/font/mod.rs:23, 87-112`; `crates/jx2-screens/src/host.rs:12960-12971` | `TASK-08-10` (`FEAT-08`) |
| `EmbeddedPic` reserves `0 px` with no `InlinePicMetrics` query / `LaidOutInlinePic` | `crates/jx2-text/src/layout.rs:225-226` | `TASK-08-10` (`FEAT-08`) |
| Encoded text TCVN3-only; parser lacks color/background stack (`U-10-17-1`) | `crates/jx2-text/src/rich_text/encoded.rs:76-79`; `rich_text/parser.rs:112-211` | `TASK-08-10` (`FEAT-08`) |
| `NoFallbackFont` only; `GlyphAtlas`/`TextRenderer` TCVN3-only | `crates/jx2-text/src/font/fallback.rs:35-50`; `crates/jx2-render/src/text/{atlas.rs:201-321,renderer.rs:229-267}` | `TASK-08-10` (`FEAT-08`) |
| Inline-pic atlas `\ui\表情大全.ini` (`0x02a39b43`, `Count=159`) not loaded/rendered | `z_unpacked.exe` `KInlinePicSink` `0x627220`/`0x6260e0`/`0x626500`; `jx2-ui/src/render/{draw_list.rs,renderer.rs}` | `TASK-10-20` (`FEAT-10`) |
| `RichSpec::link_at` naive single-line walk; `link_target_script` dead-end | `crates/jx2-ui/src/widgets/rich_text.rs:44-91`; `shell/mod.rs:1776-1789` | `TASK-10-20` (`FEAT-10`) |
| Link dispatch for `<ActionPoint>`, `<URL>`, `<item=g,d,p>` | `z_unpacked.exe` `0x7450cf`/`0x74519e`/`0x89ac18`; `game_session.rs:2942`; `script_bridge.rs:476-482`; `host/chat.rs:1588` | `TASK-10-20` (`FEAT-10`) |

---

## Addendum (2026-12-18)

Direct disassembly of `KInlinePicSink::Init` (`z_unpacked.exe 0x00627220..0x0062739b`, `objdump -d -M intel`) confirms 0-based static vector indexing:
- `[List] Count` is clamped to `<= 0x1000` (`0x62727c..0x627289`).
- Loop counter `i` starts at `0` (`0x62728d: xor eax, eax`), formats `"Face%d"` with `i + 1` (`0x6272a0: lea edi, [eax+0x1]`), breaks early if `Spr=` is absent (`0x6272df`), reads `Frame=` with default `-1` (`0x6272f1: push 0xffffffff`), and appends to the static vector at `this+0x8` (`0x62737a..0x62737d`).
- Therefore `[Face1]` occupies static index `0`, `[Face61]` occupies index `60`, `[Face62]` occupies index `61`, etc., matching `KInlinePicSink::DrawPic` (`0x6260f3..0x626148`: `index < 0x1000` indexes `this+0x8[index]`; `index >= 0x1000` indexes `this+0x38[index - 0x1000]`).
- Task mapping note: §10's three `TASK-10-20` rows split 1-to-1 into `TASK-10-20-01` (inline-pic atlas & `UiQuad`/renderer layout), `TASK-10-20-02` (`RichSpec::link_hit_at`, hover feedback & legacy `link_target_script`), and `TASK-10-20-03` (`jx2-screens` link dispatch).

## Addendum (2026-12-28) — TASK-10-20-01

- Share the layout options and vertical alignment calculation between the draw-list builder and renderer. Independent copies would allow their wrap, alignment, and clipping inputs to drift.
- Keep the specified `push_dynamic` return type and check index capacity before mutating the atlas. This gives the same failure behavior in debug and release on exhaustion. Unchecked arithmetic could wrap to a static index, and a fallible return type would change the planned public API.

## Addendum (2026-12-28) — TASK-10-20-03: Branch selection

- **Decision:** Implement `TASK-10-20-03` on the clean `main`-derived `feat/TASK-10-20-03` branch (current working tree), not the historical `feat/FEAT-23-full-legacy-parity` branch named in the task header/STOP conditions.
- **Alternatives considered:** (1) switching to `feat/FEAT-23-full-legacy-parity` to match the literal branch name; (2) proceeding on `feat/TASK-10-20-03`.
- **Rationale:** The user's batch instruction explicitly mandates branching from `main` as `feat/TASK-XX-YY-ZZ` and local merges into `main`. `main` is 392 commits ahead of the historical branch and already contains `TASK-10-20-02` plus the prerequisites that the task's pre-flight checks require. The old branch field is leftover planning metadata; only the code-level STOP conditions and acceptance criteria are binding. The task document links directly to this heading.

## Addendum (2026-12-28) — TASK-10-20-03: Standalone parser boundary

- **Decision:** Guard `parse_rich_text_link_script` so standalone `Open([[target]])` rejects an earlier `]]` and `ActionPoint('...')` rejects an earlier unescaped `'` (or trailing escape), with regression coverage for compound and multi-arg Lua scripts. Preserve the public API.
- **Alternatives considered:** (1) preserve the literal prefix/suffix snippet and record the limitation; (2) add the boundary guards and tests.
- **Rationale:** The task's Goal and `Done when` require unrelated Lua to reach `world.shortcuts.exec_script`; the literal suffix match swallows valid compound scripts such as `Open([[options]]); Open([[map]])` and multi-arg calls such as `Open([[help]], [[Title]])`. Guards match legacy Lua argument termination (`z_unpacked.exe 0x74519e`, `0x7450cf`; `extract_first_call_arg` in `crates/jx2-app/src/news_and_sysmsg.rs:321-348`) and reject no valid standalone rich-text payload.
