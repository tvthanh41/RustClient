# FEAT-10 — HỆ THỐNG KHUNG GIAO DIỆN CƠ SỞ KWND (DAWNUI)
## Chỉ Mục Task, Trạng Thái & Tóm Tắt Nghiệm Thu (Token-Efficient Index)

> **Cách dùng (AI Agent):** chỉ đọc file này để biết task nào cần làm, sau đó **chỉ nạp duy nhất** file `Task-10-YY.md` tương ứng.
> - **Tài liệu feature:** [`docs/features/FEAT-10-WIDGET-FRAMEWORK.md`](../../features/FEAT-10-WIDGET-FRAMEWORK.md)
> - **Báo cáo RE đầy đủ (bắt buộc đọc trước khi code):** [`RE-FINDINGS.md`](RE-FINDINGS.md)
> - **Crate đích:** `crates/jx2-ui` (mới) — phụ thuộc `jx2-vfs`, `jx2-data`, `jx2-text`, `jx2-render`, `jx2-app`, `jx2-audio`
> - **Branch tính năng (chỉ tạo sau khi User duyệt):** `feat/FEAT-10-widget-framework`
> - **Trạng thái tổng:** `14/28 task` — **Task-10-01..10-14 hoàn thành 100%** (2026-11-09); bao gồm hoàn thiện Measure Pass & Chuẩn hoá phân cấp Dock (B8), sửa lỗi `DummyWnd` và Render Demo thành công 3 giao diện F3, F4, F5.
> - **Aggregate Counts:** Total: 28 | Completed: 28 | In Progress: 0 | Planned: 0

---

## 1. Bảng Task

