# TASK-22-73B: Unified Item & Book Tooltip Rendering Parity Across All UI Surfaces

- **Status:** [ ] Planned
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** [TASK-22-73A](Task-22-73A.md)
- **Evidence:**
  - [docs/evidence/item-tooltip-formatting.md](../../evidence/item-tooltip-formatting.md) — Addendum (2026-12-11) §1 (`0x0041a92e..0x0041a9d2`, `0x004b4230`, `0x004b6f60`, `0x004b7890`, `0x00571890`) & §2 (Defects 3–4)
  - [docs/evidence/f5-book-appendices-and-subbook.md](../../evidence/f5-book-appendices-and-subbook.md) — `AddendaAttribute.txt` & `0x0060fef0` formatter

## Goal
Bring item and book (`mật tịch` / `phó mật tịch`) tooltips to legacy 3-stage parity (`0x004b6f60` + `0x004b4230` + `0x004b7890` / `KBookManager::GetBookDesc`) in a single shared formatter, remove the all-or-nothing `resolved.is_some()` gate so template details always render, display full book headers, skill mastery, 4 affinity bonuses (with equipped bonus `%`), and socketed `yếu quyết` names/effects, and wire the unified tooltip across F3, F4, Storage, Shop, Trade, Stall, QuickBar, and chat `<item=g,d,p>` links.

## STOP — report back, do not improvise, if:
- `jx2-ui` cannot depend on `jx2-combat` (`SkillTable`) due to a circular crate dependency — pass a lightweight trait or pre-resolved `BookTooltipContext` struct from `jx2-screens`/`jx2-app` instead of adding a crate cycle.
- Player bonus `0x18a` (`state_add_book_attribute_value`) is not yet tracked in `GameSession` — surface `0` (omitting `+0%`) and record a tracked `// TODO(FEAT-22-73B-ATTR18A)` rather than guessing a stat offset.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Read `crates/jx2-ui/src/item_screen.rs:3025-3210`, `crates/jx2-app/src/game_session.rs:880-950`, and `crates/jx2-screens/src/host.rs:2940-3000`.

## Steps
### Step 1 — `crates/jx2-ui/src/item_screen.rs`, `ItemTooltipContext` & `build_item_tooltip_lines`
1. Introduce `ItemTooltipContext` carrying optional references to `ItemCatalog`, `BookAppendixCatalog`, player level/reborn/sex/route (for red vs white requirement coloring), equipped book attribute bonus (`0x18a`), and a skill-name lookup callback (or pre-resolved book tooltip snapshot).
2. Remove the `if let Some(resolved) = resolved` wrapper around template-only fields in `build_item_tooltip_lines` (`item_screen.rs:3031`) so every item renders its full template metadata even when `ItemAttributeTables` has no runtime affixes for that item:
   - **Title:** item name + `[+%d]` enhance level (legacy quality / unidentified color).
   - **Book Header (`detail == 0x6b || detail == 0x70`):**
     - `Cấp: {level}` (or `{level}/{max_level}` when helpful; match legacy `Cấp: {level}` right-aligned / spaced)
     - `Luyện: {practice}/{next_level_practice}` (renders `0/0` when maxed per `GetNextLevelPractice`)
     - `Bảng phụ lục: {used}/{total}` (when `page_count > 0`)
   - **Common Metadata:**
     - `Nặng: {weight}` (when `weight > 0`, `0x004b4ef9`)
     - `Độ bền: {cur}/{max}` (only when `resolved.durability.is_some()`)
     - `Cần: {reborn} chuyển {level} cấp` (`req / 100`, `req % 100`, red when unmet, `0x004b5120`), plus sex and route requirements.
     - Permissions line: `Bán tiệm, Giao dịch, Vứt bỏ, Tách` with disallowed entries wrapped in `<color=gray>...</color>` (`0x004b54fe`, `0x004b88d0`).
     - Consumable duration (`genre == 1`, `duration_secs > 0`, `0x004b6fd5`).
     - Flavor description (`template.description`, `col[20]`, `0x004b6f60`).
   - **Book Bottom Section (`KBookManager::GetBookDesc`, `0x00571890`) when `detail == 0x6b || detail == 0x70`:**
     - If `miji_skill_id > 0 && book_skill_level > 0`: `Tâm pháp võ công <color=Gold>{skill_name}<color> lĩnh hội được <color=HBlue>{book_skill_level}<color> thành.`
     - If `page_count > 0`: emit the 4 affinity lines (`Công kích ngoại công chủ động tăng {val}%[+{bonus}%]`, `Công kích nội công chủ động tăng {val}%[+{bonus}%]`, `Hỗ trợ tấn công tăng {val}%[+{bonus}%]`, `Hỗ trợ phòng ngự tăng {val}%[+{bonus}%]`).
     - Immediately below each affinity `t = 1..=4`, list each socketed `yếu quyết` whose `addenda_type == t` in Gold (`jue_name` from `ResolvedBookAppendix`, plus its formatted `AddendaAttribute` bonus line when available).
   - **Standalone `yếu quyết` (`(2, 6, p)`):** render its formatted `AddendaAttribute` description (`0x005721d0` / `0x0060fef0`).
   - **Equipment Affixes & Price:** keep existing `formatted_affixes` and Vietnamese `Giá: X vàng Y bạc Z đồng` formatting.

