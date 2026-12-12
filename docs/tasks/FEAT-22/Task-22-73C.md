# TASK-22-73C: Equipped Book Skill Registration, Active Casting, and Per-Book Max Level Integration

- **Status:** [ ] Planned
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** [TASK-22-73A](Task-22-73A.md)
- **Evidence:**
  - [docs/evidence/book-skill-activation-and-max-level.md](../../evidence/book-skill-activation-and-max-level.md) — §1 (`KItemList::Equip` `0x00503c70`, `ApplyMagicAttribToNPC` `0x004b1e70`, `RemoveMagicAttribFromNPC` `0x004b2790`, `KBookManager::AddBookSkill` `0x00571d00`, `RemoveBookSkill` `0x00571e30`, `KSkillList::AddSkill` `0x00519e70`), §2, §3 (`skills.txt` Row 2386), §4

## Goal
Mirror legacy `KBookManager::AddBookSkill` / `RemoveBookSkill` in `GameSession` so skills granted by equipped Main Books (`EquipSlot::Book`, `0x0b`) and Sub-Books (`EquipSlot::SubBook`, `0x09`) are dynamically registered into the local player's effective skill roster whenever equipment or player state changes—making maxed (and in-progress, `book_skill_level > 0`) book skills selectable on L/R skill slots, bindable to QuickBar, visible with live levels on F5 `ObjSkill`, and actively castable with full cooldown tracking and per-book max-level awareness.

## STOP — report back, do not improvise, if:
- `C2S 0x23` (`DoAttack`) uses a different wire encoding for book skills than standard learned skills (verify against `KSkillList::AddSkill` `0x00519e70` — it inserts into the same `KSkillList`, so standard `C2S 0x23` applies; stop only if a server rejection is observed).
- Equipping a book that grants a passive/bonus skill (`type == 3 || type == 7`) would conflict with existing `S2C 0x32` bonus-level bookkeeping — preserve `S2C 0x32` base levels cleanly and layer book skill grants separately so unequipping restores exact prior levels.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Read `crates/jx2-app/src/game_session.rs:860-930, 3770-3855, 4080-4150, 6865-6925` and `crates/jx2-screens/src/host.rs:2950-2995`.

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, Equipped Book Skill Roster
1. Maintain a derived/reconciled `equipped_book_skills: BTreeMap<u16, u8>` (single source of truth recomputed whenever equipment slots `EquipSlot::Book`/`EquipSlot::SubBook`, local player route/level/sex, or `S2C 0x31` item details update — never mutated manually in two places):
   - For each equipped book in `EquipSlot::Book` (`0x0b`) and `EquipSlot::SubBook` (`0x09`):
     - Verify `can_equip` eligibility (`[item+0xbb1]`, `0x00503c95`: level/reborn, sex, route).
     - Read `miji_skill_id` (`[item+0x58]`) and `book_skill_level` (`[item+0x56d]`); skip if either is `0` (`0x00571d00`).
     - Check `SkillTable::get(miji_skill_id)`: enforce `skill.route == player.route` when `skill.route > 0` (`0x00519f14`).
     - If `skill.skill_type == 3 || skill.skill_type == 7` (passive/special), record as a bonus-level contribution (`AddBonusLevel` `0x0051a0a0`); otherwise insert into `equipped_book_skills` (taking max level if both slots or `local_skills` provide the same ID).
     - Check `U-22-73-1`: if a secondary skill ID field is present on `BookItemDetails` and `> 0`, register it through the same path.
   - When a book is unequipped or replaced, recomputing `equipped_book_skills` automatically removes its grant (mirroring `RemoveBookSkill` `0x00571e30`) and clears `left_skill`/`right_skill` if they pointed to a now-unavailable book skill.
2. Unify effective skill queries across `GameSession` so every consumer reads `local_skills` union `equipped_book_skills`:
   - `resolve_learned_skill_level(skill_id)` (`game_session.rs:3808`)
   - `left_skill_candidates()` (`3774`) and `right_skill_candidates()` (`3792`)
   - `check_cast()` (`6877`) and `cast_skill()` / `use_quickbar_slot()`
   - `skill_cooldown_progress()` (`4105`)
   - `equipped_book_view()` (`886`): populate `max_book_level` via `BookAppendixCatalog::max_book_level(particular)` and reconcile `ObjSkill` active level with `resolve_learned_skill_level(miji_skill_id)` (`0x0041f570..0x0041f5b6`).

### Step 2 — `crates/jx2-screens/src/host.rs`, F5 Book `ObjSkill` & QuickBar Binding
1. Ensure F5 `Mật tịch` / `Phó Mật tịch` `ObjSkill` supports selecting/binding the active book skill (click / drag to QuickBar, hover skill tooltip) whenever `resolve_learned_skill_level(miji_skill_id)` is `Some(lv)` with `lv > 0`, and displays per-book max level (`max_book_level`) accurately instead of assuming a hardcoded 99 cap.
2. Verify `KUiSkillTree` (`0x49ed0636`) L/R skill selector popup lists eligible equipped book skills (e.g., `ID=30235`, `Type=20`, `[Bí Điển] Hỗn Độn Trấn Nhạc Chưởng`) automatically via `left_skill_candidates` / `right_skill_candidates`.

### Step 3 — Tests (`crates/jx2-app/tests/` & `crates/jx2-screens/tests/`)
1. `equip_maxed_book_registers_active_skill_for_selection_and_cast`: equip a level-99 book (`ID=30235`, `book_skill_level=10`, matching route `11`), verify it appears in `right_skill_candidates`, `resolve_learned_skill_level(30235) == Some(10)`, and `check_cast` allows casting (`C2S 0x23` emitted).
2. `unequip_book_removes_skill_and_blocks_cast`: unequip the book, verify `resolve_learned_skill_level(30235) == None`, removed from `right_skill_candidates`, and `check_cast` rejects casting.
3. `book_skill_route_and_level_zero_gates_block_registration`: verify wrong-route player or `book_skill_level == 0` does **not** register the skill.
4. `book_with_custom_max_level_reports_per_book_cap`: verify two books with different `book_level_up.txt` caps (e.g., 70 vs 99) report their respective `max_book_level` and `0/0` practice at cap.

Run: `cargo test -p jx2-app --lib` and affected `jx2-screens` tests.
Expect: all pass, 0 failed.

## Do NOT touch
- `crates/jx2-item/src/catalog.rs` and `attributes.rs` (`TASK-22-73A`).
- `crates/jx2-ui/src/item_screen.rs` (`TASK-22-73B`).
- Existing `S2C 0x32` learned-skill decoding in `jx2-protocol`.

## Done when
- [ ] `equip_maxed_book_registers_active_skill_for_selection_and_cast` and `unequip_book_removes_skill_and_blocks_cast` pass (production callers: `GameSession::right_skill_candidates`, `check_cast`, `cast_skill`, `equipped_book_view`).
- [ ] `book_skill_route_and_level_zero_gates_block_registration` and `book_with_custom_max_level_reports_per_book_cap` pass (both allowed and blocked boundary paths tested).
- [ ] `U-22-73-1` resolved and recorded in `docs/evidence/book-skill-activation-and-max-level.md` if secondary book skill is observed.
- [ ] Scoped tests pass: `cargo test -p jx2-app --lib` and affected `jx2-screens` / `jx2-combat` tests.
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-app -p jx2-screens --lib -- -D warnings` and `cargo fmt -p jx2-app -p jx2-screens -- --check`.

## Log (one line per work session, maximum 5)
