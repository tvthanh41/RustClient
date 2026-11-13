# MASTER TASK INDEX
## Project Progress Tracking & Token-Efficient Navigation for AI Agents

> **Instructions for AI Agents:**
> - This table provides a bird's-eye view of all task statuses across the entire project.
> - **Token-Efficient Rule:** When instructed to work on a feature, **ONLY READ THIS INDEX** to determine uncompleted tasks (`[ ]`), then navigate directly to the specific `Task-XX-YY.md` file. Never read all other task docs unless explicitly instructed.

---

## 📌 Master Feature & Task Matrix

| Feature ID | Subsystem Name | Total Tasks | Completed | In Progress | Planned | Specification Directory |
| :---: | :--- | :---: | :---: | :---: | :---: | :--- |
| **FEAT-01** | Virtual File System & PAK Archives | 4 | 4 | 0 | 0 | [`docs/tasks/FEAT-01/INDEX.md`](FEAT-01/INDEX.md) |
| **FEAT-02** | Window Initialization & Game Loop | 3 | 3 | 0 | 0 | [`docs/tasks/FEAT-02/INDEX.md`](FEAT-02/INDEX.md) |
| **FEAT-03** | Config Parsers & TSV/INI Tables | 3 | 3 | 0 | 0 | [`docs/tasks/FEAT-03/INDEX.md`](FEAT-03/INDEX.md) |
| **FEAT-04** | TCP Network Transport & Sessions | 6 | 6 | 0 | 0 | [`docs/tasks/FEAT-04/INDEX.md`](FEAT-04/INDEX.md) |
| **FEAT-05** | Protocol Codecs & Message Dispatcher | 13 | 13 | 0 | 0 | [`docs/tasks/FEAT-05/INDEX.md`](FEAT-05/INDEX.md) |
| **FEAT-06** | 2.5D Isometric Map & WGPU Render | 7 | 7 | 0 | 0 | [`docs/tasks/FEAT-06/INDEX.md`](FEAT-06/INDEX.md) |
| **FEAT-07** | 2D Sprites & 3D Character Paperdoll | 9 | 9 | 0 | 0 | [`docs/tasks/FEAT-07/INDEX.md`](FEAT-07/INDEX.md) |
| **FEAT-08** | Typography, TCVN3 & Rich-Text | 9 | 9 | 0 | 0 | [`docs/tasks/FEAT-08/INDEX.md`](FEAT-08/INDEX.md) |
| **FEAT-09** | SFX Audio System & BGM Streamer | 4 | 4 | 0 | 0 | [`docs/tasks/FEAT-09/INDEX.md`](FEAT-09/INDEX.md) |
| **FEAT-10** | DawnUI Widget Framework (57 controls) | 14 | 14 | 0 | 0 | [`docs/tasks/FEAT-10/INDEX.md`](FEAT-10/INDEX.md) · RE: [`RE-FINDINGS.md`](FEAT-10/RE-FINDINGS.md) |
| **FEAT-11** | World Entity Simulation & State Machine | 56 | 48 | 2 | 6 | [`docs/tasks/FEAT-11/INDEX.md`](FEAT-11/INDEX.md) · RE: [`RE-FINDINGS.md`](FEAT-11/RE-FINDINGS.md) |
| **FEAT-12** | Movement, A* Pathfinding & Latency Compensation | 4 | 0 | 0 | 4 | `docs/tasks/FEAT-12/INDEX.md` (Pending initialization) |
| **FEAT-13** | Combat, Martial Arts Skills & Missiles | 7 | 0 | 0 | 7 | `docs/tasks/FEAT-13/INDEX.md` (Pending initialization) |
| **FEAT-14** | Item System, Inventory F4 & Equipment F3 | 6 | 0 | 0 | 6 | `docs/tasks/FEAT-14/INDEX.md` (Pending initialization) |
| **FEAT-15** | Collection of 249 KUi UI Screens | 10 | 0 | 0 | 10 | `docs/tasks/FEAT-15/INDEX.md` (Pending initialization) |
| **FEAT-16** | NPC Dialogs, Merchant Shops & Quests | 4 | 0 | 0 | 4 | `docs/tasks/FEAT-16/INDEX.md` (Pending initialization) |
| **FEAT-17** | Chat Channels, Guilds, Parties & Trading | 4 | 0 | 0 | 4 | `docs/tasks/FEAT-17/INDEX.md` (Pending initialization) |
| **FEAT-18** | Lua Scripting VM & SmartEsc Hotkeys | 4 | 0 | 0 | 4 | `docs/tasks/FEAT-18/INDEX.md` (Pending initialization) |
| **FEAT-19** | Cross-Platform Linux/macOS & Packaging | 3 | 0 | 0 | 3 | `docs/tasks/FEAT-19/INDEX.md` (Pending initialization) |
| **FEAT-20** | Integration Bug Fixes & Infrastructure | 1 | 0 | 1 | 0 | [`docs/tasks/FEAT-20/INDEX.md`](FEAT-20/INDEX.md) |
| **TOTAL** | **20 Major Subsystems** | **171** | **120** | **3** | **48** | *(Historical ~590h estimate not recomputed; 11-06 revised from 4h to 34h)* |

