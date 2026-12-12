# TASK-22-73A: Systemic Item Catalog, Attribute Resolution, and Per-Book Max Level Parity

- **Status:** [ ] Planned
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** [TASK-22-25-02](Task-22-25-02.md) (Completed), [TASK-22-59A](Task-22-59A.md) (Completed)
- **Evidence:**
  - [docs/evidence/item-tooltip-formatting.md](../../evidence/item-tooltip-formatting.md) — Addendum (2026-12-11) §1 (`0x004c714c..0x004c762f`, `0x004b4f42..0x004b5076`, `0x004b78ec..0x004b790c`) & §2 (Defects 1–2)
  - [docs/evidence/book-skill-activation-and-max-level.md](../../evidence/book-skill-activation-and-max-level.md) — §2 (`book_level_up.txt` `0x00572150` per-book max level)

## Goal
Fix systemic item metadata and attribute-resolution defects in `jx2-item` across all 29 item tables: parse `col[20]` flavor description unconditionally, parse trade/drop/sell/split permission flags (`col[25]`/`col[26]`) and consumable duration (`col[15]`), stop mis-decoding durability and magic affixes on books (`detail == 0x6b || detail == 0x70`) and non-durability equipment, add `jue_name` to `ResolvedBookAppendix`, and expose `BookAppendixCatalog::max_book_level(particular)`.

## STOP — report back, do not improvise, if:
- Any of the 29 item tables uses `col[20]` for non-description data in the live client `.pak` files (verify against `D:\Games\Volam\Client-2021-Offline` ignored test before finalizing).
- `col[25]`/`col[26]` polarity (0 = allowed vs 1 = disallowed) differs across equipment vs consumable/quest tables — verify via `0x004c7591..0x004c762f` and real TSV rows.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Read `crates/jx2-item/src/catalog.rs:320-440`, `crates/jx2-item/src/attributes.rs:550-650`, and `crates/jx2-item/src/book.rs:60-220`.

## Steps
### Step 1 — `crates/jx2-item/src/catalog.rs`, `ItemTemplate` & `parse_table_into`
1. Remove the `genre == 0 && (detail < 15 || matches!(detail, 100 | 101 | 103))` guard on `col[20]` (`description`) at `catalog.rs:357` so `Thuyết minh` is parsed across all 29 item tables (matching `0x004c7304..0x004c7330`).
2. Parse and expose on `ItemTemplate`:
   - `can_sell: bool`, `can_trade: bool`, `can_drop: bool`, `can_split: bool` (from `col[25]`/`col[26]` and stackability, matching `0x004c7591..0x004c762f` and `0x004b88d0`).
   - `duration_secs: Option<u32>` for `genre == 1` consumables from `col[15]` (`0x004c714c..0x004c7160`).
   - Keep `armor_defense` guarded to `genre == 0 && matches!(detail, 100 | 101 | 103)` so `left_pearl.txt` (`col[8]` = `pearl_group_5c`) is unaffected.

### Step 2 — `crates/jx2-item/src/attributes.rs`, `resolve_item_attributes`
1. Introduce helper `equipment_has_durability(detail: u16, flags: u32) -> bool` returning `false` for horses (`0x69`), main books (`0x6b`), sub-books (`0x70`), coats/ornaments (`0x6c..=0x6e`, `0x77..=0x79`), left pearls (`0x7a`), and `flags & 0x10000 != 0` (`0x004b4f42..0x004b5076`).
2. In `resolve_item_attributes` (`attributes.rs:576`), skip decoding `durability` whenever `!equipment_has_durability(detail, flags)` and skip decoding equipment magic affixes (`fields[0x09..0x15]`) whenever `detail == 0x6b || detail == 0x70` (`0x004b78ec..0x004b790c`) so book socketed `yếu quyết` IDs and affinities are never misread as durability/affixes.

### Step 3 — `crates/jx2-item/src/book.rs`, `ResolvedBookAppendix` & `max_book_level`
1. Add `pub jue_name: Option<String>` to `ResolvedBookAppendix` (`book.rs:84`) and populate it from `ItemCatalog` (`(2, 6, jue_particular)`) or `jue.txt` `col[0]` when resolving socketed `yếu quyết`.
2. Add `pub fn max_book_level(&self, particular: u16) -> u8` on `BookAppendixCatalog` returning the highest level (`2..=99`) where `book_level_up.txt` has a non-zero practice requirement (`0x00572150`), falling back to `99` only if no curve exists for that particular.

### Step 4 — Tests (`crates/jx2-item/tests/`)
1. Add unit tests verifying:
   - `col[20]` `description` loads for books (`0, 0x6b, *`), rings/amulets, horses (`0, 0x69, *`), consumables (`genre == 1`), and `genre == 2` items (including `jue.txt`).
   - Permission flags (`can_trade`, `can_drop`, `can_sell`, `can_split`) and consumable `duration_secs` parse cleanly.
   - `resolve_item_attributes` emits `durability == None` and `affixes.is_empty()` for books (`0x6b`/`0x70`), and `durability == None` for horses (`0x69`), coats/ornaments, left pearls (`0x7a`), and `flags & 0x10000`.
   - `BookAppendixCatalog::max_book_level` returns the exact per-book cap (e.g., 70 vs 99) and `next_level_practice(particular, max + 1) == 0`.
   - `ResolvedBookAppendix::jue_name` resolves for socketed `yếu quyết`.
2. Run real-client verification:
   - `cargo test -p jx2-item`
   - `$env:JX2_ITEM_TEST_CLIENT_ROOT="D:\Games\Volam\Client-2021-Offline"; cargo test -p jx2-item --test item_attribute_tests --test book_appendix_tests -- --ignored`

## Do NOT touch
- `crates/jx2-ui/src/item_screen.rs` (`TASK-22-73B`).
- `crates/jx2-app/src/game_session.rs` (`TASK-22-73B` / `TASK-22-73C`).
- `item_attribute.txt` header-based `Miêu tả` column detection (`TASK-22-25-01`).

## Done when
- [ ] `ItemTemplate::description` loads across all 29 item tables, and permission flags + consumable duration are exposed (`catalog.rs`).
- [ ] `resolve_item_attributes` skips durability/affixes on books (`0x6b`/`0x70`) and skips durability on horses/coats/ornaments/pearls/`flags & 0x10000` (`attributes.rs`).
- [ ] `ResolvedBookAppendix::jue_name` and `BookAppendixCatalog::max_book_level` are implemented and tested (`book.rs`).
- [ ] Scoped tests pass: `cargo test -p jx2-item` + ignored real-client `item_attribute_tests` and `book_appendix_tests`.
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-item --all-targets -- -D warnings` and `cargo fmt -p jx2-item -- --check`.
- [ ] No field/state is written but never read (every new field consumed by `TASK-22-73B` / `TASK-22-73C` or tested directly).

## Log (one line per work session, maximum 5)
