# TASK-22-49B: Sanitize F3 Tabs 2..4 (`Thú nuôi`, `Sư đồ`, `Kết hôn`) and upgrade `f3_secondary_tabs_tests`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Issue #7: F3 Tabs 2..4 broken/dummy placeholders/glitchy animation)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** TASK-22-49A (must be Completed)
- **Evidence:** [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — Addendum 4 (2026-12-09) §3..6 (`U-F3T-2`, `U-F3T-3`, `U-F3T-4`)

## Goal
Eliminate Tab 2's stray template artifacts and glitchy 6-element slideshow animation, sanitize Tabs 3–4 dummy INI strings / stacked buttons / corrupted `BtnHelp` script / `388px` backdrop overflow, and upgrade `f3_secondary_tabs_tests.rs` with real `PakSpriteSource` + synced player data assertions.

## STOP — report back, do not improvise, if:
- Any `PakSpriteSource` fixture in `f3_secondary_tabs_tests.rs` fails because `D:\Games\Volam\Client-2021-Offline-Original` is absent on CI (follow the existing `if !Path::new(REAL_CLIENT_DIR).exists()` pattern if other tests use it, or use real PAK when present just like `f3_secondary_tabs_tests.rs` already does).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `TASK-22-49A` is Completed and `f3_secondary_tabs_tests.rs` is ~400–550 lines.

## Steps
### Step 1 — `crates/jx2-ui/src/item_screen.rs`, symbols `bind_legacy_f3_widgets`, `draw_f3_overlay`
1. **Tab 2 (`Thú nuôi`, `0x8c1b9a5e`):**
   - Hide raw template/artifact sections: `TabPage_2_PetViewBg` (prevents `moving_image_spec` 6-element cycling slideshow), `TabPage_2_ImgPetLocks`, `TabPage_2_imgSkillBacks`, `TabPage_2_btnButtons`, `TabPage_2_AttrTxts`, `TabPage_2_AttrTxtValues`, `TabPage_2_txtPetTitle`.
   - In `draw_f3_overlay` when `active_f3_tab == 2`: render the clean expanded Tab 2 layout from INI template keys (`_Text00.._Text09` stat labels, formatted `txtPetTitle` header, and `"Chưa có bạn đồng hành"` / 7 disabled action button labels pending `U-F3T-2`).
2. **Tab 3 (`Sư đồ`, `0xe88e6ea9`):**
   - Replace dummy INI strings (`"Thời tiết hôm nay khá tốt!"`, `"%d giờ %d phút %dgiây"`, `"1000"`, `"10000"`) with clean empty/unsynced defaults (`"Chưa thông báo Nhiệm vụ Sư đồ"`, `"0"`, `""`), hide overlapping mutually-exclusive buttons (`TabPage_3_BtnCreateTask`, `TabPage_3_BtnConfirmChangeWords`), and strip/disable corrupted `TabPage_3_BtnHelp` script (`Ope?`).
3. **Tab 4 (`Kết hôn`, `0x7da8d02b`):**
   - Replace dummy INI strings (`"Tên nam"`, `"Tên nữ"`, `"năm %d tháng %d ngày %d"`, `"99999"`) with clean empty defaults (`""`, `"0"`), and clamp `TabPage_4` backdrop width to `MainHead` width (`380px`) so `j结婚_底图.spr` (`388px`) never overflows.

### Step 2 — `crates/jx2-screens/tests/f3_secondary_tabs_tests.rs` (401 lines)
Upgrade `f3_secondary_tabs_tests.rs`:
- Pass `Some(pak_source)` to `attach_world_items` and call `set_sprite_dimensions` on the shell so real SPR dimensions and `MovingImage` specs execute!
- Feed `S2cPlayerNormalSync` + `S2cNpcTagValueSync` for a test character (`cbtest`, `level=96`, `route=11`, `tong`, `pk_value`, `reputation`).
- Assert Tab 1 renders live character name, `"0 chuyển 96 cấp"`, `"Cái Bang"`, `"Bang phái:"` / `"Trị PK:"` / `"Danh vọng:"` `$PrefixText` labels, and non-zero text count.
- Assert Tabs 1..4 emit zero raw `"%d"` format strings and zero dummy INI strings (`"Thời tiết hôm nay"`, `"Tên nam"`, `"99999"`), and Tab 2 emits zero multi-frame cycling quads on `TabPage_2_PetViewBg`.

Run: `cargo test -p jx2-screens --test f3_secondary_tabs_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- Live Pet / Master-Prentice / Marriage S2C/C2S protocol implementation (tracked as `U-F3T-2`, `U-F3T-3`, `U-F3T-4`).

## Done when
- [x] Tab 2 renders clean expanded template labels without cycling `PetViewBg` artifacts.
- [x] Tabs 3 & 4 show zero dummy INI strings (`%d`, `Thời tiết hôm nay`, `Tên nam`, `99999`), zero stacked duplicate buttons, and zero `388px` overflow.
- [x] `f3_secondary_tabs_tests.rs` verifies real-PAK rendering + live player data across Tabs 0..4.
- [x] Scoped tests pass: `cargo test -p jx2-ui --lib` and `cargo test -p jx2-screens --lib --test f3_secondary_tabs_tests --test f3_character_sheet_tests --test f3_paperdoll_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-ui -p jx2-screens --lib --test f3_secondary_tabs_tests -- -D warnings` and `cargo fmt -p jx2-ui -p jx2-screens -- --check`.

## Log
- 2026-12-10: Completed via auto-task-runner (`exec-10` `gemini-4-hydrogen-medium`, escalated `fix-10-1` `gemini-4-hydrogen-high`, `review-10-2` `gemini-4-neon-high` APPROVED).
