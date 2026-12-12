# Evidence: Equipped Book Skill Activation & Per-Book Max Level

- **Binary:** `C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (plus `D:/Games/Volam/Client-2021-Offline/settings/skill/skills.txt`)
- **Date:** 2026-12-11
- **Confidence:** `observed` (direct `objdump -d -M intel` disassembly of `z_unpacked.exe`, inspection of `skills.txt` row 2386, and Rust source audit of `crates/jx2-app/src/game_session.rs`, `crates/jx2-item/src/book.rs`, and `crates/jx2-combat/src/data/skill_def.rs`)
- **Reproduce:** `objdump -d -M intel --start-address=0x00503c70 --stop-address=0x00503e10 <binary>`, `objdump -d -M intel --start-address=0x004b1e70 --stop-address=0x004b1f40 <binary>`, `objdump -d -M intel --start-address=0x004b2790 --stop-address=0x004b2810 <binary>`, `objdump -d -M intel --start-address=0x00571d00 --stop-address=0x00572190 <binary>`, `objdump -d -M intel --start-address=0x00519e70 --stop-address=0x00519f80 <binary>`
- **Used by:** [TASK-22-73A](../tasks/FEAT-22/Task-22-73A.md), [TASK-22-73C](../tasks/FEAT-22/Task-22-73C.md)

## 1. Legacy Equip-Time Book Skill Registration (`z_unpacked.exe`)

Book skills (`mật tịch` / `phó mật tịch`) are **not** synced via `S2C 0x32` learned-skill records. Instead, the legacy client registers and unregisters the book's skill dynamically into the local player's `KSkillList` whenever a book is equipped or unequipped:

| ID | VA / Location | Observation |
| --- | --- | --- |
| B1 | `KItemList::Equip` (`0x00503c70..0x00503e00`) | Calls `CanEquip` (`0x004fe900`) and stores the resulting eligibility bool in `[item+0xbb1]` (`0x00503c95`). Calls `KItem::ApplyMagicAttribToNPC` (`0x004b1e70` at `0x00503da1`). For equipment slots `0x0b` (Main Book) and `0x09` (Sub-Book), also calls `0x005720f0` (`0x00503dd0`) and `KBookManager::ApplyBookAddenda` (`0x00571f50` at `0x00503df5`). |
| B2 | `KItem::ApplyMagicAttribToNPC` (`0x004b1e70`) | Checks `[item+0xbb1] != 0`; when `genre == 0 && (detail == 0x6b \|\| detail == 0x70)`, calls `KBookManager::AddBookSkill(player, item)` (`0x00571d00` at `0x004b1f03`). |
| B3 | `KItem::RemoveMagicAttribFromNPC` (`0x004b2790`) | When `genre == 0 && (detail == 0x6b \|\| detail == 0x70)`, calls `KBookManager::RemoveBookSkill(player, item)` (`0x00571e30` at `0x004b27da`). |
| B4 | `KBookManager::AddBookSkill` (`0x00571d00`) | Gates on `[item+0xbb1] != 0`, `[item+0x58] > 0` (`miji_skill_id`), and `[item+0x56d] > 0` (`book_skill_level`). Queries skill type via `vtable+4(6)`: if type is `3` or `7` (passive/special), calls `KSkillList::AddBonusLevel` (`0x0051a0a0`); otherwise calls `KSkillList::AddSkill(miji_skill_id, book_skill_level, 1, 0)` (`0x00519e70`). Also registers secondary skill `[item+0x80]` if `> 0`. `RemoveBookSkill` (`0x00571e30`) reverses both. |
| B5 | `KSkillList::AddSkill` (`0x00519e70`) | Enforces `skill.Route == player.route` when `skill.Route > 0` (`0x00519f14`), then inserts/updates the skill entry in the player's active `KSkillList`, making it immediately selectable on L/R slots, QuickBar, F5 `ObjSkill`, and castable. |
| B6 | `0x0041f570..0x0041f5b6` | F5 Book `ObjSkill` queries `KSkillList::GetCurrentLevel(miji_skill_id, 1)` (`0x004220a0`) rather than only reading the raw item field. |

## 2. Per-Book Maximum Book Level (`book_level_up.txt`)

- `KBookManager::Init` (`0x00571410`) loads `settings\item\book_level_up.txt` into a per-particular practice table covering book levels `2..=99`.
- `KBookManager::GetNextLevelPractice(particular, next_level)` (`0x00572150`) returns `0` whenever `next_level >= 100` or `curve[next_level] == 0`. A book's maximum level is therefore the highest `level` for which `curve[level] > 0` (different books cap at different max levels, e.g. 70, 80, 90, 99).
- When `book_level == max_book_level(particular)`, `GetNextLevelPractice(particular, level + 1)` returns `0`, which produces `Luyện: 0/0` on maxed-out books (matching the screenshot `[Bí Điển] Mật Tịch Hỗn Độn...`, `Cấp: 99`, `Luyện: 0/0`).

## 3. Sample Skill Verification (`skills.txt`)

- `settings\skill\skills.txt` Row 2386:
  - `ID=30235`, `Name=[Bí Điển] Hỗn Độn Trấn Nhạc Chưởng`, `MaxLevel=10`, `Faction=10`, `Route=11`, `Type=20`, `TargetType=1`, `WeaponLimit=1`.
- `crates/jx2-combat/src/data/skill_def.rs:794` and `crates/jx2-app/src/game_session.rs:6898` already treat `Type == 20` as right-selectable and castable once present in the player's learned/effective skill roster.

## 4. Verified Rust Defects

1. **Missing book skill registration (`crates/jx2-app/src/game_session.rs`):** `GameSession` never registers equipped book skills (`miji_skill_id` at `BookItemDetails.book_skill_level`, plus secondary skill if present) from equipped Main Book (`EquipSlot::Book`, `0x0b`) or Sub-Book (`EquipSlot::SubBook`, `0x09`) into the effective skill roster on equip, item sync, or unequip. As a result:
   - `left_skill_candidates` (`game_session.rs:3774`) and `right_skill_candidates` (`3792`) omit equipped book skills.
   - `resolve_learned_skill_level` (`3808`) returns `None`, causing `check_cast` (`6877`) to reject casts and `skill_cooldown_progress` (`4105`) to miss cooldowns.
   - `equipped_book_view` (`886`) does not reconcile active skill availability with `KSkillList` eligibility (equip requirements + route check).
2. **Missing per-book max-level helper (`crates/jx2-item/src/book.rs`):** `BookAppendixCatalog` parses `book_level_up.txt` via `next_level_practice(particular, next_level)` but exposes no `max_book_level(particular)` helper for UI/tooltip display and max-level gating.

## Unknowns

| ID | Owner | Verification condition |
| --- | --- | --- |
| U-22-73-1 | TASK-22-73C | Verify whether secondary book skill `[item+0x80]` (`RawItemDetails` field offset) is populated on any live `S2C 0x31` book packet in `book.txt` or remains `0` across current server books; wire if present in `BookItemDetails`, otherwise document as `0` until observed. |