> **Totals note (`2026-11-11`):** recomputed from the per-feature rows during the `Task-11-05-03` fix
> review — the FEAT-11 row had drifted to `16/6/0/9` (which sums to 15), so the previous `130/77/1/52`
> no longer matched the rows either. Re-recomputed after the `Task-11-05-04` fix review:
> `136/82/1/53` (FEAT-11 `21/10/0/11`). Re-recomputed again after the `Task-11-05-05` fix review:
> `138/82/1/55` (FEAT-11 `23/10/0/13`; new `Task-11-05-15..16`). Re-recomputed after `Task-11-05-06`:
> `138/83/1/54` (FEAT-11 `23/11/0/12`). Re-recomputed after the second `Task-11-05-05` fix-review pass:
> `139/83/1/55` (FEAT-11 `24/11/0/13`; new `Task-11-05-17`). Re-recomputed after `Task-11-05-07`:
> `139/84/1/54` (FEAT-11 `24/12/0/12`). The `Task-11-05-07` fix review found only
> documentation/comment issues — fixed in-review (framework §6.1), so no task-count change.
> Re-recomputed after `Task-11-05-10` (the `0x24` `+0x10b` title guard): `139/85/1/53`
> (FEAT-11 `24/13/0/11`). **Correction (`2026-11-11`, `Task-11-05-10` fix review):** the TOTAL
> row's Completed cell had drifted `+1` since the `Task-11-05-17` recomputation — that entry and
> the two after it had read `139/84/1/55`, `139/85/1/54` and `139/86/1/53` where the per-feature
> rows sum to `85+1+53 = 139`. The live row and the two stale figures above were corrected
> in-review (doc-only, framework §6.1). Re-recomputed after `Task-11-05-11` (the `KNpc`
> `+0x2cc` paperdoll field-map correction, doc-only): `139/86/1/52`
> (FEAT-11 `24/14/0/10`). Re-recomputed after `Task-11-05-13` (the `0x23` `+0x3d`
> state-flags remap): `139/87/1/51` (FEAT-11 `24/15/0/9`). Re-recomputed after `Task-11-05-16`
> (LOW batch: test mask typo, AC-4 anchor, attr-1 range, DoD consumer claim): `139/88/1/50`
> (FEAT-11 `24/16/0/8`).
> The `2026-11-12` Task-11-05-16 fix review is recorded in
> [its existing execution log](FEAT-11/Task-11-05-16.md#6-execution-log--living-bug-fix-log);
> documentation corrections only, no new tasks or count changes. Re-computed after `Task-11-05-17`
> (the `+0xf8` mode-nibble rename): `139/89/1/49` (FEAT-11 `24/17/0/7`).
> Re-computed after `Task-11-05-15` (the `0x25` `flags1` bit-3 deviation counter):
> `139/90/1/48` (FEAT-11 `24/18/0/6`).
> The `2026-11-12` Task-11-05-17 fix review is recorded in [its existing execution log](FEAT-11/Task-11-05-17.md#6-execution-log--living-bug-fix-log); documentation/comment corrections only, no new tasks or count changes. U-9 is deferred to existing planned `Task-11-06`.

---

> **Task-11-05-15 fix review (2026-11-12):** accepted diagnostic fallback with caveat; one Medium `0x6d` bit28 reporting gap opens [Task-11-05-18](FEAT-11/Task-11-05-18.md). Verdict/triage are in the existing [Task-11-05-15 log](FEAT-11/Task-11-05-15.md#6-execution-log--living-bug-fix-log). U-8 is deferred to planned Task-11-06; app diagnostics to Task-11-07. Totals: `140/90/1/49`, FEAT-11 `25/18/0/7`.
>
> Re-computed after `Task-11-05-18` (the `0x6d` bit28 deviation counter): `140/91/1/48` (FEAT-11 `25/19/0/6`).

> **Task-11-05-18 fix review (2026-11-12):** accepted `7b9e2fd` with the existing U-8/app-integration caveats; no new code findings or tasks. Added the missing wiring inventory in-review. Verdict, triage, binary evidence, and passing workspace/clippy/scoped-fmt checks are in the existing [task execution log](FEAT-11/Task-11-05-18.md#6-execution-log). Totals unchanged.
>
> Re-computed after `Task-11-05-12` (LOW batch: `secondary_name` U-7 probe, copy semantics, guard deviations): `140/92/1/47` (FEAT-11 `25/20/0/5`).

> **Task-11-05-12 fix review (`2026-11-12`):** accepted after in-review documentation/comment fixes; triage and reproducible evidence are in the existing [task log](FEAT-11/Task-11-05-12.md#fix-review--2026-11-12). U-7 is assigned to planned Task-11-06. No new tasks or count changes.
>
> Re-computed after `Task-11-05-08` (LOW batch F1–F4: shared anomalous-sex helper + counter, orphan series-enum removal, FEAT-05 dated correction, level wording): `140/93/1/46` (FEAT-11 `25/21/0/4`).
>
> Re-computed after `Task-11-05-09` (LOW batch F1–F3: `0xF7` feature-flag mask, `+0xee` sign-extension docs, `rg` evidence correction): `140/94/1/45` (FEAT-11 `25/22/0/3`).
>
> **Task-11-05-09 fix review (`2026-11-12`):** accepted within scope with one wording fix in-review;
> existing task §6 records triage and the Task-20-01 workspace-test caveat. No new tasks or count changes.
>
> Re-computed after `Task-11-05-14` (LOW batch L1–L4: two-branch `FUN_0050f6f0` wording, shared
> `SetMpsPos` side-effect debt with `TODO(FEAT-11-05-14)`, fresh-vs-duplicate default-coordinate
> note, recenter-only failure docs, U-2 retarget with `FUN_00494f90` probe): `140/95/1/44`
> (FEAT-11 `25/23/0/2`).

> **Planning review 2026-11-12:** [Task-11-06](FEAT-11/Task-11-06.md) split into [01..09](FEAT-11/INDEX.md#210-task-11-06-implementation-decomposition-2026-11-12), 34.0h total. These are planned implementation slices, not remediation bugs. Primary retained; totals now **149/95/1/53**, FEAT-11 **34/23/0/11**. No implementation completed. [Review and triage](FEAT-11/REVIEW-Task-11-06.md). U-7 -> 11-06-07; U-8 -> 11-06-06; U-9 -> 11-06-05.
>
> Re-computed after `Task-11-06-01` (normal-NPC CPU resource loading: `visual_resources` module, `NpcVisualError` separation, `world_visual_resource_tests` 2/2): `149/96/1/52` (FEAT-11 `34/24/0/10`). Workspace failed on the known tracked Task-20-01 `terrain_tests` teardown crash (`0xC0000409`, after `ok`).

## 🎯 Feature Execution Status & Milestone Summary
- ✅ **FEAT-07: 2D Sprites & 3D Character Paperdoll** — 100% completed (Task-07-01..09) and merged into `main`.
- ✅ **FEAT-08: Typography, TCVN3 & Rich-Text** — **9/9 tasks completed** and **merged into `main`** (merge commit `717107f`). **Task-08-01 `[x]`** (TCVN3 table), **Task-08-02 `[x]`** (code pages + GBK + mixed), **Task-08-03 `[x]`** (rich-text + 44 colors + encoded text), **Task-08-04 `[x]`** (`ASF` bitmap font), **Task-08-05 `[x]`** (layout), **Task-08-06 `[x]`** (GPU atlas + pipeline), **Task-08-07 `[x]`** (5-page demo + 5 PNGs + verification report), **Task-08-08 `[x]`** (CJK D+), **Task-08-09 `[x]`** (key hint caps). **Decompiled and cross-checked via Ghidra 12.1.4 (see `docs/tasks/FEAT-08/GHIDRA-FINDINGS.md`).**
- ✅ **FEAT-09: SFX Audio System & BGM Streamer** — **4/4 tasks completed** and **merged into `main`** (merge commit `8b3465d`). Backend **`kira 0.12.6`**; decodes **876/876** `sound.pak` entries (WAV/MP3/AIFF + MP3-in-WAV); BGM + **1.5s crossfade**; SFX preloading **30/30** (including GBK names), **3 voices/sound**, 32 max voices + voice stealing, pinned LRU cache, latency **24.9 µs**; **4-bus mixer 0..100** + `UserData\audio.ini`; **2D spatial audio** + **map→music lookup** (`[LIST]` 54 / `[MAP]` 207, 0 missing hashes). **120 crate tests green**, workspace tests and clippy 100% clean. RE evidence: [`docs/tasks/FEAT-09/RE-FINDINGS.md`](FEAT-09/RE-FINDINGS.md).
- ✅ **FEAT-10: DawnUI Base Widget Framework (KWnd)** — **14/14 tasks completed 100%**, fully implementing **Task-10-01..10-14** (including B8 Dock Measure fix and Headless WGPU Render Demo for F3, F4, F5 exported to PNG). **Reviewed, verified, and merged into `main`** (commit `69fde43`).
- 🆕 **FEAT-20: Integration Bug Fixes & Infrastructure Reliability** — Living feature tracking out-of-scope defects (each bug receives a task + code `B-xx` with reproducible evidence). Initial task: **Task-20-01 `[~]`** — Investigating crash `0xC0000409` in `jx2-render --test terrain_tests`: root-caused to `atio6axx.dll` (AMD OpenGL ICD, offset `0x288ffa9`) occurring **after test reports `ok`** during wgpu teardown due to `Instance::default()` loading GL backends alongside Vulkan; frequency **1/146** (default) vs **0/60** (single backend). Mitigation plan outlined in task doc.
  - ✅ **Task-10-01** (`[x]`, 2026-11-08): crate `crates/jx2-ui` + **DawnUI layout parser** + loader `ui.pak`. Real measurements: 491 entries → **221 layouts**, **5,657 sections**, **3,705** `._WndType` declarations, **24** `._prototype`, **1,104** `._Parent` resolves + **3,665** implicit `[Main]` parents, **0** cycles. **28 synthetic tests + 7 real asset tests + 1 doctest green**; clippy/fmt clean.
  - ✅ **Task-10-02** (`[x]`, 2026-11-08): **Widget tree** (generational arena, use-after-free proof), **zero-allocation z-order hit-testing** (0 allocations across 20,000 calls), absolute coordinates + clip rect inheritance, capture/bubble dispatch, **`Moveable` window dragging**. Drove **5,657 widgets** across 221 layouts, max depth 7. **36 + 1 new tests green**; workspace 80 binaries 0 failed.
  - ✅ **Task-10-03** (`[x]`, 2026-11-08): **WPF-style layout engine** (`Dock`/`Stack`/`Canvas` + `LastChildFill`), inherited alignment, `AutoAglin`, `FollowSize`, resolution overrides (1024/1280/1920). **221 layouts × 3 viewports = 663 passes**, **0.032 ms/tree** (release). Real data: **63 containers** (Dock 37, Stack 21, Canvas 5); discovered `UseLayout=1` does **not** activate engine. **24 new tests green**.
  - ✅ **Task-10-04** (`[x]`, 2026-11-08): **UI render pipeline** (CPU draw list, shelf-packed sprite atlas, batched by `(texture, scissor)`, glyph text from atlas, text layout cache). **Rendered real screens to PNG for the first time**: [`Lucky enhance`](../assets/FEAT-10/render_lucky_enhance_0x002F184F.png) · [`Dock ranking`](../assets/FEAT-10/render_ranking_dock_0x76CBE8C8.png) · [`218-widget window`](../assets/FEAT-10/render_big_0xE1BF0AD9.png). **0 missing sprites**; 14 items → 6 batches. Real bug fixed: parser preserving spaces in `$Text`/`$PrefixText`; texture `*Srgb` color space correction. **21 new tests green**.
  - ✅ **Task-10-05** (`[x]`, 2026-11-08): **Image + Text controls** (`widgets/`: 17 `Behavior` kinds, `ImageSpec`/`MovingImageSpec`/`TextSpec`/`RichSpec`). Scanned **all 5,657 widgets**: Window 2,502 · Image 1,066 · Button 964 · Text 937 · … **0 panics**, 1,313 text commands / 22,007 characters, 2 animated images (12 frames) **rendered accurately on first pass**; rich-text `0x3FE8B771` = 16 spans + 5 `embedpic`. `MaxLen` follows Unicode characters, `Password`, `$PrefixText` preserves spaces. **24 new tests green**.
  - ✅ **Task-10-10** (`[x]`, 2026-11-08): **Shell + Acceptance** — `DawnUiShell` (221 layouts, screen stack, input routing, unified draw list), `ScreenStack` + `SmartEsc` (identifying screens by `ScreenId`), `ScrollInteraction`. Opened 3 real screens and exported PNGs; CPU **68.7 µs/frame**. **9 shell tests green**, workspace **93 binaries 0 failed**.
  - ✅ **Task-10-09** (`[x]`, 2026-11-08): **Grid matrix + Drag-and-drop + Tabs** — `MatrixGeometry` (18/18 matrices construct geometry; sample `0x2B542C79` 10×6 cells, 41×39 px/cell), `DragManager` (4 px threshold, ghost bypasses hit-testing, safe drop outside cancels), `PageSetModel` (`PageChanged` once per tab switch), `Jigsaw` `Segment`→UV mapping. **6 integration tests + 21 unit tests green**.
  - ✅ **Task-10-08** (`[x]`, 2026-11-08): **Scrollbars + Lists** — `ScrollModel` (thumb/ratio/inversion/wheel), `ListModel` (selection, highlight, scroll-to-index, virtualized). **Resolved U4**: `SlideBegin/SlideEnd` are coordinates **relative to widget bounds** (11/11 samples), eliminating thumb displacement. Benchmark: 10,000-row list renders 10 visible items in **836 ns/frame**. **9 new tests green**.
  - ✅ **Task-10-07** (`[x]`, 2026-11-08): **Input Box `WndEdit`** — `EditText` with Unicode character awareness, `EditInteraction` (focus/click caret/typing/selection/clipboard/commit), 500ms caret blink, `MaxLen`, `Password`, `Type`. Accurate on **4/4** real fields; NFC preservation; `Ctrl+C` blocked on `Password=1`. Added `Modifiers` to `UiEvent::Key` and white pixel `SOLID` in atlas for caret/selection. **23 new tests green**.
  - ✅ **Task-10-06** (`[x]`, 2026-11-08): **Buttons + Tooltips + SFX + `Script=`** — `ButtonSpec` (4 states, `OverColor`/`CheckedColor`/`DisableColor`, `LabelYOffset`), `ButtonInteraction` (click inside/outside, toggle `CheckBox`, hold-repeat, `SfxSink`), `TooltipManager` (500ms delay, auto-flip), `parse_script` → `OpenScreen`. **964 buttons**: 474 `$Tip`, 131 CheckBox, 49 Script. Real bug fixed: decorative images blocking clicks ⇒ introduced `hit_test_interactive`. **18 new tests green**.
  - ✅ **Task-10-11** (`[x]`, 2026-11-08): **Shell/Render Bug Resolution** — Removed `ScreenStack` (single source of truth), open/close via `ScreenId` (correct LIFO when roots share `WidgetId(0,0)`), text color/border to GPU (`styled_rich_text` + cache key with `color`), `Moveable=1` dragging wired to `tree.dispatch` + `Esc` cancels drag first, **multi-screen** draw + routing + bring-to-front + modal blocking, overlay `WndEdit` + tooltip box in draw list, `tick(now_ms)` repeats `SendHoldMsg` / blinks caret. **Workspace 0 failed**.
  - ✅ **Task-10-12** (`[x]`, 2026-11-08): **Post-Review Parity & Invariants** — `SpriteDimensions` + `UiTree::resolve_natural_sizes` propagate `.spr` canvas sizes to CPU (56 `Width=0/Height=0` buttons clickable across `ui.pak`, `[btnFilterWnd]` shows label), removed `Jigsaw`/`Jigsaw2` from `INTERACTIVE` (94 `Moveable` windows draggable, `Arrow` cursor), blocked window drag when controls lie beneath cursor, modal z-order invariant (`move_to_top` ceiling + dedupe by `hash`), `UiTree::release_pressed` (single source of truth for clearing pressed state), `refresh_cursor` + `cursor_at` prioritizing `drag_owner`, `measure_tooltip_size` measuring via `TextMetrics` after tag stripping (+ `tip_text` for all widgets: 726 `$Tip`), `resolve_thumb_button` repositioning thumb `[<bar>_Btn]` according to `ScrollModel`. Added **6 invariant tests scanning all real assets** (`parity_invariants_tests.rs`).
  - ✅ **Task-10-14** (`[x]`, 2026-11-08 — **P0**): **Post-Review Seam & Scrollbar Ownership** — Closed 5 seam defects: S1 (CPU owns `<bar>_Btn`, visibility toggled by range, **centered per RE `SetSlideBtnPos`** at `(106, 102, 15, 15)`, hit box sized from `.spr` canvas); S2 (modal lock in `move_to_top` does not eclipse Help window); S3 (tooltips `multiline: true`, `v_align: 0`, tag stripping + suppressed during scroll drag); S4 (wired `ButtonInteraction::hovered_with_tip` to `tip_target`); S5 (rebind preserves `pos` on resize/late sprite loading). 36/36 shell tests green.
  - ✅ **Task-10-13** (`[x]`, 2026-11-09): **Dock `Measure` Pass (B8) & F3, F4, F5 Render Demo** — Implemented two-pass layout: `Measure Pass` (computes `desired_size` bottom-up) and `Arrange Pass` (positions children top-down), normalized component hierarchy for `LayOut_Type=Dock/Stack`, corrected `DummyWnd=1` handling so root dummy containers do not abort traversal. Exported 4 PNG demo artifacts (`render_f3_role_equip_0x3C652479.png`, `render_f4_bag_0x2B542C79.png`, `render_f5_skills_0x0A535919.png`, `render_f3_f4_combined_1024x768.png`). 3 Dock tests + 4 WGPU render demo tests 100% green.
  - RE Evidence: [`docs/tasks/FEAT-10/RE-FINDINGS.md`](FEAT-10/RE-FINDINGS.md); detailed plan: [`docs/tasks/FEAT-10/INDEX.md`](FEAT-10/INDEX.md).

- **FEAT-11 (World Entity Simulation & State Machine — `crates/jx2-world`):**
  - Planned: 7 primary tasks (TASK-11-01 to TASK-11-07) + 7 third-review remediation sub-tasks
    (TASK-11-05-01 to TASK-11-05-07) + fix-review batches (TASK-11-05-08/09 for Task-11-05-01/02,
    TASK-11-05-10..12 for Task-11-05-03, TASK-11-05-13..14 for Task-11-05-04, and
    TASK-11-05-15..17 for Task-11-05-05).
  - ✅ **Task-11-01** (`[x]`, 2026-11-09): crate `crates/jx2-world` + `SlotMap` generational arena + `\settings\npcs.txt` KTabFile parser (7-row legend handling, mixed TCVN3/GBK per-column decoding, 53/54-column support, fallback walk speed 8, template 4 "Cọc gỗ" / 木人桩 verified) + `\settings\player\player_setting.ini` (walk: 5, run: 14) + `WorldState` (dual SlotMap/HashMap index, local-player remove protection, duplicate dw_id rejection). 8 tests green, clippy/fmt clean.
  - ✅ **Task-11-02** (`[x]`, 2026-11-09): `KRegion` (16x32 cell occupancy grid + `Vec<EntityKey>`) + `KSubWorld` (`m_Region[9]` active window + recentering preserving overlapping regions + remote entity pruning with local player protection) + `jx2_render::coords` canonical single-source-of-truth integration + atomic cross-region handover. 6 integration tests green, workspace 0 failed, clippy/fmt clean.
  - ✅ **Task-11-03** (`[x]`, 2026-11-10): 29-state `NpcDoing` FSM + `NpcCommand` priority guards (`CanChangeDoing`), bit-exact 64-direction sine-table `dir64_from_delta`, Q22.10 sub-cell `MoveOneStep` stepping, `NpcDoing -> LogicalAction` bridge, knockback speed clamp, and `None2 -> Attack2` paint mapping. FSM/movement integration tests green, workspace 0 failed, clippy/fmt clean.
  - ✅ **Task-11-04** (`[x]`, 2026-11-10): `crates/jx2-protocol` S2C opcode table & wire codec overhaul (`0x22` `S2cSyncWorld` 14B, `0x24` `S2cNpcNormalSync` verified spawn offsets + equipment/state/title/name, `0x25` `S2cNpcPosMinSync` 17B, `0x27` `S2cNpcSecondarySync` 23B (id at `+0x05`, `+0x01..+0x04` padding), `0x29` `S2cNpcRemoveSync` 9B, `0x2a` `S2cNpcDeathSync` 9B, `0x40` `S2cNpcSyncWithoutPos` 25B per-axis 24-bit coords, `0x6d` `S2cNpcMinSync` 9B state-only `NpcMinFlags`, `0x7e` `S2cNpcMedSync` 21B, `PackedNpcPosition` 24-bit MPS packer, `C2sNpcRequest` 6B `0x26` sub0, `0x2b..=0x2f` routed to `RawUnknown` with `TODO(FEAT-12-OBJECTS-MISSILES)`, `0x31` `CleanEnhance2Room` preserved at `Fixed(4)`). All tests and clippy green across workspace.
  - ✅ **Task-11-05** (`[x]`, 2026-11-10): `WorldSyncHandler` (`crates/jx2-world/src/sync.rs`) for `0x22` `SyncWorld` (clears entities + recenters), `0x23` local player (default cell; the login-position correction is tracked in Task-11-05-04, `current_camp` table), `0x24` spawn/update (template fallback, Player-only equipment, kind-13 flag, no packed life, command-id→doing), `0x25` interpolation (local >400 / remote >200 snap, `50 < d ≤ 200` walk only in `NpcDoing::None`, sub-world entry gate, three snap gates + `flag_bit30` priming, non-local life/dir, `flags2`/`doing_hint`, camp after movement), `0x26` raw-command mapping with local-player filter and skill id/level from `param_z`, `0x27` face-source/forced-move (no Hurt), `0x29`/`0x2a` (local-only command 8), `0x40` provisional spawn + `duration_s * 18`, `0x6d` gated state-only, `0x7e` positional sync, and 254-capped/18-tick-throttled `0x26` sub0 recovery requests. Independent review (HIGH-1..6, MEDIUM-1..9, LOW-1) and follow-up review (same-packet `flag_bit30`, `0x6d` flag2, cmd 8 effects, extra slots, `0x23` layout, frame counts) verified against `z_unpacked.exe`; `NpcCommandKind` numeric table remapped and `S2cPlayerNormalSync` aligned to the handler offsets. 9 seam tests (44 `jx2-world` tests) green, workspace tests/clippy/fmt clean. Production wiring remains the Task-11-07 hand-off.
  - 🆕 **Third-review remediation (`2026-11-11`)**: [`REVIEW-Task-11-05.md`](FEAT-11/REVIEW-Task-11-05.md) was independently validated (11/11 findings valid or valid-with-caveat, 0 rejected). Six HIGH/MEDIUM findings each received an atomic task and all LOW findings were consolidated into one batch task: **Task-11-05-01..07**. Recommended order: `01 → 02 → 03` (shared `S2cPlayerNormalSync` migration), then `04 → 05 → 06 → 07`. Open unknowns U-1..U-6 are owned inside those tasks.
  - ✅ **Task-11-05-01** (`[x]`, 2026-11-11): `0x23` identity header remap (review HIGH-1) — `S2cPlayerNormalSync` now carries the three distinct bytes `sex` (`+0x07`), `figure` (`+0x08`), `level` (`+0x09`) per `FUN_004e2a90`; `RoleSex` wire values remapped to `1 = Male` / `2 = Female` with a pure `from_wire` interpretation helper (anomalous bytes are kept raw + `tracing::debug!`-logged, never rejected); the fabricated five-element `series` field and the packed `encode/decode_sex_and_series` helpers were deleted (`series` is owned by `0x24` only, still U-4 on its `+0x18` slot); `WorldEntity` gained `sex`/`figure` (`TODO(FEAT-11-06A)` hand-off to Task-11-06). 6 new/renamed tests green (12 `network_sync_tests`, 7 `player_tests`, 6 dispatcher tests), workspace tests/clippy/fmt clean.
  - 🔎 **Task-11-05-01 fix review (`2026-11-11`)**: [`REVIEW-Task-11-05-01.md`](FEAT-11/REVIEW-Task-11-05-01.md) re-derived the remap from **both** canonical binaries (`z_unpacked.exe` `0x4e2bcf..0x4e2c02` and `SO2GameSvrD_unpacked.bin` `0x648e12..0x648f5a`, which writes raw bytes — no packed nibble) and **accepted** the fix (AC-1..AC-7 met; 7/6/12 targeted tests, workspace/clippy/fmt clean). Four Low leftovers (spawn-path anomaly telemetry, orphaned protocol `FiveElementsSeries`, stale FEAT-05 packed-layout spec, level signedness wording) are consolidated into **Task-11-05-08**; the stale `SetMpsPos` doc remains with Task-11-05-04.
  - ✅ **Task-11-05-02** (`[x]`, 2026-11-11): `0x23` tail remap (review HIGH-2) — removed the mislabelled `money`/`save_money` (`+0x3f/+0x43` are raw attribute-2/3 payload dwords on `player+0x200`, `VA 0x004e2e3f..0x004e2e68`, semantics U-1) and the opaque `extended_fields[37]` blob; the `+0xec..+0x110` tail is now named (`feature_flags` = seven **global** booleans, never OR-ed into `entity_flags`; `player_word_ee` → `player+0x6660`; `money_candidate: MoneyCandidate` = the `player+0x65f0` block applied via `FUN_005a6d50`, kept a **candidate only** pending U-6; `stat_f9` → `KNpc+0x38cc`; raw `stat_fd`/`stat_101` → `KNpc+0x38d4` and raw `stat_105`/`stat_109` → `KNpc+0x38d8` with net last-write-wins collapse in the mirror; `tong_name_id` → `KNpc+0x264`), packet stays 273 bytes; `WorldEntity` gained `player_normal_sync_mirror: PlayerNormalSyncMirror` (re-uses `jx2_protocol::player::MoneyCandidate`, single mapping helper on both spawn/update paths, tail replaced — never accumulated — on every `0x23`). 6 new tests (2 offset/roundtrip in `player_tests`, 4 seam tests in `network_sync_tests`), 9/6/16 suites green, workspace tests/clippy/fmt clean.
  - 🔎 **Task-11-05-02 fix review (`2026-11-11`)**: in-session review of commit `39ef10e` re-derived the whole `+0xec..+0x110` tail on **both** canonical binaries (client `0x004e2d04..0x004e2f09` + `0x004e2f97..0x004e302a`; server `0x00648d4c..0x006491cd`, which writes the same eleven tail fields and duplicates `+0xfd/+0x101` from one source and `+0x105/+0x109` from another) and **accepted** the fix (AC-1..AC-7 met; 9/6/16 targeted tests, workspace/clippy/fmt clean; no functional defect). Three Low leftovers (feature-flag test mask `0xB7` labelled "seven booleans"; undocumented `movsx` widening of `+0xee`; a false `rg "save_money|extended_fields"` → 0-matches evidence line) are consolidated into **Task-11-05-09**; `REVIEW-Task-11-05.md` §6.3 HIGH-2 status corrected to `[x]`.
  - 🆕 **Task-11-05-09** (`[ ]`, 2026-11-11): [`LOW batch`](FEAT-11/Task-11-05-09.md) for the Task-11-05-02 fix review — truthful feature-flag test mask (cover the seven client-consumed bits), `+0xee` sign-extension documentation (`i16 as i32` consumer rule, raw `u16` type unchanged), and a dated correction of the `rg` evidence line. No wire/behaviour change; U-1/U-6 and the `0x24` orphan fields stay out of scope.
  - ✅ **Task-11-05-03** (`[x]`, 2026-11-11): `0x23` string slots (review MEDIUM-2) — `+0x8c` → `stall_name` (`KNpc+0x1ec`, copied length at `+0x20c`), `+0xac` → `name` (`KNpc+0x84`, length at `+0xa4`), `+0xcc` → `secondary_name` (`KNpc+0x2ac` via `FUN_004abc00`); `title`/`nick_name` removed from `S2cPlayerNormalSync`, no `0x23` code path writes `WorldEntity.title` (title is `0x24` `+0x10b` only), and `WorldEntity.secondary_name` is filled by both producers (`0x23` `+0xcc`, `0x24` `+0xcb`). New wire/round-trip tests in `player_tests` plus 3 seam tests; 11/6/19/9 targeted suites green.
  - 🔎 **Task-11-05-03 fix review (`2026-11-11`)**: in-session review of the committed fix (no review document) re-derived the whole `0x23` string block from `z_unpacked.exe` (`0x004e2a90..0x004e3046`: `+0x8c`→`0x004e2eb9`, `+0xac`→`0x004e2b8f`, `+0xcc`→`0x004e2eec`, and **no** write to `npc+0x33f4`) and **accepted** it (AC-1..AC-6 met; gates green). Opened **Task-11-05-10** (Medium — the `0x24` `+0x10b` title copy must keep the client's non-empty guard, `VA 0x004e3217`), **Task-11-05-11** (Medium — the `RE-FINDINGS` `KNpc` paperdoll span `+0x294..+0x2f0` overlaps the verified `+0x2ac..+0x2cc` string slot; every equipment writer starts at `+0x2cc`), and **Task-11-05-12** (Low batch — `secondary_name` consumer/`U-7` probe, `FUN_004abc00` copy semantics, `0x24` name-guard deviation, index totals).
  - ✅ **Task-11-05-10** (`[x]`, 2026-11-11): `0x24` `+0x10b` title non-empty guard (MEDIUM M-1 from the `Task-11-05-03` fix review) — `apply_npc_normal` copies the title only when the wire field is non-empty, matching the client's `movsx`/`test`/`je` skip (`VA 0x004e320e..0x004e3217`; `strncpy` `0x004e322f`, renderer apply `0x004e3255`), so a repeat `0x24` with a zeroed title no longer wipes a title the entity already had; new seam test `npc_normal_sync_empty_title_preserves_existing_title` (spawn → empty duplicate → non-empty duplicate). 31/31 `network_sync_tests`, 13/13 `player_tests`, workspace tests/clippy/fmt clean.
  - ✅ **Task-11-05-11** (`[x]`, 2026-11-12): [`KNpc` field-map correction](FEAT-11/Task-11-05-11.md) — §6 now lists the `+0x2cc..+0x2f2` paperdoll block (all five setter `VA`s), the `+0x2ac..+0x2cc` secondary-name row, and `+0x294..+0x2ac` as an explicit unknown with a dated correction; gap recorded in §9/`INDEX.md` §5. Doc-only, no code change.
  - 🆕 **Task-11-05-12** (`[ ]`, 2026-11-11): [`LOW batch`](FEAT-11/Task-11-05-12.md) — consumer anchor + `U-7` probe, copy-semantics docs, guard-deviation notes, `MASTER_TASK_INDEX` totals.
  - ✅ **Task-11-05-04** (`[x]`, 2026-11-11): `0x23` login position (review MEDIUM-3) — `on_player_normal_sync` now applies `+0x35/+0x39` (**MPS pixels**, canonical `>> 9`/`>> 10`) to the local player on all three paths (existing-local, `0x24`-bind, fresh spawn) through a new `apply_login_position` helper → `WorldState::set_entity_mps_pos` (single position path, local-player recenter preserved); either axis negative skips the write (`jl` per axis, `VA 0x004e2e70..0x004e2eb1`); failures warn and keep the default coordinate; the "handler never calls `SetMpsPos`" doc claim removed and **U-2** (`[npc+0x4c]` method gate) recorded as a documented deviation (`TODO(FEAT-11-05-14)`). 4 new seam tests (23 `network_sync_tests`, 58 `jx2-world` total) green; workspace tests/clippy/fmt clean.
  - 🔎 **Task-11-05-04 fix review (`2026-11-11`)**: in-session review of commit `2490173` **accepted** the login-position fix (AC-1..AC-5 met; 23/23 `network_sync_tests`, workspace/clippy/fmt clean; `>> 9`/`>> 10` re-derived from `FUN_00553840`). Two follow-ups were opened: **Task-11-05-13** (Medium — `0x23` `+0x3d` is the player **state-flags** word consumed by `FUN_0050ab70` (`VA 0x004e2daa..0x004e2dbc`) and produced by `FUN_0064e624` (`VA 0x0064907a`); Rust calls it `sub_world_id`, has no consumer and drops all 13 flag bits plus the sex/visibility bits) and **Task-11-05-14** (Low batch — the U-2 caveat omits the non-matching `0x50f805` walk branch and the `SetMpsPos` side effects `0x1000000`/`FUN_0049d170(0xd)`; default-coordinate/failure docs are inaccurate; U-2 had no tracked owner).
  - ✅ **Task-11-05-13** (`[x]`, 2026-11-12): [`0x23 +0x3d state-flags remap`](FEAT-11/Task-11-05-13.md) — `state_flags` replaces `sub_world_id` (wire-identical); shared `apply_player_state_flags` helper on spawn + both update paths (13 masks set/clear, sex last-write-wins, `hidden_by_state_flag` + `TODO(FEAT-11-06A)`); 4 new tests; `RE-FINDINGS` §3.7/§6.2 corrected. Gates green (14/34 targeted, packages, workspace excl. render/ui, clippy, fmt).
  - 🔎 **Task-11-05-13 fix review (`2026-11-12`, in-session; no separate review document)**: re-derived the `0x23` read/call order, the `FUN_0050ab70` 15-bit map and the `FUN_0064e624` inverse map from the canonical `z_unpacked.exe`/`SO2GameSvrD_unpacked.bin` and **accepted** the fix (AC-1..AC-6 met; 14/6/34 targeted, full workspace, workspace clippy `-D warnings`, fmt green). Only documentation/comment issues were found and **fixed in-review** (framework §6.1, no sub-task): the stale bind-path test comment, the AC-3 anomalous-raw overclaim, the `entity.rs` raw/bool + polarity caveat, and the missing bit `0x8000`/player-kind-gate notes. The `0x1000` polarity caveat is owned by `TODO(FEAT-11-06A)`; totals stay `139/87/1/51`.
  - 🆕 **Task-11-05-14** (`[ ]`, 2026-11-11): [`LOW batch`](FEAT-11/Task-11-05-14.md) — correct the U-2/branch wording, name the `SetMpsPos` side-effect debt, fix the default-coordinate/failure docs, and retarget U-2 to `TODO(FEAT-11-05-14)` with a concrete `FUN_00494f90` `+0x4c` probe; docs/tracking only.
  - ✅ **Task-11-05-05** (`[x]`, 2026-11-11): `0x25` non-local flag trio (review MEDIUM-1) — new `apply_pos_min_flag_trio` helper applies `0x0020_0000`/`0x0800_0000`/`0x0004_0000` from `flags1` bits `6/5/7` in the non-local block (`VA 0x004e48a6..0x004e48da` → `0x004e4970..0x004e499e`) and is shared with `0x6d` (`flag2`/`bit29`/`bit30`), removing the duplicated bit assignments; attr-1 = 100 is documented as implicit in the percent life model (`TODO(FEAT-11-05-05)`). 3 seam tests added (26 `network_sync_tests`), workspace/clippy/fmt clean.
  - 🔎 **Task-11-05-05 fix review (`2026-11-11`)**: in-session review of commit `2f04e33` **accepted** the fix (trio mapping, `0x6d` parity and the implicit attr-1 baseline re-derived from `z_unpacked.exe`; 26/26 targeted, workspace/clippy/fmt clean). Opened **Task-11-05-15** (Medium — `0x25` `flags1` bit 3 is a player-only state bit consumed via `KPlayer+0x668c` bit `0x4` + a `KNpcRes(+0xe64)` mode toggle at `VA 0x004e4f3a..0x004e4ff0`; Rust drops it; U-8) and **Task-11-05-16** (Low batch — test mask typo `0x8204_0000`→`0x0824_0000`, AC-4 anchor labelling, attr-1 range `0x004e4946..0x004e4955`, DoD consumer claim).
  - ✅ **Task-11-05-06** (`[x]`, 2026-11-11): cmd-8 death-cast side effects (review MEDIUM-4) — `apply_cmd8_death_cast` shared by `0x26` cmd 8 and `0x2a`: life attr 2 = 1, `attr_c1 = 0`, `attr_c2 = 0`, `map_z = 0`, `[+0xf0] |= 2`, entity flag `0x80`, doing `Skill`, frames `0x36` (`FUN_004a2a60`, `VA 0x004a2a60..0x004a2ef2`); detached-entity gate records `stats.skipped_detached` instead of silently skipping; `DEATH_PURGE_BUFF_ID_RANGES` exported for `TODO(FEAT-13-BUFFS)`. 4 seam tests (30 `network_sync_tests`), workspace/clippy/fmt clean.
  - 🔎 **Task-11-05-05 second fix review (`2026-11-11`)**: re-accepted commit `2f04e33` (all trio/attr-1 addresses re-disassembled; 30/30 targeted, workspace/clippy/fmt clean) and opened **Task-11-05-17** (Medium — the `+0xf8` mirror stores the raw `flags2` word, but the client stores only the 4-bit `mode_val` nibble `(flags2 >> 1) & 0xf` at `VA 0x004e4918`; `flag0` is transient; U-9 owns the `KNpc+0xf8` reader probe at `VA 0x004ae23f..0x004ae26f`).
  - ✅ **Task-11-05-17** (`[x]`, 2026-11-12): [`0x25 flags2 mirror fidelity`](FEAT-11/Task-11-05-17.md) — `WorldEntity.flags2: u16` → `mode_val: u8`, storing `(flags2 >> 1) & 0xf` for every entity (`VA 0x004e4918`); raw-word assertion replaced by `assert_eq!(entity.mode_val, 3)`; new seam test `pos_min_stores_mode_nibble` (nibble `0/3/5/7/15`, local + non-local, `flag0`-only → `0`, attr `0xc1` bits unchanged); dated `+0xf8` corrections in `Task-11-05.md`/`REVIEW-Task-11-05.md` (`RE-FINDINGS.md` §3.8/§9 already carried them). 70/70 `jx2-world`, workspace `ok`, clippy/fmt clean.
   - ✅ **Task-11-05-15** (`[x]`, 2026-11-12): [`0x25 flags1 bit 3`](FEAT-11/Task-11-05-15.md) — U-8 bounded (no gameplay name proven); kind-gated `SyncStats::unapplied_player_state_bit3` deviation counter + `TODO(FEAT-11-05-15)` / `TODO(FEAT-11-06A)`; new seam test `pos_min_flags1_bit3_player_state`. 36/36 `network_sync_tests`, workspace `ok`, clippy `-D warnings`, fmt clean.
  - ✅ **Task-11-05-07** (`[x]`, 2026-11-11): LOW-1..LOW-5 batch (review LOW findings) — `+0x31` → `attr_11_raw` (attribute `0x11`), `+0x0c` → `aux_0c` (`FUN_0053cdc0`/`npc+0x210`), `exp: i64` split into `exp_low`/`exp_high` (wire-identical), `player_life_percent` counter-evidence + U-3, TODO anchors (`current_camp`/`min_flags` → `TODO(FEAT-11-06A)`, `initial_command_*` keeps `TODO(FEAT-11-05I)`), `series` U-4 doc. 2 new seam tests (13 `player_tests`, 30 `network_sync_tests`), workspace/clippy/fmt clean. No wire/behaviour change.
  - 🔎 **Task-11-05-07 fix review (`2026-11-11`)**: accepted commit `aae1a46` (LOW-1..5 VAs re-disassembled from the canonical binary; the `0x25`/`0x6d` attr-1 = 100 asymmetry re-proven at `VA 0x004e4946..0x004e496b` / `0x004e4362..0x004e4387`; `+0x0b` confirmed unread by two scan methods; 13/10/6/30 targeted, workspace/clippy/fmt clean). Only documentation/comment issues were found and were **fixed in-review** (framework §6.1, no sub-task): the `Task-11-05-07.md` §1.1 snippet labels and the `player_tests.rs:140` `raw_0c` comment; the stale `REVIEW-Task-11-05.md` §6.3 rows for `Task-11-05-05/06/07` were corrected in the same pass.
  - RE Evidence: [`docs/tasks/FEAT-11/RE-FINDINGS.md`](FEAT-11/RE-FINDINGS.md); detailed plan: [`docs/tasks/FEAT-11/INDEX.md`](FEAT-11/INDEX.md).


> **Task-11-06-01 implementation review (2026-11-12):** changes required; acceptance reopened. Findings/triage in the [existing task log](FEAT-11/Task-11-06-01.md#61-implementation-review---2026-11-12). New tasks: [11-06-10](FEAT-11/Task-11-06-10.md) non-finite geometry (Medium), [11-06-11](FEAT-11/Task-11-06-11.md) resource sharing (Medium), [11-06-12](FEAT-11/Task-11-06-12.md) independent fixtures/provenance (Medium), [11-06-13](FEAT-11/Task-11-06-13.md) builder error coverage (Low batch). Execute in that order, then re-review 01. **Update 2026-11-12:** 10..13 implemented (`InvalidGeometry` gate, `NpcVisualCache`, independent expectations + explicit provenance, builder material/animation coverage + unique overlay dirs); 5/5 target tests, full `jx2-world`, `cargo test --workspace` all `ok`, `clippy -p jx2-world --all-targets -- -D warnings` and `cargo fmt -p jx2-world -- --check` green; 01 re-review pending before 02. FEAT-11 38/27/1/10; project 153/99/2/52. Earlier dated totals are historical.

> **6598c53 fix review (2026-11-12):** changes required; Task-11-06-10/13 accepted, 11/12 reopened. [Existing task log](FEAT-11/Task-11-06-01.md#62-fix-review---2026-11-12) contains triage and evidence. New Medium tasks: [11-06-14](FEAT-11/Task-11-06-14.md) invalid resource cache/retry, [11-06-15](FEAT-11/Task-11-06-15.md) runtime archive order. Execute 14 -> 15 -> re-review 01 before 02. Five target tests, full workspace, jx2-world clippy/fmt pass. Current FEAT-11 40/27/3/10; project 155/99/4/52. Prior dated totals are historical.

> **e6f1b80 residual fix review (2026-11-12):** archive order accepted (11-06-12/15 closed); cache recovery remains open (14 reopened, 11/01 still open). New Medium [Task-11-06-16](FEAT-11/Task-11-06-16.md): previously retained invalid resources survive fresh-only eviction and same-path repair. [Existing parent log](FEAT-11/Task-11-06-01.md#64-residual-fix-review---2026-11-12) contains reproduction/triage. Order: 16 -> re-review 14/11/01 before 02. Current FEAT-11 41/28/3/10; project 156/100/4/52. Prior dated totals are historical. Eight target tests, workspace, world/VFS clippy pass; world fmt passes, VFS fmt has baseline drift.

> **Task-11-06-02 implemented (2026-11-12):** player body selection from the verified `FUN_00495660` figure table (four template strings, out-of-range → figure 0) plus CPU paperdoll/mount composition (`player_visual.rs`, `PlayerMountComposition`, `PlayerEquipmentNote`). 5/5 target tests, `jx2-world` 87/87, workspace exit 0, clippy `-D warnings` and scoped fmt clean. Real mount meshes expose no `s_rider`/`Bone01`, so mounted characters anchor at the root transform; reported and owned by `TASK-11-06-08` (AC-7, `TODO(FEAT-11-06-08)`). FEAT-11 41/32/0/9; project 156/104/1/51. Earlier dated totals are historical.

> **23bcd1d final fix review (2026-11-12):** accepted CPU normal-NPC resource loading; Tasks 16/14/11 and parent 01 closed, no new findings/tasks. [Existing task log](FEAT-11/Task-11-06-01.md#66-final-fix-review---2026-11-12) records triage, eight passing integration tests, passing workspace/clippy, formatting boundary and independent prior-regression replay. Current FEAT-11 41/31/0/10; project 156/103/1/52. Production bridge/GPU wiring remains downstream. Earlier dated totals are historical.

> **Task-11-06-17/18 fixed (2026-11-12):** 17 rejects an incomplete required-part loadout (`PlayerVisualError::UnresolvedPart`, mount required only while mounted, weapon sides optional); 18 adds shared `visual_validation` (mesh/pose/socket/transform finite scans) used by the player builder and, with unchanged messages, by the normal-NPC boundary. Target 7/7, `jx2-world` 89/89, workspace exit 0, clippy `-D warnings` and scoped fmt clean. 02 awaits re-review. FEAT-11 43/33/1/9; project 158/105/2/51. Earlier dated totals are historical.

> **Task-11-06-02 implementation review (2026-11-12):** changes required;
> [review/triage](FEAT-11/REVIEW-Task-11-06-02.md). Two validated Medium findings
> open Task-11-06-17 (required parts) and 18 (finite geometry). 02 reopened;
> D1/D2 documentation/comments Fixed in-review. Order: 17 -> 18 -> re-review 02
> before 03. Current FEAT-11 **43/31/1/11**, project **158/103/2/53**.
> Earlier dated totals are historical; no fix behavior implemented.

> **Task-11-06-19 fixed (2026-11-12):** player body and mount clips with no frames or a non-positive/non-finite interval or duration are rejected with `PlayerVisualError::InvalidAnimationTiming`; static weapons stay legitimate and the normal-NPC boundary is untouched. Target 8/8, `jx2-world` 90/90, workspace exit 0, clippy `-D warnings` and scoped fmt clean. 02 awaits re-review. FEAT-11 44/34/1/9; project 159/106/2/51. Earlier dated totals are historical.

> **Task-11-06-17/18 fix review (2026-11-12):** accepted c744d43 for M1/M2.
> [Review/triage](FEAT-11/REVIEW-Task-11-06-02.md#fix-review---2026-11-12).
> One Medium residual: zero-interval player animation passes finite-pose admission;
> allocated Task-11-06-19. Parent 02 reopened; D3 status inconsistency Fixed
> in-review. Order: 19 -> re-review 02 -> 03. Current FEAT-11 **44/33/1/10**,
> project **159/105/2/52**. Earlier dated totals are historical.

> **Task-11-06-19 final fix review (2026-11-12):** b84aada accepted;
> 19 and parent 02 closed. [Evidence/triage](FEAT-11/Task-11-06-19.md#fix-review---2026-11-12).
> Original zero-duration reproduction now rejected; 8/8 player and 8/8 NPC resource
> tests, workspace, world clippy/fmt pass. No new behavior findings/tasks; D4 wording
> Fixed in-review. FEAT-11 **44/35/0/9**; project **159/107/1/51**. Earlier dated
> totals are historical. Existing downstream item/seat/wiring limitations retained.

> **Task-11-06-03 implemented (2026-11-12):** `visual_action` + `world_visual_animation_tests` 4/4; `jx2-world` 94/94, workspace ok, `clippy -p jx2-world --all-targets -- -D warnings` and scoped `fmt -p jx2-world -- --check` clean (jx2-render baseline fmt drift untouched). Awaiting review before 04. FEAT-11 **44/36/0/8**; project **159/108/1/50**. Earlier dated totals are historical.

> **Task-11-06-03 review (2026-11-12):** changes required; allocated
> [20](FEAT-11/Task-11-06-20.md) (Medium, independent metadata expectations) and
> [21](FEAT-11/Task-11-06-21.md) (Low batch, pose/mount assertion coverage).
> [Full triage](FEAT-11/Task-11-06-03.md#implementation-review---2026-11-12)
> stays in the existing task log. Evidence comments/API inventory Fixed in-review;
> no confirmed new runtime defect. Target 4/4 and world+render clippy pass;
> workspace text-render target exits 0xc0000409 after 9 passed (isolated rerun
> 9/9), renderer formatting retains baseline drift. Order: 20 -> 21 -> re-review
> 03 -> 04. FEAT-11 **46/36/0/10**; project **161/108/1/52**. Earlier dated totals
> are historical.

> **Task-11-06-20/21 fix review (2026-11-12):** 6616198 accepted for
> [20](FEAT-11/Task-11-06-20.md#fix-review---2026-11-12); [21 requires
> changes](FEAT-11/Task-11-06-21.md#fix-review---2026-11-12). One Low batch
> [22](FEAT-11/Task-11-06-22.md) tracks successful player/mount clip selection,
> actual mounted-source interchange and palette comparator length/NaN handling.
> Original metadata M1 closed; 21/03 acceptance pending 22 and re-review.
> Target 4/4, world 94/94, workspace exit 0, world clippy/fmt pass. No new
> review-result document. FEAT-11 **47/38/0/9**; project **162/110/1/51**.
> Earlier dated totals are historical.

> **Task-11-06-22 implemented (2026-11-12):** test-only R1-R3 fixes in
> `world_visual_animation_tests` (now 5/5) — merged Stand+Walk body/mount sets
> with resolved switches and restored same-mount no-op; overlay mount-interval
> (160->80ms) seam swap failure; hardened comparators + dedicated
> missing/non-finite negative-control test. No production files changed.
> Verification: target 5/5, world 95/95, world clippy/fmt clean; workspace hits
> the known tracked Task-20-01 `terrain_tests` 0xc0000409 teardown crash (no
> jx2-render sources touched). Re-review of 21/03 pending before 04.
> FEAT-11 **47/39/0/8**; project **162/111/1/50**. Earlier dated totals are
> historical.

> **Task-11-06-23 implemented (2026-11-12):** same-mount no-restart observed at
> 200ms with bit-for-bit pose hold and 300ms continuation (test-only, no
> production files changed). Throwaway restart-on-false simulation fails at
> the 200ms assertion and was removed. Target 5/5, world 95/95, world
> clippy/fmt clean; workspace green on a clean run with the intermittent
> tracked Task-20-01 teardown crash on other runs. Re-review of 22/21/03
> pending before 04. FEAT-11 **48/40/0/8**; project **163/112/1/50**. Earlier
> dated totals are historical.

> **Task-11-06-22 fix review (2026-11-12):** 1151399 fixes accepted for
> resolved selection, body/mount metadata isolation and palette comparators.
> One Low residual [23](FEAT-11/Task-11-06-23.md): same-mount no-restart is
> asserted at elapsed zero; a restart-on-false mutation still passes all five
> tests. [Triage](FEAT-11/Task-11-06-22.md#fix-review---2026-11-12).
> Order: 23 -> re-review 22/21/03 -> 04. Target 5/5, world 95/95, workspace
> exit 0, world clippy/fmt pass. No new review-result document.
> FEAT-11 **48/39/0/9**; project **163/111/1/51**.

> **Task-11-06-23 final fix review (2026-11-12):** 47d48dc accepted;
> [independent regression replay and triage](FEAT-11/Task-11-06-23.md#fix-review---2026-11-12)
> prove same-mount hold at 200ms and continuation to 300ms, with hidden reset now
> failing the integration assertion. 23/22/21 and parent 03 closed; no new
> findings/tasks or review-result document. Target 5/5, world 95/95, workspace
> exit 0, world clippy/fmt pass. FEAT-11 **48/40/0/8**; project **163/112/1/50**.
> Existing 04/08 production consumer scopes remain planned; 04 is next.

> **Task-11-06-04 implemented (2026-11-12, `[x]` awaiting review):** deterministic FSM
> durations in `crates/jx2-world/src/action_duration.rs` — one clip-duration→18-TPS-tick
> conversion (`ceil`, floor 1, `u16` saturation, `f64` arithmetic), a 29-state immutable
> `ActionDurationTable` keyed through `NpcDoing::to_logical_action`, the verified precedence
> (explicit wire → prepared metadata → counted 18-tick fallback), `WorldEntity` table +
> `duration_fallbacks`, `prepare_action_durations`, `WorldState` hooks, the `0x24` initial-spawn
> command resolving its budget through the same precedence (was a `0` placeholder), and `sync.rs`
> command ids 5/6/7/9/14 + fallback placeholders changed to `frames: None`.
> `+0x38f4`/`+0x391c..+0x391e` re-derived from the canonical binary; frame→tick parity is an
> explicit tracked deviation (`TODO(FEAT-11-06-04)`). Verification: target 3/3, `jx2-world`
> 103/103, `cargo test --workspace` exit 0, `clippy -p jx2-world --all-targets -- -D warnings`
> and `cargo fmt -p jx2-world -- --check` clean. FEAT-11 **48/41/0/7**;
> project **163/113/1/49**. Earlier dated totals are historical; no review verdict yet.

> **Task-11-06-04 implementation review (2026-11-12):** changes required for
> `8e7d1ec`; [existing log/triage](FEAT-11/Task-11-06-04.md#implementation-review---2026-11-12).
> One Medium M1 opens [Task-11-06-24](FEAT-11/Task-11-06-24.md): initial `0x24`
> commands lose explicit 54/full-width Hurt/54 budgets to metadata/fallback.
> Six packet-seam probes fail; removed after review. Target 3/3, network 39/39,
> workspace exit 0, world clippy/fmt pass. Comments/acceptance evidence and
> preceding implementation-note totals corrected in-review; no new review
> document. Order 24 -> re-review 04 -> 05. FEAT-11 **49/40/1/8**; project
> **164/112/2/50** (totals at review time). Composition and legacy-parity ownership unchanged.

> **Task-11-06-24 implemented (2026-11-12, `[x]` awaiting review):** the `0x24` initial
> command keeps command-specific budgets — 8/11 literal `0x36` (54 ticks), 10 the full-width
> `param_y` dword floored at one tick — and only non-explicit commands use prepared metadata
> then the counted 18-tick fallback; explicit paths never increment `duration_fallbacks`.
> `network_sync_tests::npc_normal_initial_command_keeps_explicit_durations` covers fresh and
> duplicate spawns, absent/conflicting metadata, a 30-tick step of the 65536-tick stagger and
> the zero floor. Verification: duration 3/3, network 40/40, `jx2-world` 104/104, workspace
> exit 0, world clippy/fmt clean. Full initial-command side effects and legacy parity stay
> open. FEAT-11 **49/41/1/7**; project **164/113/2/49**.

> **Task-11-06-24 fix review (2026-11-12):** `c318c3d` fixes original M1;
> six healthy fresh/prepared cases pass. One Low residual test gap opens
> [Task-11-06-25](FEAT-11/Task-11-06-25.md): conflicting metadata coverage for
> initial Hurt/Death. Test-local regression simulation leaves the committed
> test green; independent prepared probes fail. Full triage in the
> [existing 24 log](FEAT-11/Task-11-06-24.md#fix-review---2026-11-12).
> Network 40/40, duration 3/3, workspace exit 0, world clippy/fmt clean.
> Probes removed; no new runtime defect or review document. Order 25 -> final
> 24/04 review -> 05. FEAT-11 **50/41/1/8**; project **165/113/2/50**.

> **Task-11-06-25 implemented test-only (2026-11-12):** conflicting 1400ms
> `Death`/`Hurt` metadata coverage added to
> `npc_normal_initial_command_keeps_explicit_durations`; no production change.
> Verification blocked by Windows PTY capture unavailability; AC-4 and final
> 24/04 re-review remain open.

> **Task-11-06-25 final fix review (2026-11-12):** accepted the working-tree
> test extension; [independent regression checks and triage](FEAT-11/Task-11-06-25.md#fix-review---2026-11-12)
> close L1. Hurt-only and Death-only regression simulations each fail the
> intended new assertion; healthy network 40/40, duration 3/3, workspace exit 0,
> world clippy/fmt pass on Windows. Earlier PTY limitation superseded.
> 25/24 and parent 04 closed; legacy slot-parity probe explicitly transfers
> to existing open 09 AC-7 with code TODOs; composition remains 08/11-07.
> No new task or review document. FEAT-11 **50/43/0/7**; project **165/115/1/49**.

> **Task-11-06-05 implemented (2026-11-13):** verified relation prefix
> (`relation.rs` + `world_relation_tests` 3/3) on base `f620714`; U-9/mode and
> camp/master/peace stay `ConservativeUnknown` with `TODO(FEAT-11-06-05)`.
> Target 3/3, `jx2-world` 110/110, workspace exit 0, world clippy/fmt clean.
> No new tasks. FEAT-11 **50/44/0/6**; project **165/116/1/48**. Awaiting
> review before 06.

> **Task-11-06-05 implementation review (2026-11-13):** changes required.
> [REVIEW-Task-11-06-05.md](FEAT-11/REVIEW-Task-11-06-05.md) accepts the 256-entry
> base table/orientation/invalid-kind behavior and the self/kind-6 returns, but
> validates two Medium gaps in the claimed verified prefix: missing viewer
> `IsDoing(5/6)` early `0x1` return, and the peace byte applied before the kind
> gate / on pairs that bypass `0x00493edd`. One Low batch covers raw-`8`
> provenance, over-specific names, a constant-false guard and dead test code.
> New tasks [26](FEAT-11/Task-11-06-26.md) (M1), [27](FEAT-11/Task-11-06-27.md)
> (M2), [28](FEAT-11/Task-11-06-28.md) (Low); L1e and documentation fixed
> in-review. Order 26 -> 27 -> 28 -> re-review 05 -> 06. AC-2/4/5 of 05 reopened;
> 05 is in progress, not completed. Independent probes reproduced three
> divergences and were removed; target 3/3, `jx2-world` 110/110, workspace exit
> 0, world clippy/fmt clean. FEAT-11 **53/43/1/9**; project **168/115/2/51**.

> **Task-11-06-26 implemented (2026-11-13):** viewer raw `m_Doing` `5`/`6`
> early `0x1` return added in `relation.rs` (`RAW_DOING_5`/`RAW_DOING_6`),
> `TODO(FEAT-11-06-28)` anchors added, and
> `viewer_doing_raw_5_or_6_returns_raw_1_before_kind6_gate` added (fails at
> `0x40` vs `0x1` without the gate). Target 4/4, `jx2-world` 111/111, workspace
> exit 0, world clippy/fmt clean. FEAT-11 **53/44/1/8**; project **168/116/2/50**.
> Awaiting approval before `TASK-11-06-27`.

> **Task-11-06-26 fix review (2026-11-13):** accepted `786b1fa` for M1.
> [Existing task log and triage](FEAT-11/Task-11-06-26.md#fix-review--2026-11-13)
> record canonical binary verification, three independently failing regression
> mutations, relation 4/4, world 111/111, workspace exit 0 (107 successful
> result groups), and world clippy/fmt clean. D1 wording Fixed in-review;
> no new findings/tasks or count change. Existing M2/L1 remain in 27/28 and
> parent 05 stays in progress. Order: 27 -> 28 -> re-review 05 -> 06.
> FEAT-11 **53/44/1/8**; project **168/116/2/50**.

> **Task-11-06-27 implemented (2026-11-13):** removed peace consumption from
> `evaluate_verified_prefix` (`ctx` -> `_ctx`) in `relation.rs`, updated the four
> doc blocks for `0x00493edd`, fixed the bug-locking peace assertion in
> `relation_branches_preserve_verified_values`, and added
> `peace_bytes_do_not_override_kind6_gate_or_fabricate_neutral` (negative
> self-check fails at `Raw(1)` vs `Raw(64)` / `ConservativeUnknown` if the
> peace block is re-inserted). Target 5/5, `jx2-world` 112/112, workspace exit 0
> (107 test result groups), world clippy/fmt clean. FEAT-11 **53/45/1/7**;
> project **168/117/2/49**. Awaiting approval before `TASK-11-06-28`.

> **Task-11-06-27 fix review (2026-11-13):** accepted `a707b71` for M2.
> [Existing task log and triage](FEAT-11/Task-11-06-27.md#fix-review--2026-11-13)
> record canonical binary verification and three independently failing peace
> regression mutations. Relation 5/5, world 112/112, world clippy/fmt clean.
> Workspace hit the existing Task-20-01 `terrain_tests` teardown crash
> (`0xC0000409` after its passing result); workspace is not green.
> No new findings/tasks or count change. Existing Low issues remain in 28;
> parent 05 remains open. Order: 28 -> re-review 05 -> 06, after user approval.
> FEAT-11 **53/45/1/7**; project **168/117/2/49**.

> **Task-11-06-28 implemented (2026-11-13):** completed Low batch (Steps A–G) across
> `relation.rs`, `lib.rs`, `world_relation_tests.rs`, and `RE-FINDINGS.md` §9.3:
> renamed constants/variants, removed `RELATION_RAW_OTHER_4`/`8`,
> `RelationDisplay::HostileBase` (raw `0x8` -> `ConservativeUnknown`),
> `mode_val_has_no_relation_consumer` (and `mode_guard_is_explicit`), and
> `dialoger_target` / `let _ = (...)`. Confirmed raw `m_Doing` `5`/`6` = Death /
> post-death corpse-revive (`0xa` = `死亡`); replaced `TODO(FEAT-11-06-28)` anchors,
> kept `fsm.rs` untouched, and reported new `HIGH` `fsm.rs` `NpcDoing`/`NpcCommand`
> finding for `TASK-11-06-05` re-review. Relation 5/5, `jx2-world` 111/111,
> workspace exit 0 (107 test result groups), world clippy/fmt clean. FEAT-11
> **53/46/1/6**; project **168/118/2/48**. Awaiting approval before
> `TASK-11-06-05` re-review.

> **Task-11-06-29 implemented (2026-11-13):** remediated the `HIGH` `fsm.rs`
> `NpcDoing`/`NpcCommand` audit finding reported in `11-06-28` Step G (under
> `TASK-11-06-05` parent triage). Realigned `NpcDoing 5..=12` (`Death`,
> `Corpse`, `Attack`, `Cast`, `Hurt`, `Knockdown`, `GetUp`, `Hurt2`),
> `NpcCommand`, `jx2_protocol::NpcCommandKind` (`Death=8`, `Corpse=9`,
> `Hurt=10`, `Knockdown=11`), `can_change_doing` (`0x0049ee3f..0x0049ee75`),
> `step_entity_fsm` (`Death`/`Corpse` terminal; `Knockdown -> GetUp (27) -> Stand`),
> `sync.rs` alive/cmd handling, `visual_action.rs` (`5..=12` `Verified`),
> `action_duration.rs`, `RE-FINDINGS.md` §7.1.1/§9.3, and tests across
> `jx2-protocol` + `jx2-world`. `jx2-world` `111/111`, `cargo test --workspace`
> exit 0 (`107` groups / `995` passed / `0` failed), scoped fmt & clippy
> `-D warnings` clean on `jx2-protocol` + `jx2-world`. FEAT-11 **54/47/1/6**;
> project **169/119/2/48**. Awaiting approval before `TASK-11-06-05` re-review.

> **Task-11-06-28 fix review (2026-11-13):** [Dated verdict](FEAT-11/Task-11-06-28.md#fix-review--2026-11-13) and [triage](FEAT-11/REVIEW-Task-11-06-28.md#mandatory-triage). Medium [Task 30](FEAT-11/Task-11-06-30.md) repairs the Task 29 duration-unit-test build regression; Low batch [Task 31](FEAT-11/Task-11-06-31.md) finishes the omitted display category rename. Tasks 28/29 reopened. Documentation/comment errors fixed in-review. Relation 5/5 and scoped fmt pass; world/workspace tests and all-target clippy fail E0599 x3. Order: 30 -> 31 -> re-review 28/05. FEAT-11 **56/45/3/8**; project **171/117/4/50**. Earlier dated totals are historical. No implementation fix or merge performed.

> **Task-11-06-30 implemented (2026-11-13):** test-only repair of `table_shares_one_budget_per_logical_action` (five current Attack1 states `Attack/Cast/SpecialSkill/RunAttack/RunAttackMagic`, `prepared_states() == 5`, `Hurt`/`Hurt2`/`Death`/`Corpse` negative asserts; no production change). Target 1/1, `jx2-world` 111/111, `cargo test --workspace` exit 0, world clippy `-D warnings` and scoped fmt clean; stale-variant search 0 matches. Next: 31 -> re-review 28/05 after user approval. FEAT-11 **56/46/3/7**; project **171/118/4/49**. Earlier dated totals are historical.

> **Task-11-06-30 fix review (2026-11-13):** accepted test-only fix `da3192b`; [evidence and triage](FEAT-11/Task-11-06-30.md#fix-review---2026-11-13). Target 1/1, world 111/111, world clippy/fmt and stale-variant scan pass. First workspace run exits `0xc0000409` after graphics assertion success; isolated map target and full rerun pass. Existing Task-20-01 retains infrastructure ownership without a new root-cause claim. Documentation/DoD wording fixed in-review; no new tasks. Task 31 remains next, then re-review 28/05; Task 29 build repair accepted, broader re-review pending. FEAT-11 **56/46/3/7**, project **171/118/4/49**, unchanged.

> **Task-11-06-31 implemented (2026-11-13):** renamed the remaining three code occurrences of `Doing5Or6Neutralized` -> `Kind6TargetDoing5Or6` in `relation.rs` (variant + `display_category_for_raw` arm, removing `TODO(FEAT-11-06-31)`) and `world_relation_tests.rs` (`relation_branches_preserve_verified_values`); no raw behavior or `fsm.rs` changed. `git grep` 0 matches; `world_relation_tests` 5/5; `jx2-world` 111/111; world clippy/fmt clean; `cargo test --workspace` exit 0 (`107` groups / `995 passed` / `0 failed`). Next: re-review 28/05 (and broader 29 review) after user approval. FEAT-11 **56/47/3/6**, project **171/119/4/48**.

> **Task-11-06-31 fix review (2026-11-13):** accepted `e7fef53` for the rename-only scope; [evidence and triage](FEAT-11/Task-11-06-31.md#fix-review---2026-11-13). Three-occurrence rename complete; no obsolete code name/Task 31 TODO; canonical binary evidence rechecked. World 111/111, workspace 995/995 (107 groups), world clippy/fmt pass. Documentation/comment-only corrections made immediately; no new tasks. Original L1 closed; parent 28/05 and broader 29 reviews remain pending. Counts unchanged: FEAT-11 **56/47/3/6**, project **171/119/4/48**.