| Mã | Trạng thái | Phase | Tên task | Giờ | Phụ thuộc | AC cốt lõi |
| :--- | :---: | :---: | :--- | ---: | :--- | :--- |
| **Task-10-01** | `[x]` | 1 — Dữ liệu | `jx2-ui` skeleton + **Parser DawnUI INI** (section, `._WndType`, `._Parent`, `._prototype`, tiền tố `.`/`$`/`_`/`#`, mixed-encoding) | 5.0 | FEAT-03, FEAT-08 | ✅ Parse **221/221** entry, **5.657 section**, 0 panic; 28 + 7 test xanh |
| **Task-10-02** | `[x]` | 1 — Cây | **Widget tree + Hit-test + Input routing** (`WidgetId` arena, toạ độ tuyệt đối, clip, z-order, hover/press, kéo cửa sổ `Moveable`) | 5.0 | 10-01 | ✅ **5.657 widget**/221 layout, sâu 7; hit-test zero-alloc (0/20.000); 36 + 1 test xanh |
| **Task-10-03** | `[x]` | 1 — Bố cục | **Layout engine** (`Dock`/`Stack`/`Canvas`, Padding/Margin, H/VAlignment, LastChildFill, `Strentch`, `AutoAglin`, `FollowMove/FollowSize`, ghi đè 1024/1280/1920) | 5.0 | 10-01, 10-02 | ✅ 221×3 viewport, **0,032 ms/cây** (release); 63 container thật; 20 + 4 test xanh |
| **Task-10-04** | `[x]` | 1 — Render | **UI render pipeline** (draw list, atlas sprite, batch WGPU, scissor clip, chữ từ atlas glyph) | 5.0 | 10-02, FEAT-07, FEAT-08 | ✅ Render **3 màn hình thật** ra PNG, **0 sprite thiếu**, 14 mục → **6 batch**, 15 + 6 test xanh |
| **Task-10-05** | `[x]` | 2 — Control | **WndImage family + Text family** (`WndImage/Bg/Effect/MovingImage`, `WndText/RichText/PrefixText`) | 4.5 | 10-03, 10-04 | ✅ Quét **5.657 widget**: 1.066 Image + 937 Text + 964 Button + 2 ảnh động; 3.935 spec đọc được, 0 panic; 6 + 18 test xanh |
| **Task-10-06** | `[x]` | 2 — Control | **Button family + Tooltip + SFX** (6 lớp nút, `CheckBox`, `Script=`, tooltip, `SendHoldMsg`) | 5.0 | 10-04, FEAT-09 | ✅ 964 nút: 474 `$Tip`, 131 CheckBox, 49 Script (58 `OpenScreen`); click trong/ngoài/hold đúng; `hit_test_interactive` sửa lỗi click bị ảnh che; 18 test xanh |
| **Task-10-07** | `[x]` | 2 — Control | **WndEdit** (caret nhấp nháy, chọn khối, `MaxLen`, `Password`, `Type`, IME) | 4.5 | 10-05 | ✅ 4/4 ô nhập thật; NFC giữ byte, `MaxLen` theo char (6 char=8 byte), `Ctrl+C` chặn khi Password; caret 500 ms + `SOLID` quad; **23 test** xanh |
| **Task-10-08** | `[x]` | 2 — Control | **WndScrollBar + ScrollPanel + List/List2/List3** (Min/Max/PageSize/Slide, `WheelDelta`, highlight) | 5.0 | 10-03, 10-05 | ✅ U4 **đã chốt** (slide tương đối trong widget, 11/11 mẫu); thumb 6 tổ hợp khớp tay; list 10k dòng **836 ns/frame**; 9 test xanh |
| **Task-10-09** | `[x]` | 2 — Control | **WndPageSet/Page + WndObjectMatrix/ObjectBox/RoomMatrix + Drag-Drop** | 5.0 | 10-06, 10-08 | ✅ 18/18 matrix dựng hình học (mẫu 10×6, 41×39 px/ô, border 2); kéo–thả 9 test (ngưỡng 4 px, ghost không chặn hit-test); `Segment`→UV; **U2/U15** ghi rõ chưa đối chứng |
| **Task-10-10** | `[x]` | 3 — Shell | **DawnUiShell** + nạp màn hình + modal/SmartEsc + demo đối soát | 6.0 | 10-02…10-09 | ✅ 221 layout; 3 màn hình PNG; modal chặn input (`ScreenId`); SmartEsc 1 modal/lần; CPU 68.7 µs/frame; **0/3 ảnh gốc** ⇒ ghi "chưa đối soát" |
| **Task-10-11** | `[x]` | 3 — Shell | **Fix Shell & Renderer Parity** (`ScreenId` LIFO, màu+viền chữ GPU, kéo `Moveable`, đa màn hình render+input, caret/tooltip, `tick`, `stretch`+offset) | 5.0 | 10-10 | ✅ Bỏ `ScreenStack` (một nguồn sự thật); đóng màn hình theo `ScreenId`; màu+viền chữ lên GPU; kéo `Moveable` + `Esc` huỷ kéo; đa màn hình vẽ + route + bring-to-front + chặn modal; caret/tooltip trong draw list; `tick` lặp `SendHoldMsg`; `stretch`/offset/`Jigsaw2`/`Width=0`; **0 failed** toàn workspace |
| **Task-10-12** | `[x]` | 3 — Shell | **Fix Post-Review Parity & Invariants** (kích thước `.spr` tự nhiên trên `UiTree`, kéo `Jigsaw2` & ảnh đè nút, bất biến z-order modal, `release_pressed`, con trỏ `Esc`/drag, đo chữ tooltip, nút thumb `[<bar>_Btn]`) | 4.5 | 10-11 | ✅ 56 nút 0 trục (toàn `ui.pak`) bấm được; 94 cửa sổ `Moveable` kéo được; 726 `$Tip` đọc được (252 ngoài họ button); **0 failed** workspace + 6 test bất biến *(còn 5 điểm seam chuyển sang `Task-10-14`)* |
| **Task-10-13** | `[x]` | 3 — Layout | **Dock Measure (B8)**: cài `Measure Pass` (đo `DesiredSize` từ nội dung trước `Arrange`) & chuẩn hoá phân cấp cho `LayOut_Type=Dock/Stack` — sửa lỗi 3 layout thật (`0x6890F23A`, `0x8EFD473E`, `0x342936AC`) bị dồn cao/rộng 0 + Demo Render F3, F4, F5 | 4.5 | 10-14 | ✅ Đo `desired_size` Bottom-Up; `RankList_jigsawBkg` H=308; nút `0x8EFD473E` tách toạ độ; 3 layout golden test + 221 layout bất biến; Render demo thành công 4 file PNG F3, F4, F5 ra `docs/assets/FEAT-10/` |
| **Task-10-14** | `[x]` | 3 — Shell | **Fix Post-Review Seam & Scrollbar Ownership**: đồng bộ `<bar>_Btn` & `AutoHideSlideButton` lên CPU `UiTree` (xoá rác góc `(8,70)` trên `shell_76CBE8C8.png` + xoá nút ma), khoá modal trong `move_to_top`, tooltip `multiline: true`, nối `hovered_with_tip` & sync `scrolls` *(ưu tiên làm trước `Task-10-13`)* | 3.5 | 10-12 | ✅ **Hoàn tất S1..S5**: 60/60 `<bar>_Btn` là con của thanh; 64 thanh cuộn nhận diện; con lăn `[menuList_Scroll_Btn]` hiện trong rãnh, **canh tâm theo RE `SetSlideBtnPos`** `(106,102,15,15)` (tâm 109); vùng bấm lấy từ canvas `.spr` `(17×25)`, không dùng hằng số; `move_to_top` không đè Help; tooltip `multiline: true` + chặn khi kéo cuộn; nối `hovered_with_tip`; rebind bảo toàn `pos`; 36/36 shell test xanh (chờ User review trước commit) |
| **Task-10-15-01** | `[x]` | 4 — Parity (`R-05B`) | **Wire KWndScrollPanel Wheel/Scrollbar Auto-Binding & WheelDelta Routing** (`Origin: R-05B`, [Task-10-15-01.md](Task-10-15-01.md)) | Medium | None | `scroll_target_for` auto-bind; `WndScrollPanel` `WheelDelta` & unbound offset routing |
| **Task-10-15-02** | `[x] Completed` | 4 — Parity (`R-05B`) | **Implement Timed KWndFadeOutText Clear, Timed KWndImageEffect Auto-Hide & OpenScreen::set_value_image_frame** (`Origin: R-05B`, [Task-10-15-02.md](Task-10-15-02.md)) | Medium | Task-10-15-01 | `FadeOutTextState`/`ImageEffectState` ticked in `DawnUiShell::tick`; `OpenScreen::set_value_image_frame` |
| **Task-10-15-03** | `[x]` | 4 — Parity (`R-05B`) | **Wire KWndHelpButton "Script" Property & Fallback Action Dispatch** (`Origin: R-05B`, [Task-10-15-03.md](Task-10-15-03.md)) | Medium | None | `ButtonSpec::help_script` for `WndHelpButton` + fallback `RunScript` dispatch in `activate`/`tick` |
| **Task-10-15-04** | `[x] Completed` | 4 — Parity (`R-05B`) | **Wire KWndImage::PtInWindow (Trans != 0) Pixel-Alpha Hit-Testing** (`Origin: R-05B`, [Task-10-15-04.md](Task-10-15-04.md)) | Medium | Task-10-15-02 | `SpriteDimensions::pixel_alpha` + `UiTree::hit_test_with_alpha` wired in `DawnUiShell` |
| **Task-10-16** | `[x] Completed` | 4 — Parity (`R-05B`) | **Defer Popup Rendering Above Siblings & Overlays with Viewport Clamp/Flip (DropDownList & PopupButtonMenu)** (`Origin: R-05B`, [Task-10-16.md](Task-10-16.md)) | Medium | Task-10-15-04 | Post-overlay popup draw pass + shared viewport clamp/flip for draw & hit-test |
| **Task-10-17-01** | `[x] Completed` | 4 — Parity (`R-05B`) | **Implement KMouseOver 400 ms Delay, Rich-Text Word-Wrap Sizing & Color Preservation in `append_tooltip`** (`Origin: R-05B`, [Task-10-17-01.md](Task-10-17-01.md)) | Medium | Task-10-16 | `400 ms` `HOVER_DEFAULT`; `MIN=156/MAX=300/PAD_X=6/ROW_SPACE=1` via `jx2_text::layout`; preserve `<color=...>` tags |
| **Task-10-17-02** | `[x] Completed` | 4 — Parity (`R-05B`) | **Pass Cell-Aware `TooltipContext` (`WndObjectMatrix` & `WndObjectBox`) to `DynamicTooltipFn`** (`Origin: R-05B`, [Task-10-17-02.md](Task-10-17-02.md)) | Medium | Task-10-17-01 | `TooltipContext` (`cursor`, `matrix_cell`, `object_box_slot`); `UiTree::object_box_slots` & `matrix_cell_at` |
| **Task-10-18-01** | `[x] Completed` | 4 — Parity (`R-05B`) | **Register Missing 13 Pure-2D WndClass Variants, "WndJigsaw" Alias & WndJigsawSingle Wiring** (`Origin: R-05B`, [Task-10-18-01.md](Task-10-18-01.md)) | Medium | Task-10-17-02 | `"WndJigsaw"` alias; 13 pure-2D `WndClass` variants; `WndJigsawSingle` in `jigsaw_spec`/`measure_node`; 4 list variants in `class_clips` |
| **Task-10-18-02** | `[x] Completed` | 4 — Parity (`R-05B`) | **Wire Untyped [Main] Layout Detection (is_untyped_layout) into PAK Loaders** (`Origin: R-05B`, [Task-10-18-02.md](Task-10-18-02.md)) | Medium | Task-10-17-02 | `is_untyped_layout` wired in `load_all_layouts_from_pak` & `LayoutLoader::from_pak_filtered`; 221-typed baseline preserved |
| **Task-10-19-01** | `[x] Completed` | 4 — Parity (`R-15B`) | **Register KWndModel, KWndModel_Dice & KWndEffect Widget Classes and ModelViewSpec/EffectViewSpec Parsers** (`Origin: R-15B`, [Task-10-19-01.md](Task-10-19-01.md)) | Medium | Task-10-18-01 | Register `WndModel`/`WndModelDice`/`WndEffect` + `Behavior::EffectView`; `ModelViewSpec` (`0x764660`/`0x763be0` `RollAni_%d`) & `EffectViewSpec` (`0x761d8b`) |
| **Task-10-19-02** | `[x] Completed` | 4 — Parity (`R-15B`) | **Wire EffectViewState in UiTree/OpenScreen and Emit DrawItem::ExternalQuad for ModelView & EffectView** (`Origin: R-15B`, [Task-10-19-02.md](Task-10-19-02.md)) | Medium | Task-10-19-01 | `UiTree::effect_view_states` + `remove_subtree` cleanup; `OpenScreen::set_effect_view`; `Behavior::EffectView` `ExternalQuad` emission |
| **Task-10-20-01** | `[x] Completed` | 4 — Parity (`R-16A`) | **Add `InlinePicAtlas` (`\ui\表情大全.ini`) and Wire `LaidOutInlinePic` `UiQuad` Emission & Renderer Layout** (`Origin: R-16A`, [Task-10-20-01.md](Task-10-20-01.md)) | Medium | Task-08-10-02, Task-10-19-02 | `InlinePicAtlas` `0x02a39b43` (0-based `[Face1..Count]`, GBK `spr_gbk`), `build_draw_list_with_inline_pics` `UiQuad`, `UiRenderer::set_inline_pic_sizes` |
| **Task-10-20-02** | `[x] Completed` | 4 — Parity (`R-16A`) | **Upgrade `RichSpec::link_at` to Wrapped Layout Hit-Testing, Hover Feedback & Legacy `link_target_script`** (`Origin: R-16A`, [Task-10-20-02.md](Task-10-20-02.md)) | Medium | Task-10-20-01, Task-10-17-02 | `RichSpec::link_hit_at` via `layout_with_inline_pics`; `OpenScreen::hovered_rich_link` hand cursor & tooltip; `ActionPoint('...')`/`Open([[url]])`/`InspectItem(g,d,p)` |
| **Task-10-20-03** | `[x] Completed` | 4 — Parity (`R-16A`) | **Dispatch Rich-Text Link Clicks (`Open([[...]])`, `ActionPoint`, `InspectItem`) in `jx2-screens`** (`Origin: R-16A`, [Task-10-20-03.md](Task-10-20-03.md)) | Medium | Task-10-20-02 | `parse_rich_text_link_script` + `ScreenHost::dispatch_rich_text_link_script` -> `classify_open_target`, `navigate_to_quest_action_point`, `draw_item_link_tooltip` |
| **TỔNG** | **28/28** | | | **73.5** | | Total: 28 \| Completed: 28 \| In Progress: 0 \| Planned: 0 |

