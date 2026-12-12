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

## Addendum (2026-12-12) — Skill activation

This corrects §1, §3–4 and U-22-73-1. Static observations refer to the header's SHA-256-verified repack. Repeat `objdump -d -M intel --start-address=<start> --stop-address=<end> <binary>` over each range below, using `-s` for data. Names are inferred from the call sites. No server behavior was measured.

- **B1–B3 confirmed with an address correction.** The equip routine starts at `0x00503af0`. At `0x00503c70` it calls the index wrapper `0x004fe900`, which calls `0x004fe960` at `0x004fe947`. Both book details bypass the zero-durability exit at `0x004b1e8c..0x004b1ec2`. The cited add and remove calls target the NPC's list at `+0x35e0`.
- **U-22-73-1 resolved.** At `0x004c6232..0x004c6340`, both book details read column 8 (zero-based 7) and parse two semicolon-delimited integers (data `0x008745bc..0x008745c4`). The locals at `ebp-0x80` and `ebp-0x3c` lie at offsets `+0x394` and `+0x3d8` of the template at `ebp-0x414` (`0x004c78bd..0x004c78e2`). The template copy at `0x004cfc6a..0x004cfc7e` places these at `ebp-0x6c` and `ebp-0x28`. The book branch at `0x004cffbf..0x004cffee` writes them to item `+0x58` and `+0x80`. Both IDs come from the template. The shared mastery byte comes from packet `+0x1b` via `0x004e6bd5..0x004e6c21` (see [book sync](f5-book-appendices-and-subbook.md)).
- **B4 uses Style1.** Vtable slot `0x00885138` points to `0x0059da30..0x0059da47`, which reads `[this+4+4*selector]`. The loader at `0x0059acde..0x0059ad9b` and strings at `0x00883f38..0x00883f58` identify selector 2 as Route, 4 as normalized Type and 6 as Style1. Sub-book eligibility at `0x004ff2ab..0x004ff38f` requires base level ≥10 for a resolved primary with Style1 3 or 7. The check precedes the grant.
- **B4–B5 have distinct update modes.** At `0x00571d00..0x00571f45`, eligibility and positive mastery gate additions. A resolved primary with Style1 3 or 7 calls `0x0051a0a0(id, ±mastery, 1)` on add/remove. Other primaries and the independently checked positive secondary use `0x00519e70(id, mastery, 1, 0)` on add and delete by ID via `0x0051a020` on removal. Secondary removal checks the ID without rechecking mastery. The main book also calls `0x005160d0` on removal.
- **No highest-level merge.** At `0x00519e70..0x0051a098`, insertion requires a skill lookup. A positive Route is compared to signed NPC byte `+0xaa` when both context lookups succeed. An existing entry with update enabled calls `0x0051a0a0(id, mastery, 0)`. At `0x0051a0a0..0x0051a26e`, mode 0 replaces and mode 1 adds to the stored base. Missing entries delegate to insertion. Changes to nonpositive levels delete, and changes above the applicable limit are rejected. The [learned-skill handler](combat-learned-skill-sync.md) at `0x004e7c16..0x004e7cab` also replaces or deletes by ID. These paths establish local grants without requiring a learned packet. They cannot establish that the server never sends an overlapping ID or that removal restores an older entry.
- **B6 distinguishes two levels.** At `0x0041f55f..0x0041f5b6` the book query returns the primary ID even if its level is zero. With an output pointer it reads the current byte (`+0x39`) via `0x004220a0..0x00422102`. The base byte is `+0x38`. At `0x0051b063..0x0051b102` the current level is the lesser of base plus the adjustment from `0x0059f870` and the actor-specific limit from `0x0046eb90..0x0046ec40`. Registration alone proves neither selection nor casting.

**Rust audit at `3660be0`.** Reproduce with `rg -n 'miji_skill_id|style1|local_skills|validate_cast|request_cast|trigger_quickbar_slot|equipped_book_view' crates`. In `jx2-item/src/catalog.rs` only the first token is parsed. In `jx2-combat/src/data/skill_def.rs`, `SkillDef` exposes Style1 and Type but lacks Route. In `jx2-app/src/game_session.rs`, `WorldEquipSkillLookup` supplies Type for style. The §4 omissions apply to grants absent from learned levels. The F5 book view, candidate lists and cooldown lookup use learned levels, and `jx2-combat/src/validator.rs::validate_cast` independently checks the roster. Type 20 passes the right-slot type filter, while left selection also requires `cast_in_left_key`. Only `request_cast` queues the attack after validation and state-machine acceptance. Existing F5 hit tests, rendering and hover live in `jx2-screens/src/host/skill_screen.rs`.

## Addendum (2026-12-12) — Practice lookup and sample data

**Observed.** This supersedes §2, the cap inference in §4.2 and the sample's implied left-slot eligibility. Used by [TASK-22-73B](../tasks/FEAT-22/Task-22-73B.md) and [TASK-22-73C](../tasks/FEAT-22/Task-22-73C.md).

- Repeat the header's disassembly command for `0x00571410..0x00571620` and `0x00572150..0x005721c2`. The latter returns the indexed cell for a found key and target level 1–99, zero at 100 or above, and `INT_MAX` for a missing key below 100 or a nonpositive target. It never scans for a maximum. Rust's `BookAppendixCatalog::next_level_practice` takes the **current** level and adds one internally. See [tooltip rendering](item-tooltip-formatting.md) for the independent practice numerator.
- Reproduce with `jx2_data::load_tab_bytes_from_vfs` on `D:/Games/Volam/Client-2021-Offline`, `FindFileMode::PakFirst`, loading `data/update_c.pak` then `data/settings_c.pak` as in `selected_update_c_resolves_real_affixes_and_weapons`. Split decoded bytes on LF, trim CR and split on tabs. Paths below are relative to `settings/`, hashes are SHA-256 of decoded bytes.
- `item/book_level_up.txt` (84,973 bytes, `9447bfa0b9a628776a139a3554055bbe5c85a35be5b7610a998a396ece64940e`) has 208 unique particulars after the first header cell. All 98 rows for levels 2–99 are positive across all 208 columns. For particular 30051, zero-based column 193, level 99 requires 1500. Lower caps of 70, 80 or 90 and a missing-curve fallback to 99 lack support here. A zero denominator alone establishes neither a server cap nor a casting restriction.
- `item/book.txt` (74,158 bytes, `bd192a409ee54bf1b920d2432a415660861181419e3b0445b93752c8da60df62`) has 122 rows with a positive second skill token. Key `(0,107,30051)` has `30235;30236` in column [7], required level 90 in [24] and route 11 in [27].
- `skill/skills.txt` (384,404 bytes, `f8474edd0694e97f1446285442c9c8eadb2176d750f852133e1d6e19e091a1fb`) rows 2171–2172, counting the header, have IDs 30235 and 30236, both MaxLevel 10, Route 11 and CastInLeftKey 0. Their Type/Style1 pairs are 20/2 and 3/14. The primary also has HorseLimit 1 and CastInCity 0. The §3 fields are accurate for the separate loose file (422,663 bytes, `98cc0401064e1656155fd0fd36ad8b7a3aaf622719aca294ba9a0416e1acd483`, row 2386). Select by ID across profiles.
