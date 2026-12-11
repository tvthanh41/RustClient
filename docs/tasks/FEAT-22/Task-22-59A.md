# TASK-22-59A: Parse AddendaAttribute.txt, book_level_up.txt, jue.txt AddendaId, and book.txt article; expose equipped book appendix view in jx2-item & jx2-app

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, F5 `Mật tịch` socketed `yếu quyết` data & formatting)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-22-48B (must be Completed)
- **Evidence:** [docs/evidence/f5-book-appendices-and-subbook.md](../../evidence/f5-book-appendices-and-subbook.md) — §1–§2, §4

## Goal
Load `\settings\item\AddendaAttribute.txt` and `\settings\item\book_level_up.txt`, parse `jue.txt` `col[7]` (`AddendaId`) and `book.txt` `col[29]` (`sub_book_article`), implement exact `0x0060fef0`/`0x006103c0` appendix formatting, handle `S2C 0x43`, and expose `GameSession::equipped_book_view`.

## STOP — report back, do not improvise, if:
- Any of the 415 `AddendaAttribute.txt` rows in `D:\Games\Volam\Client-2021-Offline-Original` uses an expression operator outside `+`, `-`, `*`, `/`, `<`, `>`.
- Any `book_level_up.txt` column header fails integer parsing as a book `particular`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `S2cItemSync` (`crates/jx2-protocol/src/item.rs`) already preserves raw `fields[0x00..0x51]` in `GameSession::handle_item_sync`.

## Steps
### Step 1 — `crates/jx2-item/src/catalog.rs`, symbols `ItemTemplate`, `ItemCatalog`
Add `addenda_id: Option<i32>` (from `jue.txt` `col[7]`, `0x004c785f`) and `sub_book_article: Option<String>` (from `book.txt` `col[29]` on `genre=0, detail=0x70`, `0x004c76c2`) to `ItemTemplate`, with public accessors `addenda_id()` and `sub_book_article()`.

Run: `cargo test -p jx2-item --lib`
Expect: lib tests pass.

### Step 2 — `crates/jx2-item/src/book.rs` *(new)* & `crates/jx2-item/src/lib.rs`, symbols `BookItemDetails`, `BookAppendixCatalog`, `format_addenda_description`, `resolve_book_appendices`
1. `BookItemDetails::from_raw(&RawItemDetails)`: decode `practice: u32` (`fields[0..4]`), `level: u8` (`fields[4] & 0x7f`), `affinities: [u8; 4]` (`fields[9..13]`), `page_count: u8` (`fields[13]`), `book_skill_level: u8` (`fields[14]`), `socketed_jue_particulars: [u16; 4]` (`fields[0x1a..0x22]`, `0x004e6c27..0x004e6c55`).
2. `BookAppendixCatalog::from_vfs`: parse `\settings\item\AddendaAttribute.txt` (`0x005cfa40`, `Rate` default `100`) and `\settings\item\book_level_up.txt` (`0x00571410` / `0x00572150`: `next_level_practice(particular, current_level)`).
3. `format_addenda_description(entry, pct: i32) -> String`: implement exact `0x0060fef0`/`0x00610160`/`0x006103c0` evaluator (`<` hi16, `>` lo16 before Fixup, Fixup `0..=4`, signed `idiv` / `0` if `<= 0`, `%d`).
4. `resolve_book_appendices(item, catalog, appendix_catalog, bonus_0x18a) -> Vec<ResolvedBookAppendix>`: iterate slots `0..4`, stopping on first empty/invalid slot (`0x0041f42b..0x0041f4b6`, `0x00571620`).

### Step 3 — `crates/jx2-app/src/game_session.rs`, symbols `GameSession`, `EquippedBookView`, `ServerPacket::IdentifyItemSync`
1. Load `BookAppendixCatalog` alongside `ItemCatalog` (empty fallback when VFS/TSV absent).
2. Add `equipped_book_view(&self, equip_slot: u8) -> Option<EquippedBookView>` returning name, icon, level, practice, `next_level_practice`, `book_skill_id`, `book_skill_level` (effective level from `local_skills`), `sub_book_article`, and `appendices`.
3. Update `ServerPacket::IdentifyItemSync(p)` (`0x004e22b0`) to patch `RawItemDetails.fields[0x09..0x15]` on the matching item instead of returning `true` as a no-op.

### Step 4 — `crates/jx2-item/tests/book_appendix_tests.rs` *(new)* & `crates/jx2-app/tests/item_session_tests.rs`
Test: `BookItemDetails::from_raw`, all 20 corpus `[=...]` token patterns, Fixup `0..=4`, packed `Value1-196608`/`Value1>`, stop-on-first-empty slot resolution, `book_level_up.txt` levels `0/mid/99/100`, real-PAK 415-row corpus parse, and `equipped_book_view` + `S2C 0x43` update in `item_session_tests.rs`.

Run: `cargo test -p jx2-item --test book_appendix_tests && cargo test -p jx2-app --test item_session_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/host/skill_screen.rs` (`TASK-22-59B`), `GameSession::apply_decoded_server_packet` `SyncWorld` arm (`TASK-22-60B`).

## Done when
- [x] `AddendaAttribute.txt`, `book_level_up.txt`, `jue.txt` `col[7]`, and `book.txt` `col[29]` load cleanly and `format_addenda_description` matches `0x0060fef0`/`0x006103c0` across all 415 rows.
- [x] `GameSession::equipped_book_view` and `S2C 0x43` tests pass (production caller: `GameSession::equipped_book_view -> resolve_book_appendices -> format_addenda_description`).
- [x] Scoped tests pass: `cargo test -p jx2-item --lib --test book_appendix_tests --test equip_eligibility_tests` and `cargo test -p jx2-app --lib --test item_session_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-item -p jx2-app --lib --test book_appendix_tests --test item_session_tests -- -D warnings` and `cargo fmt -p jx2-item -p jx2-app -- --check`.
- [x] Sweep: `IdentifyItemSync(_) => true` no-op in `crates/jx2-app/src/game_session.rs` returns 0 hits.
- [x] No field/state is written but never read (note `U-BK-1` `bonus_0x18a = 0` documented with `TODO(U-BK-1)`).

## Log (one line per work session, maximum 5)
- 2026-12-11: Completed and reviewed (approved on first pass); scoped tests, clippy, and fmt passed.