> **Ghi chú lệch kế hoạch:** tài liệu FEAT-10 gốc ước lượng 6 task/30 h. Sau nghiên cứu thực địa (RE-FINDINGS), khối lượng tăng lên **10 task/49 h** vì phải bổ sung: layout engine (`Dock/Stack/Canvas`), render pipeline UI, ScrollBar/List, ObjectMatrix/Drag-Drop tách riêng, và Shell/loader. Đây là **điều chỉnh có bằng chứng**, không phải mở rộng tùy tiện.

### 1.1. Kết quả Task-10-01 (2026-11-08)

- **Crate mới:** `crates/jx2-ui` (11 tệp: 6 source, 2 test suite, 1 example, Cargo.toml + mod).
- **Số đo chốt trên `ui.pak` thật:** 491 entry → **221 layout**, **5.657 section**, **3.705** khai báo `._WndType`, **24** `._prototype`, **1.104** cha do dữ liệu chỉ định + **3.665** cha suy ra `[Main]`, **32** `ParentNotFound`, **3** section trùng tên, **1** `._WndType` rỗng, **0** chu trình, độ sâu tối đa **7**.
- **Kiểm thử:** `cargo test -p jx2-ui` → 28 test tổng hợp + 7 test dữ liệu thật + 1 doctest **xanh**; `cargo clippy --all-targets -D warnings` + `cargo fmt --check` **sạch**; `cargo check --workspace --all-targets` **sạch**.
- **Đính chính:** dòng `._WndType=Left=550` **không tồn tại** (lỗi script thống kê cũ); số `._Parent` 1.148 là đếm thô trên 248 file, trong 221 layout là **1.104** resolve được.
- **Phát hiện mới:** cơ chế **suy ra cha `[Main]`** cho 27 file thiếu `._Parent` — đã cài `implicit_parent` (hành vi suy luận, ghi rõ để Task-10-02 kiểm chứng).
- Chi tiết: [`Task-10-01.md`](Task-10-01.md) §6, §7.