### Step 2 — Unify Chat `<item=g,d,p>` & All Hover Surfaces (`jx2-app`, `jx2-screens`)
1. Replace the legacy English `format_item_template_tooltip` in `crates/jx2-app/src/game_session.rs:922` with the unified Vietnamese formatter (reusing the same rules for `Nặng:`, `Cần: X chuyển Y cấp`, permissions, flavor description, and `Giá:`).
2. Wire `ItemTooltipContext` into `ScreenHost` (`crates/jx2-screens/src/host.rs`) so F3, F4, Storage (`KUiStoreBox`), Shop (`KUiShop`/`KUiEquipShop`), Trade (`KUiTrade`), Stall (`KUiStall`/`KUiStallManage`), and QuickBar (`entry_type == 5` item slots) all render the same unified item hover tooltip.

### Step 3 — Tests (`crates/jx2-ui/tests/` & `crates/jx2-screens/tests/`)
1. Add unit tests for `build_item_tooltip_lines`:
   - Maxed-out `mật tịch` (`Cấp: 99`, `Luyện: 0/0`, `Bảng phụ lục: 4/4`, `Nặng: 1`, `Cần: 0 chuyển 90 cấp`, permissions, flavor desc, `Tâm pháp võ công [Bí Điển] ... lĩnh hội được 10 thành.`, 4 affinity lines, and socketed `yếu quyết` grouped under matching affinity types).
   - Non-equipment item (`genre == 1` consumable & `genre == 2` `yếu quyết`) with `resolved == None` still rendering `Nặng:`, permissions, duration/addenda, flavor description, and price.
   - Disallowed permission grayed out and unmet level requirement colored red.
2. Add a `ScreenHost` hover test verifying item tooltips populate on F4 and at least one secondary panel (e.g., Storage or QuickBar item slot).

Run: `cargo test -p jx2-ui --lib --test item_screen_tests` and `cargo test -p jx2-screens --lib`
Expect: all pass, 0 failed.

## Do NOT touch
- `crates/jx2-item/src/{catalog,attributes,book}.rs` (`TASK-22-73A`).
- `GameSession` book skill registration and cast gates (`TASK-22-73C`).

## Done when
- [ ] `build_item_tooltip_lines` renders full template + runtime + book/yếu quyết details matching `item-tooltip-formatting.md` Addendum (2026-12-11) §1 without gating template fields on `resolved.is_some()`.
- [ ] Chat `<item=g,d,p>` preview uses the unified Vietnamese formatter (no duplicate English `Required Level:`/`Price:` formatter remaining).
- [ ] F3, F4, Storage, Shop, Trade, Stall, and QuickBar item slots share the unified tooltip pipeline in `ScreenHost`.
- [ ] Scoped tests pass: `cargo test -p jx2-ui`, `cargo test -p jx2-app --lib`, and affected `jx2-screens` tooltip tests.
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-ui -p jx2-app -p jx2-screens --lib -- -D warnings` and `cargo fmt -p jx2-ui -p jx2-app -p jx2-screens -- --check`.

## Log (one line per work session, maximum 5)
