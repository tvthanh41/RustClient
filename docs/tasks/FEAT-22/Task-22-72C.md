# TASK-22-72C: Fix `S2C 0x7e` NPC-linked missile skip-while-active guard, namespace isolation, and despawn cleanup

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** [TASK-22-72B](Task-22-72B.md) (must be Completed), [TASK-22-67D](Task-22-67D.md) (Completed)
- **Evidence:** [docs/evidence/skill-vfx-systemic-remediation-audit.md](../../evidence/skill-vfx-systemic-remediation-audit.md) — §1, §2 (Defect 4: `0x004e59d6..0x004e5b45`, `0x004e5a12..0x004e5a18`)

## Goal
Match legacy `KNpc::NpcMedSync` (`0x004e5a12..0x004e5a18`) so repeated `S2C 0x7e` packets skip respawning while the NPC's linked missile is active (preserving `.3e` `phase_start_tick`), isolate NPC-linked tracking in `by_linked_npc_id` separate from `by_net_id`, and clean up linked missiles on `S2C 0x29` removal or NPC death.

## STOP — report back, do not improvise, if:
- Any test outside `crates/jx2-world/tests/missile_npc_sync_tests.rs` (`:107-183`, `:404-407`) depends on unconditional `0x7e` replacement or `get_by_net_id` for `S2C 0x7e` missiles.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation` with `TASK-22-72B` committed.
2. Read `crates/jx2-combat/src/missile/engine.rs` (`MissileEngine`, `ActiveMissile`, `MissileSpawnParams`, `spawn`, `clear`, `apply_s2c_remove`, `step_tick`, `retire_stale_type1`), `crates/jx2-world/src/sync.rs:1348-1394`, `crates/jx2-world/src/world.rs:2161-2241`, and `crates/jx2-world/tests/missile_npc_sync_tests.rs`.

## Steps
### Step 1 — `crates/jx2-combat/src/missile/engine.rs`, `MissileEngine` & `ActiveMissile`
1. Add `pub linked_npc_id: Option<u32>` on `ActiveMissile` and `MissileSpawnParams` (`[missile+0x54..+0x58]`), plus `by_linked_npc_id: HashMap<u32, MissileKey>` on `MissileEngine`.
2. Add linked-NPC helpers on `MissileEngine`:
```rust
/// Resolves an `S2C 0x7e` NPC-linked missile by owning NPC `dw_id` (`0x004e5a12`).
#[must_use]
pub fn get_by_linked_npc_id(&self, npc_dw_id: u32) -> Option<(MissileKey, &ActiveMissile)>

/// Refreshes position/dir/`last_sync_tick` for an active linked missile without resetting
/// `phase_start_tick` (`0x004e5a12..0x004e5a18`). Returns `false` if none is active.
pub fn refresh_linked_npc_missile_sync(
    &mut self,
    npc_dw_id: u32,
    spatial: MapCellCoord,
    dir: u8,
    now_tick: u64,
) -> bool

/// Removes the missile linked to `npc_dw_id` on NPC despawn or death.
pub fn remove_by_linked_npc_id(&mut self, npc_dw_id: u32) -> bool
```
3. Maintain `by_linked_npc_id` symmetrically with `by_net_id` in `spawn` eviction, `step_tick` (`UnloadedRegion` / `Vanish`), `retire_stale_type1`, `apply_s2c_remove`, and `clear`.

Run: `cargo test -p jx2-combat --lib --test missile_engine_tests --test missile_lifecycle_tests`
Expect: all pass, 0 failed.

### Step 2 — `crates/jx2-world/src/sync.rs` & `crates/jx2-world/src/world.rs`
1. In `WorldSyncHandler::on_npc_med_sync` (`sync.rs:1348-1393`):
   - If `p.id != 0 && world.missiles.refresh_linked_npc_missile_sync(p.id, spatial, dir, current_tick)`, skip `world.missiles.spawn(...)` (`0x004e5a12..0x004e5a18`).
   - Otherwise spawn with `net_id: None` and `linked_npc_id: (p.id != 0).then_some(p.id)`.
2. In `WorldState::remove_entity` (`world.rs:2161-2198`, called by `S2C 0x29` `on_npc_remove_sync`) and NPC death cleanup (`world.rs:2237-2239`, reached by `S2C 0x26` cmd `0x08` and `S2C 0x2a`), call `self.missiles.remove_by_linked_npc_id(dw_id)`.

### Step 3 — Tests in `crates/jx2-world/tests/missile_npc_sync_tests.rs`
1. Update legacy-contradicting assertions in `s2c_0x7e_spawns_and_replaces_npc_linked_missile` (`:107-183`) and `s2c_0x7e_applies_lua_skill_level_missile_overrides` (`:404-407`) to query `get_by_linked_npc_id` and assert skip-while-active preservation of `MissileKey` and `phase_start_tick`.
2. Add tests:
   - `s2c_0x7e_skips_respawn_and_preserves_phase_start_tick_while_active`
   - `s2c_0x7e_and_s2c_0x2b_same_id_do_not_collide_in_namespaces`
   - `s2c_0x29_remove_and_death_clean_up_linked_npc_missile`

Run: `cargo test -p jx2-world --lib --test missile_npc_sync_tests --test missile_simulation_tests --test network_sync_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- `crates/jx2-world/tests/network_sync_tests.rs` (3,539 lines — read/run only).
- `crates/jx2-combat/src/missile/engine.rs` `InitFly` / `OnFly` / `Type == 4` logic (`TASK-22-72A`) and `apply_s2c_sync` (`TASK-22-72B`).

## Done when
- [x] `s2c_0x7e_skips_respawn_and_preserves_phase_start_tick_while_active` & `s2c_0x7e_and_s2c_0x2b_same_id_do_not_collide_in_namespaces` pass (production caller: `WorldSyncHandler::on_npc_med_sync -> MissileEngine::refresh_linked_npc_missile_sync`).
- [x] `s2c_0x29_remove_and_death_clean_up_linked_npc_missile` passes (production caller: `WorldState::remove_entity` & `WorldState::send_command -> MissileEngine::remove_by_linked_npc_id`).
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test missile_engine_tests --test missile_lifecycle_tests` and `cargo test -p jx2-world --lib --test missile_npc_sync_tests --test missile_simulation_tests --test network_sync_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat --lib --test missile_engine_tests --test missile_lifecycle_tests -- -D warnings`, `cargo clippy -p jx2-world --lib --test missile_npc_sync_tests -- -D warnings`, and `cargo fmt -p jx2-combat -p jx2-world -- --check`.
- [x] Sweep: `by_linked_npc_id` in `crates/` shows symmetric cleanup in `spawn`, `step_tick`, `retire_stale_type1`, `apply_s2c_remove`, and `clear`.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Isolated S2C 0x7e linked missiles in `by_linked_npc_id`, added skip-while-active refresh preserving `phase_start_tick`, wired despawn/death cleanup in `WorldState::remove_entity`/`send_command`, and updated/added unit+sync tests; tests 25 jx2-combat + 76 jx2-world passed; clippy/fmt clean.
