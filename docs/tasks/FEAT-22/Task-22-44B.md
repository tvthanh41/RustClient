# TASK-22-44B: Enforce pre-cast `HorseLimit`, `WeaponLimit`, `CastInCity`, and cost gates and surface rejection notices

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Issue #6: mounted attack swing played with 0 damage)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-22-43B (must be Completed), TASK-22-44A (must be Completed)
- **Evidence:** [docs/evidence/mount-sync-skillbar-and-cast-gates.md](../../evidence/mount-sync-skillbar-and-cast-gates.md) — §3 & Addendum (2026-12-09) §2

## Goal
Validate `HorseLimit` (`0`/`1`/`2`, including `IsRidingWarHorse` `0x004abdb0`), `WeaponLimit` (`-1`, `0x8000`, `1 << detail_type`, durability `> 0`), `CastInCity` (`entity_flags & 0x8`), and `CheckCost` (`cost_mana_percent`, `cost_life_point/percent`, `cost_stamina_point`) inside `validate_cast`/`GameSession::check_cast`, preventing rejected casts from swinging or sending `C2S 0x23`, and surface Vietnamese notices in `ScreenHost`.

## STOP — report back, do not improvise, if:
- Existing `CastSnapshot` struct literals across `crates/` fail to compile without adding a clean `Default` or updating callers in `crates/jx2-combat/tests/combat_validator_tests.rs`.
- `actor_equipped_weapon_detail_type` / `EquipSlot::Weapon` durability layout differs from `jx2-item`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "CastSnapshot {" -- crates/` lists all struct literal sites.

## Steps
### Step 1 — `crates/jx2-combat/src/validator.rs`, symbols `CastRejection`, `CastSnapshot`, `validate_cast`
1. Add variants to `CastRejection`: `ForbiddenOnHorse`, `RequiresWarhorse`, `UnarmedForbidden`, `WeaponMismatch`, `WeaponBroken`, `ForbiddenInCity`, `InsufficientLife { required: i32, available: i32 }`, `InsufficientStamina { required: i32, available: i32 }`, plus `pub fn legacy_message(self) -> Option<&'static str>` returning the exact legacy Vietnamese strings from `z_unpacked.exe`:
   - `ForbiddenOnHorse` -> `"Không thể cưỡi ngựa khi sử dụng võ công này!"` (`0x0091e3a8`)
   - `RequiresWarhorse` -> `"Bạn cần phải cưỡi chiến mã đặc thù để sử dụng võ công này!"` (`0x0091e4a8`)
   - `UnarmedForbidden` -> `"Bạn không thể tay không sử dụng võ công này!"` (`0x0091eda8`)
   - `WeaponMismatch` -> `"Vũ khí của bạn không phù hợp với võ công sử dụng!"` (`0x0091e2a8`)
   - `WeaponBroken` -> `"Trang bị đã hỏng, không thể sử dụng võ công này!"` (`0x009203a8`)
   - `ForbiddenInCity` -> `"Võ công này không thể sử dụng tại đây!"` (`0x0091f2a8`)
   - `InsufficientMana { .. }` -> `"Nội lực không đủ!"` (`0x0091e8a8`)
   - `InsufficientLife { .. }` -> `"Sinh lực còn lại không đủ!"` (`0x0091e9a8`)
   - `InsufficientStamina { .. }` -> `"Thể lực hiện tại không đủ!"` (`0x009200a8`)
2. Add fields to `CastSnapshot` (`actor_is_riding: bool`, `actor_has_warhorse: bool`, `actor_in_city: bool`, `cast_in_city: bool`, `horse_limit: u8`, `weapon_limit: i32`, `equipped_weapon_detail_type: Option<u16>`, `equipped_weapon_durability: Option<i32>`, `actor_life: Option<i32>`, `life_cost: i32`, `actor_stamina: Option<i32>`, `stamina_cost: i32`), and implement `Default` (with `cast_in_city: true`, `weapon_limit: -1`) or update test fixtures in `combat_validator_tests.rs`.
3. In `validate_cast` (`0x004a6e02`, `0x00597bef..0x00597e76`, `0x005958e0`):
   - Enforce `CastInCity`: if `actor_in_city && !cast_in_city` -> `ForbiddenInCity` (`0x004a6e02`).
   - Enforce `horse_limit`: `1` rejects if `actor_is_riding` (`ForbiddenOnHorse`); `0` rejects if `actor_is_riding && !actor_has_warhorse` (`RequiresWarhorse`); `2` rejects if `!actor_is_riding || !actor_has_warhorse` (`RequiresWarhorse`).
   - Enforce `weapon_limit` when `weapon_limit != -1`: if `equipped_weapon_detail_type` is `None`, reject `UnarmedForbidden` unless `(weapon_limit & 0x8000) != 0`; if `Some(dt)`, reject `WeaponMismatch` unless `dt < 31 && (weapon_limit & (1i32 << dt)) != 0`, and reject `WeaponBroken` if `equipped_weapon_durability.is_some_and(|d| d <= 0)`.
   - Enforce `life_cost` (`InsufficientLife`) and `stamina_cost` (`InsufficientStamina`) alongside `mana_cost` (`InsufficientMana`).