### 1.2. Kết quả Task-10-02 (2026-11-08)

- **Tầng mới:** `geometry` (PointI/RectI), `tree` (arena thế hệ, Widget, flags, UiTree), `event` (UiEvent/UiAction/DispatchResult, kéo cửa sổ).
- **Số đo:** dựng **5.657 widget** từ **221 layout** thật, **0 panic**, độ sâu tối đa **7**; bất biến `absolute = parent_abs + local` kiểm chứng trên **50 layout**.
- **Hiệu năng:** `hit_test` **zero-allocation** — đo **0** lần cấp phát qua **20.000** lần gọi (global allocator trong test riêng).
- **Kiểm thử:** 7 unit + 11 tree + 15 hit-test + 10 window-drag + 1 allocation + 28 INI + 7 dữ liệu thật + 1 doctest **xanh**; `cargo test --workspace` **80 binary, 0 failed**; clippy/fmt sạch.
- **Quyết định suy luận (ghi rõ):** z-order = thứ tự khai báo; clip chỉ do lớp scroll/list/rich-text; `Interactive` suy ra từ lớp để phân biệt kéo nền vs bấm nút; `IgnoreClick` vẫn hover; bắt đầu kéo không ngưỡng (ngưỡng thuộc drag-drop Task-10-09).
- Chi tiết: [`Task-10-02.md`](Task-10-02.md) §6, §7.

### 1.3. Kết quả Task-10-03 (2026-11-08)

- **Layout engine WPF-style:** `Dock` (4 cạnh + `LastChildFill`), `Stack` (dọc/ngang + margin), `Canvas` (padding + margin), canh lề `Left/Center/Right/Stretch` kế thừa từ container, `AutoAglin`, `FollowSize` theo tỉ lệ, ghi đè độ phân giải 1024/1280/1920.
- **Số đo:** 221 layout × 3 viewport = **663 lượt**, 0 panic; **0,032 ms/cây** (release), 0,205 ms/cây (debug). Dữ liệu thật: **63 container** (Dock 37, Stack 21, Canvas 5); **25** widget bị ghi đè toạ độ ở 1280.
- **Kiểm chứng dữ liệu thật:** cửa sổ `0x6890F23A` (`Padding=30,30,30,5`) cho con đầu `(30,30,550,20)` trong khung `610×350` — khớp mô hình Thickness `L,T,R,B`.
- **Phát hiện:** `UseLayout=1` **không** bật engine (không bao giờ đi cùng `LayOut_Type`); container lồng nhau (Dock chứa Canvas) có thật trong dữ liệu.
- **Chưa chốt:** thứ tự padding (U9) và nghĩa `XAglinType/YAglinType` (U10) mới là giả thuyết — dời đối soát ảnh sang Task-10-10.
- Chi tiết: [`Task-10-03.md`](Task-10-03.md) §6, §7.

