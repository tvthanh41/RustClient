# BẢNG TỔNG MỤC LỤC NHIỆM VỤ (MASTER TASK INDEX)
## Quản Lý Tiến Độ Toàn Dự Án & Chỉ Mục Tiết Kiệm Token Cho AI Agent

> **Hướng dẫn cho AI Agent:**
> - Bảng này cung cấp cái nhìn tổng quan về trạng thái của toàn bộ các Task trong dự án.
> - **Quy tắc tiết kiệm token:** Khi nhận lệnh làm một tính năng, Agent **CHỈ CẦN ĐỌC BẢNG NÀY** để xác định task nào chưa hoàn thành (`[ ]`), sau đó bấm trực tiếp vào liên kết file task chi tiết `Task-XX-YY.md`. Tuyệt đối không cần mở đọc toàn bộ các task khác.

---

## 📌 Bảng Tổng Trực Quan Các Feature & Tasks

| Mã Feature | Tên Phân Hệ | Tổng Task | Đã Xong | Đang Làm | Chưa Làm | Thư Mục Chi Tiết |
| :---: | :--- | :---: | :---: | :---: | :---: | :--- |
| **FEAT-01** | Hệ Thống Tệp Ảo & Gói PAK | 4 | 4 | 0 | 0 | [`docs/tasks/FEAT-01/INDEX.md`](FEAT-01/INDEX.md) |
| **FEAT-02** | Khởi Tạo Cửa Sổ & Game Loop | 3 | 3 | 0 | 0 | [`docs/tasks/FEAT-02/INDEX.md`](FEAT-02/INDEX.md) |
| **FEAT-03** | Cấu Hình INI & Bảng TSV/TXT | 3 | 3 | 0 | 0 | [`docs/tasks/FEAT-03/INDEX.md`](FEAT-03/INDEX.md) |
| **FEAT-04** | Tầng Mạng TCP & Quản Lý Phiên | 6 | 6 | 0 | 0 | [`docs/tasks/FEAT-04/INDEX.md`](FEAT-04/INDEX.md) |
| **FEAT-05** | Bộ Đóng/Gói Giao Thức Mạng | 13 | 13 | 0 | 0 | [`docs/tasks/FEAT-05/INDEX.md`](FEAT-05/INDEX.md) |
| **FEAT-06** | Bản Đồ 2.5D Isometric & WGPU | 7 | 7 | 0 | 0 | [`docs/tasks/FEAT-06/INDEX.md`](FEAT-06/INDEX.md) |
| **FEAT-07** | Sprite 2D & Model 3D Paperdoll | 9 | 9 | 0 | 0 | [`docs/tasks/FEAT-07/INDEX.md`](FEAT-07/INDEX.md) |
| **FEAT-08** | Font Chữ, TCVN3 & Rich-Text | 9 | 9 | 0 | 0 | [`docs/tasks/FEAT-08/INDEX.md`](FEAT-08/INDEX.md) |
| **FEAT-09** | Âm Thanh SFX & Nhạc Nền BGM | 4 | 4 | 0 | 0 | [`docs/tasks/FEAT-09/INDEX.md`](FEAT-09/INDEX.md) |
| **FEAT-10** | Khung Giao Diện DawnUI (57 controls) | 11 | 11 | 0 | 0 | [`docs/tasks/FEAT-10/INDEX.md`](FEAT-10/INDEX.md) · RE: [`RE-FINDINGS.md`](FEAT-10/RE-FINDINGS.md) |
| **FEAT-11** | Thực Thể Thế Giới & State Machine | 6 | 0 | 0 | 6 | `docs/tasks/FEAT-11/INDEX.md` (Chờ khởi tạo) |
| **FEAT-12** | Di Chuyển, Tìm Đường A* & Bù Trễ | 4 | 0 | 0 | 4 | `docs/tasks/FEAT-12/INDEX.md` (Chờ khởi tạo) |
| **FEAT-13** | Chiến Đấu, Võ Công & Đạn Đạo | 7 | 0 | 0 | 7 | `docs/tasks/FEAT-13/INDEX.md` (Chờ khởi tạo) |
| **FEAT-14** | Hành Trang F4, Trang Bị F3 & Tooltip | 6 | 0 | 0 | 6 | `docs/tasks/FEAT-14/INDEX.md` (Chờ khởi tạo) |
| **FEAT-15** | Bộ 249 Màn Hình Giao Diện KUi | 10 | 0 | 0 | 10 | `docs/tasks/FEAT-15/INDEX.md` (Chờ khởi tạo) |
| **FEAT-16** | Hội Thoại NPC, Shop & Nhiệm Vụ | 4 | 0 | 0 | 4 | `docs/tasks/FEAT-16/INDEX.md` (Chờ khởi tạo) |
| **FEAT-17** | Kênh Chat, Bang, Tổ Đội & Giao Dịch | 4 | 0 | 0 | 4 | `docs/tasks/FEAT-17/INDEX.md` (Chờ khởi tạo) |
| **FEAT-18** | Máy Ảo Lua & Phím Nóng SmartEsc | 4 | 0 | 0 | 4 | `docs/tasks/FEAT-18/INDEX.md` (Chờ khởi tạo) |
| **FEAT-19** | Đa Nền Tảng Linux/macOS & Đóng Gói | 3 | 0 | 0 | 3 | `docs/tasks/FEAT-19/INDEX.md` (Chờ khởi tạo) |
| **TỔNG CỘNG** | **19 Phân Hệ Lớn** | **110** | **62** | **0** | **48** | *(Ước tính ~544 giờ làm việc)* |