### Step 2 — `crates/jx2-app/src/game_session.rs`, symbol `GameSession::check_cast`
Populate the new `CastSnapshot` fields from `actor.entity_flags & 0x8 != 0` (`actor_in_city`), `data.attr_value("skill_cast_in_city").map_or(row.cast_in_city, |v| v != 0)`, `actor.equipment.is_riding`, `is_riding_warhorse` (`0x004abdb0`: slot `0xa` horse item `(detail_type == 6 && actor.faction == 6) || detail_type == 20`), `SkillCombatRow::{horse_limit, weapon_limit}`, `ItemRoom::Equip` weapon slot (`2`), and resolved `CheckCost` totals (`cost_mana_point + max_mana * cost_mana_percent / 100` with min `1` when `% > 0`; same for `life` and `cost_stamina_point`). Ensure `request_cast` continues to skip `NpcCommand::Attack` and `C2S 0x23` whenever `check_cast` returns `CastDecision::Rejected(_)`.

### Step 3 — `crates/jx2-screens/src/host.rs`, symbol `handle_combat_action` call sites (`~lines 6864, 6897, 6956, 7713..7748`)
Inspect `CombatInputOutcome::Cast(CastDecision::Rejected(reason))` from `handle_combat_action` and push `reason.legacy_message()` (when `Some(msg)`) to `world.session.push_system_message(msg)` (rate-limited or deduplicated per click so holding mouse doesn't spam every frame).

### Step 4 — `crates/jx2-combat/tests/combat_validator_tests.rs` (292 lines) & `crates/jx2-app/tests/combat_cast_validation_tests.rs` (519 lines)
Add unit & integration tests covering: mounted `HorseLimit=1` rejection (no `NpcDoing::Attack`, no `C2S 0x23`), `HorseLimit=0/2` warhorse vs non-warhorse, `CastInCity=false` rejection in city (`entity_flags & 0x8 != 0`), `cost_mana_percent` / `cost_life_point` / `cost_stamina_point` rejections, `WeaponLimit=0x8000` (unarmed) vs `WeaponLimit=1` (gloves) vs broken weapon (`durability == 0`), and valid cast admission after dismounting with matching weapon.

Run: `cargo test -p jx2-combat --test combat_validator_tests && cargo test -p jx2-app --test combat_cast_validation_tests --test combat_cast_stages_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-app/src/game_session.rs` `selected_skill` L/R split (owned by TASK-22-45A).

## Done when
- [x] `validate_cast` and `GameSession::check_cast` enforce `HorseLimit`, `IsRidingWarHorse` (`0x004abdb0`), `WeaponLimit` + durability, `CastInCity`, and mana/life/stamina cost checks.
- [x] Rejected casts never trigger `NpcDoing::Attack` or `C2S 0x23`, and `ScreenHost` surfaces legacy Vietnamese notices in system chat.
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test combat_validator_tests`, `cargo test -p jx2-app --lib --test combat_cast_validation_tests --test combat_cast_stages_tests --test combat_session_tests`, and `cargo test -p jx2-screens --lib`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat -p jx2-app -p jx2-screens --lib --test combat_validator_tests --test combat_cast_validation_tests -- -D warnings` and `cargo fmt -p jx2-combat -p jx2-app -p jx2-screens -- --check`.

## Log
- 2026-12-10: Completed via auto-task-runner (`exec-1` / `fix-1-1` `gemini-4-hydrogen-high`, `review-1-2` `gemini-4-neon-high` APPROVED).