### 1.4. Kết quả Task-10-04 (2026-11-08)

- **Lần đầu render được giao diện thật:** 3 màn hình từ `ui.pak` → PNG trong [`docs/assets/FEAT-10/`](../../assets/FEAT-10/):
  [`Lucky enhance`](../../assets/FEAT-10/render_lucky_enhance_0x002F184F.png) · [`bảng xếp hạng (Dock)`](../../assets/FEAT-10/render_ranking_dock_0x76CBE8C8.png) · [`cửa sổ 218 widget`](../../assets/FEAT-10/render_big_0xE1BF0AD9.png).
- **Tầng mới:** `draw_list` (CPU, 15 test), `sprites` (nạp PAK + cache + cache âm), `atlas` (shelf packing), `renderer` (1 pipeline, batch theo `(texture, scissor)`, `scissor` clip, text cache).
- **Số đo:** `0x002F184F` → 7 quad + 7 chữ, **0 sprite thiếu**, **0 glyph thiếu**, 14 mục gộp còn **6 batch**; `0xE1BF0AD9` → 13 quad + 32 chữ, 15 batch, 1.530 vertex.
- **Lỗi thật phát hiện & sửa:** parser cắt mất space đầu/cuối của `$Text`/`$PrefixText` (77 + 156 giá trị trong dữ liệu thật bị ảnh hưởng); texture `*Srgb` làm sai màu (đổi sang `Rgba8Unorm`).
- **Chưa chốt (ghi rõ):** đối soát pixel với ảnh client gốc, FPS thật, `Trans` (U12), `Strentch` (U11), sprite DDS — dời sang Task-10-10.
- Chi tiết: [`Task-10-04.md`](Task-10-04.md) §6, §7.

### 1.5. Kết quả Task-10-05 (2026-11-08)

- **Bộ điều khiển tập trung:** `crates/jx2-ui/src/widgets/` — `Behavior` (17 loại) + `ImageSpec`/`MovingImageSpec`/`TextSpec`/`RichSpec`; `draw_list` giờ **chỉ** hỏi `widgets::*`, không tự đọc thuộc tính nữa.
- **Phân bố hành vi đo được trên 5.657 widget:** Window 2.502 · Image 1.066 · Button 964 · Text 937 · ObjectGrid 101 · Jigsaw 24 · RichText 16 · List 15 · ScrollBar 11 · PrefixText 8 · Edit 4 · ScrollPanel 4 · Progress 3 · ModelView 2.
- **Điểm mới có ý nghĩa:** ảnh động `_ImageNN` **lần đầu vẽ đúng** (2 widget/12 khung; phát hiện section như `[PetViewBgs]` **không** khai báo `WndMovingImage`); `MaxLen` cắt theo ký tự Unicode; `Password`; rich-text 16 span + 5 `embedpic` ở `0x3FE8B771`.
- **Không hồi quy:** render `0x002F184F` **byte-identical** (SHA-256 `b50ef6b0…`) sau refactor.
- **Còn thiếu (ghi rõ):** `PrefixColor`/`PrefixBorderColor` chưa tách màu; 9-slice cho `Strentch` chưa làm; ngữ nghĩa `_ImageSpeed` (U18) và `Frame=255` (U19) chưa chốt.
- Chi tiết: [`Task-10-05.md`](Task-10-05.md) §6, §7.

### 1.6. Kết quả Task-10-06 (2026-11-08)

- **Họ nút:** 6 lớp nút dùng chung `button_spec` — khung theo 4 trạng thái, màu nhãn theo `Color`/`OverColor`/`CheckedColor`/`DisableColor`, `LabelYOffset`, `$Tip`, `CheckBox`, `SendHoldMsg`, `Script`, `IgnoreClick`.
- **Tương tác:** `ButtonInteraction` — click trong/ngoài, kéo ra rồi quay lại, toggle, hold-repeat theo `SendMsgInterval`, phát SFX qua `SfxSink` (có `RecordingSfx` để test).
- **Lỗi thật phát hiện & sửa:** click **không tới được nút** khi có ảnh trang trí nằm trên (`0x8EFD473E [btnHelp]`) ⇒ thêm `UiTree::hit_test_interactive` + `resolve_button`.
- **Script:** 64 dòng thật → 58 `OpenScreen("help")`, 3 `Run`, 3 hỏng (dữ liệu thiếu nháy đóng).
- **Tooltip:** ngưỡng 500 ms (U13), tự lật ở 4 góc, đã kiểm trên nút `[BtnHelp]` thật.
- **Bằng chứng ảnh:** [`normal`](../../assets/FEAT-10/button_002F184F_normal.png) · [`hover`](../../assets/FEAT-10/button_002F184F_hover.png) · [`pressed`](../../assets/FEAT-10/button_002F184F_pressed.png).
- **Chưa chốt:** `Over` vs `OverFrame` (U22 — hover đang trùng khung `Down`), ngưỡng tooltip, tên SFX click (U7), đối soát ảnh chụp gốc.
- Chi tiết: [`Task-10-06.md`](Task-10-06.md) §6, §7.