---

## 🎯 Phân Hệ Tiếp Theo Đang Chờ Thực Thi
- ✅ **FEAT-07: Sprite 2D & Model 3D Paperdoll** — Đã hoàn thành 100% (Task-07-01..09) và đã merge thành công vào branch `main`.
- ✅ **FEAT-08: Font Chữ, TCVN3 & Rich-Text** — Đã hoàn thành **9/9 task** và **merge vào `main`** (merge commit `717107f`). **Task-08-01 `[x]`** (bảng TCVN3), **Task-08-02 `[x]`** (bảng mã + GBK + hỗn hợp), **Task-08-03 `[x]`** (rich-text + 44 màu + encoded text), **Task-08-04 `[x]`** (font bitmap `ASF`), **Task-08-05 `[x]`** (layout), **Task-08-06 `[x]`** (GPU atlas + pipeline), **Task-08-07 `[x]`** (demo 5 trang + 5 ảnh PNG + báo cáo đối soát), **Task-08-08 `[x]`** (CJK D+), **Task-08-09 `[x]`** (key hint dạng key cap). **Đã merge vào `main`. Đã đối chứng mã máy bằng Ghidra 12.1.4 (xem `docs/tasks/FEAT-08/GHIDRA-FINDINGS.md`): chốt bộ 4 thẻ gốc, luật ngắt dòng đơn vị 1/2 + dấu câu, ellipsis `".."`, `HalfCell` = mô hình gốc. Còn lại: đối soát ảnh chụp client gốc (AC-6 Task-08-07) khi có ảnh từ người dùng.**
- ✅ **FEAT-09: Âm Thanh SFX & Nhạc Nền BGM** — **4/4 task hoàn thành** và **đã merge vào `main`** (merge commit `8b3465d`). Backend **`kira 0.12.6`**; giải mã **876/876** entry `sound.pak` (WAV/MP3/AIFF + MP3-in-WAV); nhạc nền + **crossfade 1,5 s**; SFX preload **30/30** (kể cả tên GBK), **3 voice/tên** + trần 32 + voice stealing, cache LRU ghim, độ trễ **24,9 µs**; **Mixer 4 bus 0..100** + `UserData\audio.ini`; **không gian hoá 2D** + **map→nhạc** (`[LIST]` 54 / `[MAP]` 207, 0 hash thiếu, 4 map dùng bài GBK). **120 test của crate xanh**, `cargo test --workspace` + clippy toàn workspace sạch. Bằng chứng RE: [`docs/tasks/FEAT-09/RE-FINDINGS.md`](FEAT-09/RE-FINDINGS.md). *Còn để ngỏ:* đối chứng công thức không gian hoá bằng Frida (Task-09-04 §7), binding Lua (FEAT-18), nối UI slider (FEAT-15).
- ✅ **FEAT-10: Khung Giao Diện DawnUI (KWnd)** — **10/10 task hoàn thành** và **đã merge về `main`** (merge commit `7514590`, 2026-11-08; branch `feat/FEAT-10-widget-framework` giữ nguyên).
  - ✅ **Task-10-01** (`[x]`, 2026-11-08): crate `crates/jx2-ui` + **parser layout DawnUI** + loader `ui.pak`. Đo thật: 491 entry → **221 layout**, **5.657 section**, **3.705** khai báo `._WndType`, **24** `._prototype`, **1.104** `._Parent` resolve + **3.665** cha suy ra `[Main]`, **0** chu trình. **28 test tổng hợp + 7 test dữ liệu thật + 1 doctest xanh**; clippy/fmt/workspace check sạch.
  - ✅ **Task-10-02** (`[x]`, 2026-11-08): **widget tree** (arena thế hệ, chống use-after-free), **hit-test z-order zero-allocation** (0 cấp phát/20.000 lần gọi), toạ độ tuyệt đối + clip, điều phối capture/bubble, **kéo cửa sổ `Moveable`**. Dựng **5.657 widget**/221 layout, sâu 7. **36 + 1 test mới xanh**; `cargo test --workspace` 80 binary 0 failed.
  - ✅ **Task-10-03** (`[x]`, 2026-11-08): **layout engine WPF-style** `Dock`/`Stack`/`Canvas` + `LastChildFill`, canh lề kế thừa, `AutoAglin`, `FollowSize`, ghi đè 1024/1280/1920. **221 layout × 3 viewport = 663 lượt**, **0,032 ms/cây** (release). Dữ liệu thật: **63 container** (Dock 37, Stack 21, Canvas 5); phát hiện `UseLayout=1` **không** bật engine. **24 test mới xanh**.
  - ✅ **Task-10-04** (`[x]`, 2026-11-08): **render pipeline UI** (draw list CPU, atlas sprite shelf-packing, batch theo `(texture, scissor)`, chữ từ atlas glyph, cache layout chữ). **Lần đầu vẽ được màn hình thật ra PNG**: [`Lucky enhance`](docs/assets/FEAT-10/render_lucky_enhance_0x002F184F.png) · [`bảng xếp hạng Dock`](docs/assets/FEAT-10/render_ranking_dock_0x76CBE8C8.png) · [`cửa sổ 218 widget`](docs/assets/FEAT-10/render_big_0xE1BF0AD9.png). **0 sprite thiếu**; 14 mục → 6 batch. Sửa lỗi thật: parser cắt space của `$Text`/`$PrefixText`; texture `*Srgb` sai màu. **21 test mới xanh**, workspace 84 binary 0 failed.
  - ✅ **Task-10-05** (`[x]`, 2026-11-08): **nhóm control ảnh + chữ** (`widgets/`: `Behavior` 17 loại, `ImageSpec`/`MovingImageSpec`/`TextSpec`/`RichSpec`). Quét **toàn bộ 5.657 widget**: Window 2.502 · Image 1.066 · Button 964 · Text 937 · … **0 panic**, 1.313 lệnh chữ/22.007 ký tự, 2 ảnh động (12 khung) **vẽ đúng lần đầu**; rich-text `0x3FE8B771` = 16 span + 5 `embedpic`. `MaxLen` theo ký tự Unicode, `Password`, `$PrefixText` giữ space. Không hồi quy: ảnh render **byte-identical**. **24 test mới**, workspace 85 binary 0 failed.
  - ✅ **Task-10-10** (`[x]`, 2026-11-08): **shell + nghiệm thu** — `DawnUiShell` (221 layout, ngăn xếp màn hình, định tuyến input, draw list hợp nhất), `ScreenStack` + `SmartEsc` (định danh màn hình bằng `ScreenId`), `ScrollInteraction` (trả nợ Task-10-08). Mở 3 màn hình thật và xuất PNG; CPU **68.7 µs/frame**; `REPORT-PARITY.md` ghi **0/3 màn hình có ảnh gốc** ⇒ "chưa đối soát", kèm khiếm khuyết D1/D2. **9 test shell**, workspace **93 binary 0 failed**.
  - ✅ **Task-10-09** (`[x]`, 2026-11-08): **lưới ô + kéo–thả + tab** — `MatrixGeometry` (18/18 matrix dựng hình học; mẫu `0x2B542C79` 10×6 ô, 41×39 px/ô), `DragManager` (ngưỡng 4 px, ghost không chặn hit-test, thả ngoài = huỷ an toàn), `PageSetModel` (`PageChanged` 1 lần/lần đổi), `Jigsaw` `Segment`→UV (`UiQuad.src`). **6 test tích hợp + 21 unit test**, workspace 92 binary 0 failed. **U2/U15/U27 chưa đối chứng client gốc**. Ảnh: `docs/assets/FEAT-10/matrix_2B542C79.png`.
  - ✅ **Task-10-08** (`[x]`, 2026-11-08): **cuộn + danh sách** — `ScrollModel` (thumb/tỉ lệ/nghịch đảo/wheel), `ListModel` (chọn, highlight, cuộn tới dòng, virtualized). **Chốt U4**: `SlideBegin/SlideEnd` là toạ độ **tương đối trong widget** (11/11 mẫu), sửa luôn lỗi vẽ thumb lệch chỗ. Số đo: `0x76CBE8C8` bar 15×216 slide `7..210` ⇒ thumb 8 px; list 10.000 dòng dựng 10 dòng ở **836 ns/frame**. **9 test mới**, workspace 91 binary 0 failed.
  - ✅ **Task-10-07** (`[x]`, 2026-11-08): **ô nhập `WndEdit`** — `EditText` theo ký tự Unicode, `EditInteraction` (focus/click-đặt-caret/gõ/chọn/clipboard/commit), caret nháy 500 ms, `MaxLen`, `Password`, `Type`. Đúng **4/4** ô thật (2 ô `Type=2`, max_len 12 và 6); NFC giữ nguyên byte, `MaxLen=6` = 6 char = 8 byte; `Ctrl+C` bị chặn khi `Password=1`. Thêm `Modifiers` vào `UiEvent::Key` và **pixel trắng `SOLID`** trong atlas để vẽ caret/nền chọn. Ảnh: [`caret_on`](docs/assets/FEAT-10/edit_caret_on_crop.png). **23 test mới**, workspace 90 binary 0 failed.
  - ✅ **Task-10-06** (`[x]`, 2026-11-08): **họ nút + tooltip + SFX + `Script=`**. `ButtonSpec` (4 trạng thái, màu `OverColor`/`CheckedColor`/`DisableColor`, `LabelYOffset`), `ButtonInteraction` (click trong/ngoài, toggle `CheckBox`, hold-repeat, `SfxSink`), `TooltipManager` (500 ms, tự lật), `parse_script` → `OpenScreen`. **964 nút**: 474 `$Tip`, 131 CheckBox, 49 Script (58 `OpenScreen`, 3 hỏng trong dữ liệu). **Lỗi thật:** click không tới nút vì ảnh trang trí che ⇒ thêm `hit_test_interactive`. **18 test mới**, workspace 88 binary 0 failed.
  - ✅ **Task-10-11** (`[x]`, 2026-11-08): **fix toàn bộ bug shell/render** — bỏ `ScreenStack` (một nguồn sự thật), đóng/mở theo `ScreenId` (LIFO đúng khi mọi root là `WidgetId(0,0)`), màu + viền chữ lên GPU (`styled_rich_text` + cache key có `color`), kéo `Moveable=1` nối `tree.dispatch` + `Esc` huỷ kéo trước, **đa màn hình** vẽ + route + bring-to-front + chặn modal, overlay `WndEdit` + hộp tooltip trong draw list, `tick(now_ms)` lặp `SendHoldMsg`/nháy caret, chuẩn hoá `stretch`/offset `.spr`/`Jigsaw2 Segment`/`Width=0`/root clip. Sửa thêm 2 bug phát sinh khi audit (`Esc` trong ô nhập đóng luôn màn hình; `Script=Open` ép modal). **Workspace 0 failed**; demo xuất `shell_multi.png` (3 màn hình, 283 quad, thiếu 0). Quy trình chống tái phát: [`ENGINEERING_QUALITY_GATE.md`](ENGINEERING_QUALITY_GATE.md).
  - Bằng chứng RE: [`docs/tasks/FEAT-10/RE-FINDINGS.md`](FEAT-10/RE-FINDINGS.md); kế hoạch: [`docs/tasks/FEAT-10/INDEX.md`](FEAT-10/INDEX.md).