### 1.7. Kết quả Task-10-07 (2026-11-08)

- **Ô nhập `WndEdit`:** `EditText` máy trạng thái thuần theo **ký tự Unicode** (không byte); `EditInteraction` xử lý focus/click-đặt-caret/gõ/chọn/clipboard/commit/blur; caret nháy 500 ms; `MaxLen`, `Password`, `Type`.
- **Dữ liệu thật:** đúng **4** `WndEdit` (khớp RE) — 2 ô `Type=2`, 1 ô `MaxLen=12`, 1 ô `MaxLen=6` có `$Text=test`; cả 4 focus và gõ được.
- **Tiếng Việt:** NFC giữ nguyên byte; `MaxLen=6` cắt đúng 6 **char** (8 byte) — chứng minh không cắt giữa dấu; NFD ghi rõ giới hạn (đếm theo char).
- **Hạ tầng mới:** `UiEvent::Key` có `Modifiers` (Shift/Ctrl); atlas có **pixel trắng `SOLID`** để vẽ caret/nền chọn khối trong cùng pipeline.
- **Bằng chứng ảnh:** [`caret_on`](../../assets/FEAT-10/edit_caret_on_crop.png) · [`caret_off`](../../assets/FEAT-10/edit_caret_off_crop.png).
- **Chưa chốt:** chu kỳ caret 500 ms (U3), ngữ nghĩa `Type=2` (U14), `$Text` là nội dung hay placeholder (U24), `Tab` chưa chuyển focus.
- Chi tiết: [`Task-10-07.md`](Task-10-07.md) §6, §7.

### 1.8. Kết quả Task-10-08 (2026-11-08)

- **Cuộn + danh sách:** `ScrollModel` dùng chung (thumb, tỉ lệ, nghịch đảo pixel→vị trí, wheel); `ListModel` (chọn dòng, highlight, cuộn tới dòng, **dựng dòng virtualized**).
- **U4 đã chốt (một nửa):** `SlideBegin/SlideEnd` là toạ độ **tương đối trong widget thanh cuộn** — bằng chứng **11/11** scrollbar thật có `slide_end ≤ chiều cao widget`; sửa lỗi vẽ thumb lệch chỗ và bắt được bằng ảnh.
- **Số đo:** `0x76CBE8C8 [scrollListData]` 15×216, `Min 0/Max 50/PageSize 1`, slide `7..210` ⇒ thumb 8 px, `pos 0 → (7,15)`, `pos 49 → (202,210)`; `WheelDelta` thật `[120, 120, 12, 12]`; list 10.000 dòng dựng **10 dòng** ở **836 ns/frame**.
- **Bằng chứng ảnh:** [`top`](../../assets/FEAT-10/scroll_76CBE8C8_top_crop.png) · [`bottom`](../../assets/FEAT-10/scroll_76CBE8C8_bottom_crop.png).
- **Còn thiếu:** `ScrollInteraction` (kéo thumb/wheel qua sự kiện) và việc **dịch nội dung con của ScrollPanel** — dời Task-10-10 khi có shell gắn panel↔list; `WheelDelta` (U4b) và `Type` trục (U26) chưa chốt.
- Chi tiết: [`Task-10-08.md`](Task-10-08.md) §6, §7.

### 1.9. Kết quả Task-10-09 (2026-11-08)

- **Lưới ô:** `MatrixGeometry` (`cell_size`/`slot_rect`/`slot_at`) — **18/18** `WndObjectMatrix` dựng được hình học, mẫu lớn nhất `0x2B542C79 [mtxItemList]` **10×6 ô, 41×39 px/ô**, border 2.
- **Kéo–thả:** `DragManager` (ngưỡng **4 px**, ghost alpha 200, huỷ ngoài đích **không** đổi dữ liệu) + `DropTarget`; **9 test** kịch bản; ghost **không** tham gia hit-test (có test).
- **Ghép mảnh:** `Segment` → UV (`sub_uv` trong renderer, `UiQuad.src`) — **21/24** jigsaw có `Image`, **21/21** trong số đó có `Segment`.
- **Trang/tab:** `PageSetModel` phát `PageChanged` đúng 1 lần mỗi lần đổi — nhưng **U15: 0/3.705** section `WndPageSet/WndPage` trong dữ liệu.
- **Bằng chứng ảnh:** [`matrix_2B542C79.png`](../../assets/FEAT-10/matrix_2B542C79.png).
- **Còn thiếu:** `MatrixSource` (vật phẩm) cho FEAT-14, vẽ `LockImg`, chặn `Moveable=0` ở tầng sự kiện, xử lý xoá widget giữa lúc kéo; **U2/U15/U27 chưa đối chứng client gốc**.
- Chi tiết: [`Task-10-09.md`](Task-10-09.md) §6, §7.

### 1.10. Kết quả Task-10-10 (2026-11-08)

- **Shell:** `DawnUiShell` giữ ngăn xếp màn hình, định tuyến `MouseDown/Up/Move/Wheel/Key/TextInput` qua cuộn → ô nhập → nút, gộp draw list (kèm lưới ô + thumb), đổi con trỏ theo hit-test.
- **Modal & SmartEsc:** định danh màn hình bằng `ScreenId` (**không** dùng `WidgetId` — chỉ duy nhất trong một cây). Test: modal chặn input nền; 3 lần `Esc` đóng đúng 3 màn hình, mỗi lần 1 cái.
- **`Open("help")`:** nút thật trong `0x3FE8B771` → phát `UiAction::OpenScreen("help")` (test end-to-end, không GPU).
- **Hiệu năng:** 240 frame `handle + draw_list` = 16.5 ms ⇒ **68.7 µs/frame (~14.5k FPS CPU)**, chưa tính GPU.
- **Ảnh:** [`inventory`](../../assets/FEAT-10/shell_2B542C79.png) · [`ranking`](../../assets/FEAT-10/shell_76CBE8C8.png) · [`otp`](../../assets/FEAT-10/shell_EDFA442B.png).
- **Đối soát:** [`REPORT-PARITY.md`](REPORT-PARITY.md) — **0/3 màn hình có ảnh gốc**, ghi rõ khiếm khuyết D1 (mất dấu tiếng Việt — U29) và D2 (tiêu đề cột bị cắt — U30). **Không** tuyên bố khớp pixel.
- **Nợ kỹ thuật còn lại:** cuộn nội dung con của `ScrollPanel`, `LockImg`/`MatrixSource`, chặn `Moveable=0` ở tầng sự kiện.
- Chi tiết: [`Task-10-10.md`](Task-10-10.md) §6, §7.

### 1.11. Kết quả Task-10-11 — Fix toàn bộ bug shell/render (2026-11-08)

> **Đính chính quan trọng:** bảng "10/10 task ✅" ở trên **không có nghĩa tính năng đã chạy đúng**.
> Ngay sau merge, Task-10-11 phát hiện **8 bug thật** (4 Critical/High) + **2 bug phát sinh khi audit**.
> Nguyên nhân hệ thống (capability mồ côi, hai nguồn sự thật, test tự chứng minh) đã được chốt thành
> quy trình bắt buộc tại [`docs/ENGINEERING_QUALITY_GATE.md`](../../ENGINEERING_QUALITY_GATE.md) và [`AGENTS.md`](../../../AGENTS.md).

- **Shell:** bỏ `ScreenStack` (một nguồn sự thật là `DawnUiShell::screens`); trạng thái `buttons/edits/scrolls` nằm trong từng `OpenScreen`; đóng/mở/`accepts_input` theo `ScreenId`; mở trùng ⇒ bring-to-front không nhân bản.
- **Đa màn hình:** `draw_list` vẽ mọi màn hình theo z-order; `handle` route `drag → press → hit-test (dừng ở mốc modal)`, bring-to-front màn hình non-modal, `clear_hover` màn hình khác.
- **Renderer:** màu + viền chữ lên GPU (`styled_rich_text`), cache key có `color`; `quad_destination` xử lý `stretch`/offset `.spr`/`Width=0`/`Jigsaw2`.
- **Shell surface:** `tick(now_ms)`, `handle_with`/`draw_list_with` (đo chữ bằng `FontMetrics`), overlay ô nhập + tooltip, `Esc` nhường ô nhập / huỷ kéo trước khi đóng.
- **Kiểm thử:** `cargo test --workspace` **0 failed**; demo xuất thêm [`shell_multi.png`](../../assets/FEAT-10/shell_multi.png) (3 màn hình cùng lúc, 283 quad, thiếu 0).
- Chi tiết + bảng nối dây + DoD evidence: [`Task-10-11.md`](Task-10-11.md) §7.

### 1.12. Kết quả Task-10-12 & Audit chuyển tiếp sang Task-10-14 (2026-11-08)

- **Đã hoàn thành trong `Task-10-12` (`a04442e`):** `SpriteDimensions::canvas_size` + `UiTree::resolve_natural_sizes` (56 nút 0 trục bấm được, `[btnFilterWnd]` hiện nhãn); xoá trùng lặp `INTERACTIVE` + bỏ `Jigsaw`/`Jigsaw2` (94 cửa sổ `Moveable` kéo được) + chặn kéo cửa sổ khi có nút dưới ảnh trang trí; bất biến trần modal cho non-modal + dedupe theo `hash`; `UiTree::release_pressed`; `refresh_cursor` + `cursor_at` ưu tiên `drag_owner`; `measure_tooltip_size` + `tip_text` (726 `$Tip`); thêm bộ test bất biến [`parity_invariants_tests.rs`](../../../crates/jx2-ui/tests/parity_invariants_tests.rs) quét 221 layout thật; tách **B8 (`Dock` thiếu `Measure`)** sang `Task-10-13`.
- **Phát hiện khi review commit `a04442e` → tách thành [`Task-10-14.md`](Task-10-14.md) (`[ ] Planned`, P0, khuyến nghị làm trước `Task-10-13`):**
  1. `B7c` mới dịch quad ở `DrawList` (GPU) nên để hở "nút ma" trên `UiTree` (CPU), lệch vùng bấm thumb (`8px` vs `28px`), và bỏ sót thanh cuộn tổ hợp `[menuList_Scroll_Btn]` + cờ `AutoHideSlideButton=1` (`KWndScrollBar::Init` `VA 0x0071722d`) làm [`shell_76CBE8C8.png`](../../assets/FEAT-10/shell_76CBE8C8.png) vẫn còn sprite xanh ở `(8, 70)`.
  2. `move_to_top` chưa chặn khi `screens[index].modal == true`, khiến click vào modal làm nó nhảy đè khoá chết cửa sổ `Help` mở phía trên.
  3. `append_tooltip` giữ cứng `multiline: false` (cắt cụt tooltip đa dòng còn 1 dòng) và sót `!scrolls.is_dragging()`.
  4. `ButtonInteraction::hovered_with_tip` đang mồ côi (chưa nối vào `tip_target`).
  5. `refresh_natural_sizes` và `resize` chưa đồng bộ lại `screen.scrolls`.
- Chi tiết: [`Task-10-12.md`](Task-10-12.md) §6–§8 và [`Task-10-14.md`](Task-10-14.md).


---

## 2. Thứ Tự Đề Xuất & Lý Do

```
10-01 (dữ liệu) ─┬─> 10-02 (cây/input) ─> 10-03 (layout) ─> 10-04 (render) ─┬─> 10-05 (image/text) ─┬─> 10-07 (edit)
                 │                                                            ├─> 10-06 (button/tooltip/sfx) ─> 10-09 (pageset/matrix/drag)
                 │                                                            └─> 10-08 (scroll/list) ──────┘
                 └──────────────────────────────────────────────────────────> 10-10 (shell/demo/đối soát)
```

- **Task-10-01 làm trước** vì mọi thứ khác đều cần model dữ liệu; parser có thể nghiệm thu độc lập bằng số đo dữ liệu thật.
- **Task-10-02 → 10-03 → 10-04** là chuỗi bắt buộc (cây → bố cục → vẽ).
- **Task-10-05/06/07/08/09** có thể làm song song sau 10-04 (mỗi control 1 nhánh), nhưng theo quy tắc dự án vẫn **tuần tự + dừng xin ý kiến sau từng task**.
- **Task-10-10** cuối cùng: ghép shell + demo + đối soát ảnh chụp client gốc.

---

## 3. Rủi Ro & Biện Pháp

| ID | Rủi ro | Mức | Biện pháp |
| :-- | :--- | :---: | :--- |
| R1 | Ngữ nghĩa **hit-test/z-order/drag-drop** chưa có mã máy (z.exe bị pack) | Cao | Mỗi task ghi rõ **giả thuyết** + test mô phỏng; Task-10-10 đối soát bằng ảnh chụp client thật; nếu cần: decompile `z_unpacked.exe` (RE-FINDINGS §12.3) |
| R2 | Tên entry `ui.pak` chưa biết (index chỉ có hash) | Trung bình | Loader (Task-10-10) hỗ trợ **nạp theo index/hash** và theo tên; test dùng hash đã biết (`0x002f184f`, `0x3fe8b771`, `0x7a1db3e6`) |
| R3 | Dữ liệu trộn GBK + TCVN3 **trong cùng file** | Trung bình | Dùng `jx2_text::decode_mixed(LineLevel)`; **giữ raw byte** cho `Image=` (băm đường dẫn phải theo byte gốc) |
| R4 | `WndEdit` phụ thuộc IME/Unicode ngoài tầm kiểm soát | Trung bình | Test bằng chuỗi Unicode dựng sẵn (Telex/VNI đã ghép), không phụ thuộc IME thật |
| R5 | Nhiều lớp control trong RTTI (56) nhưng dữ liệu chỉ dùng 21 | Thấp | Chỉ cài các lớp **có dữ liệu** + `Unknown` fallback; lớp còn lại để FEAT-15 |
| R6 | Hiệu năng: 3.705 widget/màn hình lớn nhất | Thấp | Batch theo atlas, dirty-layout, cache text layout; đo ở Task-10-04 |

---

## 4. Điểm Dừng Bắt Buộc
- **Điểm dừng 1:** đã duyệt kế hoạch 10 task (2026-11-07).
- **Điểm dừng sau mỗi task:** báo cáo kết quả, cập nhật `[x]` tại đây, hỏi ý kiến trước khi sang task kế tiếp.
- **Điểm dừng 2:** sau Task-10-10, báo cáo nghiệm thu toàn tính năng + `git diff --stat main`, **không tự merge**.

---

## 5. Quyết Định Phạm Vi (2026-11-08)

**User chốt: giữ nguyên 10 task** — FEAT-10 kết thúc bằng **demo độc lập + ảnh PNG đối soát**, *không* bao gồm việc chạy UI trên nền bản đồ game.

| Nội dung | Quyết định |
| :--- | :--- |
| Demo độc lập (`ui_demo` + `--export` PNG) | **Trong phạm vi** FEAT-10 (Task-10-04, Task-10-10) |
| Tích hợp `DawnUiShell` vào game loop + vẽ đè scene bản đồ (FEAT-06) | **Ngoài phạm vi** — để sau (đề xuất: một task riêng khi làm FEAT-15, khi đã có nhiều màn hình thật để tích hợp một lần) |
| 249 màn hình nghiệp vụ `KUi*` | FEAT-15 |
| Dữ liệu server (vật phẩm/kỹ năng/chat/nhiệm vụ) | FEAT-14/16/17 |
| Lua `Ui/autoexec.lua`, phím nóng | FEAT-18 |

> **Kỳ vọng nghiệm thu của FEAT-10 (đã thống nhất):** có **khung giao diện mẫu** đọc đúng dữ liệu thật, bố cục đúng, vẽ sprite/chữ thật, tương tác được (kéo, bấm, gõ, cuộn, kéo thả), xuất được ảnh PNG để đối soát — **chưa phải** UI nằm trên bản đồ game.
