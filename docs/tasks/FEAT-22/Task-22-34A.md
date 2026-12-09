# TASK-22-34A: Make run mode single-sourced, send C2S 0x24 Run/Walk, and halt prediction on hard snap

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — issue #3 cannot move / rubber-banding)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** TASK-22-31B and TASK-22-33B (must be Completed)
- **Evidence:** [docs/evidence/live-protocol-and-movement-audit.md](../../evidence/live-protocol-and-movement-audit.md) — §2 rows M-2..M-5; §5 U-22-34-2

## Goal
Local run/walk state gets one writer seam fed by S2C `0x23`/`0x27` and by the local toggle, which now emits `C2S 0x24` cmd 3/4. A local-player hard snap (`S2C 0x25`, delta > 400) stops the active `Walk`/`Run` so prediction cannot re-walk a rejected path.

## STOP — report back, do not improvise, if:
- A snippet below does not match the code at its anchor symbol; a speed constant must change (scaling local speeds is NOT in this task, U-22-34-2 follow-up).
- Step 1 shows real-PAK speeds other than Walk 5 / Run 14; or a live probe shows the `u32` at `C2S 0x24 +1` is not the local `dw_id` (U-22-34-4).
- `S2C 0x27` `cmd_state` 1 (Stand) / 2 (Sit) behavior is needed: bodies `0x0049d2b3`/`0x0049d35b` are not mapped to Rust states (U-22-34-3).

## Pre-flight
1. `git status` clean; on the branch above.
2. `git grep -n "\.run_mode = " -- "crates/*/src"` returns exactly 2 hits (`game_session.rs`); `git grep -n "fn set_run_mode" -- crates/jx2-world/src` returns 0 hits.

## Steps
### Step 1 — `docs/evidence/live-protocol-and-movement-audit.md` (append-only addendum, resolves U-22-34-2)
Run: `cargo test -p jx2-world --test template_and_entity_tests player_setting_ini_loads_walk_and_run_speeds` and `--test stat_equip_sync_tests enter_world_frame_populates_combat_tags`. Expect: both pass (Walk 5 / Run 14 from the ini and pcap tag `0x2c`). Append a dated `## Addendum`: local per-tick speed 5/14 vs live-measured server 10/28 (ratio 2.0); tag `0x2c` is never sent to `cbtest`; speeds are not changed here. Never edit existing evidence text.

### Step 2 — `crates/jx2-world/src/entity.rs`, `impl WorldEntity`, field `run_mode`
Replace `run_mode` doc with ``/// Player walk/run state; written only by `WorldEntity::set_run_mode`.``; add at top of `impl WorldEntity`:
```rust
    /// Server `KNpc` flag `0x100` = `bRunMode` (`C2S 0x24` cmd 3/4, `S2C 0x23 +0x3d` bit `0x0004`).
    pub const ENTITY_FLAG_RUN_MODE: u32 = 0x100;

    /// Single writer for run mode: keeps `run_mode`, the raw flag mirror, and active `Walk`/`Run` doing in step.
    pub fn set_run_mode(&mut self, running: bool) {
        self.run_mode = running;
        if running { self.entity_flags |= Self::ENTITY_FLAG_RUN_MODE; } else { self.entity_flags &= !Self::ENTITY_FLAG_RUN_MODE; }
        if matches!(self.doing, NpcDoing::Walk | NpcDoing::Run) {
            self.doing = if running { NpcDoing::Run } else { NpcDoing::Walk };
        }
    }
```

### Step 3 — `crates/jx2-world/src/sync.rs`, symbols `apply_player_state_flags`, `on_npc_secondary_sync`, `on_npc_pos_min_sync`
1. In `apply_player_state_flags` replace `set_flag(&mut entity.entity_flags, 0x100, flags & 0x0004 != 0);` with `entity.set_run_mode(flags & 0x0004 != 0);`.
2. In `on_npc_secondary_sync` keep the `local_player && flag == 0` gate; add before the final `_ =>` arm, and change that arm's comment to ``// TODO(FEAT-11-05H): cmd_state 1, 2, 7, 8, 0x0a..=0x14 stay unmapped (docs/evidence/live-protocol-and-movement-audit.md U-22-34-3).``:
```rust
            // z_unpacked.exe 0x0049d6bb/0x0049d725 set/clear flag 0x100; 0x0049d78f/0x0049d7a4 mount/dismount.
            3 | 4 => {
                if let Some(entity) = world.get_mut(key) { entity.set_run_mode(p.cmd_state == 3); }
                self.stats.updated += 1;
            }
            5 | 6 => {
                if let Some(entity) = world.get_mut(key) { set_flag(&mut entity.entity_flags, 0x2, p.cmd_state == 5); }
                self.stats.updated += 1;
            }
```
3. In `on_npc_pos_min_sync`, inside `if snap {`, right after the `if let Err(error) = world.set_entity_mps_pos(...) { ... }` block insert:
```rust
            // Authoritative snap: drop the predicted path (docs/evidence/live-protocol-and-movement-audit.md M-4).
            if is_local { world.halt_walk_run(key); }
```
### Step 4 — `crates/jx2-world/src/world.rs`, symbol `reset_entity_to_stand` (private)
Add directly after it:
```rust
    /// Stops an active `Walk`/`Run` and clears its target; other `doing` states are untouched.
    pub fn halt_walk_run(&mut self, key: EntityKey) {
        if matches!(self.entities.get(key).map(|e| e.doing), Some(NpcDoing::Walk | NpcDoing::Run)) {
            self.reset_entity_to_stand(key);
        }
    }
```
Run: `cargo check -p jx2-world` — Expect: compiles.

### Step 5 — `crates/jx2-app/src/game_session.rs`, symbols `toggle_run_mode`, `set_run_mode`, `sync_doing_with_run_mode`
Add `C2sNpcImmedCommandSync` and `NpcCommandKind` to the `use jx2_protocol::{ ... }` list. Below `NPC_FLAG_TEAM_FLAG_0X40` add (Run/Walk only; TASK-22-34C adds the other ids):
```rust
/// `C2S 0x24` sub-commands (server `0x005ab1b0` dispatch); these are not `NpcCommandKind` movement ids.
const IMMED_CMD_RUN: u8 = 3;
const IMMED_CMD_WALK: u8 = 4;
```
Replace the bodies of `toggle_run_mode` and `set_run_mode`, add `queue_run_mode_command`, and delete `fn sync_doing_with_run_mode` (now inside `set_run_mode` of Step 2):
```rust
    /// Toggles walk/run, updates active `Walk`/`Run` doing, and queues `C2S 0x24` Run/Walk.
    pub fn toggle_run_mode(&mut self) -> Option<bool> {
        let key = self.sim.world.local_player?;
        let running = !self.sim.world.get(key)?.run_mode;
        self.sim.world.get_mut(key)?.set_run_mode(running);
        self.queue_run_mode_command(running);
        Some(running)
    }

    /// Sets walk/run locally without a wire command; returns `false` when no local player is bound.
    pub fn set_run_mode(&mut self, running: bool) -> bool {
        let Some(player) = self.sim.world.local_player.and_then(|key| self.sim.world.get_mut(key)) else { return false };
        player.set_run_mode(running);
        true
    }
    fn queue_run_mode_command(&mut self, running: bool) {
        let Some(npc_id) = self.local_player_dw_id() else { return };
        let cmd = if running { IMMED_CMD_RUN } else { IMMED_CMD_WALK };
        self.outbound_packets.push(ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
            npc_id, cmd_kind: NpcCommandKind::from(cmd), param_x: 0, param_y: 0, param_z: 0,
        }));
    }
```
`host.rs` (`SwitchTarget::Run` arm calling `toggle_run_mode`) needs no edit: the host outbound drain forwards the queue.
Run: `cargo check -p jx2-app -p jx2-screens` — Expect: compiles.

### Step 6 — `crates/jx2-world/tests/position_reconciliation_tests.rs` (435 lines, existing subject file)
Add `NpcCommand` to the `jx2_world` import and helper `fn player_sync_with_flags(id: u32, state_flags: u16) -> ServerPacket` copied from `player_sync` in `network_sync_tests.rs` (`~lines 169-214`) with `map_x: 512`, `map_y: 1024`, `name: "Runner".to_string()`. Add (reuse `test_world`, `pos_min_packet`, `WorldSyncHandler`):
- `player_sync_state_flags_0006_sets_run_mode`: flags `0x0006` → local `run_mode`, `entity_flags & 0x100 != 0`; then `ServerPacket::NpcSecondarySync(S2cNpcSecondarySync { id: 1001, cmd_state: 4, param1: 0, param2: 0, param3: 0, flag: 1 })` → both cleared; `cmd_state: 3` → set; `5` → `entity_flags & 0x2 != 0`; `6` → `0`.
- `local_hard_snap_halts_walk_and_clears_target`: spawn local as in `local_pos_min_emits_smooth_drift_or_hard_snap_by_legacy_threshold`, `world.send_command(local_key, NpcCommand::Walk { target_mps_x: start_mps.0 + 300, target_mps_y: start_mps.1 })`, then `pos_min_packet(local_id, start_mps.0 + 450, start_mps.1, false)` → `doing == NpcDoing::Stand`, `target_mps == None`.
- `local_smooth_drift_keeps_walk_target`: same setup, delta `120` → `doing == NpcDoing::Walk`, `target_mps.is_some()`.

Run: `cargo test -p jx2-world --test position_reconciliation_tests` — Expect: all pass.

### Step 7 — `crates/jx2-app/tests/movement_e2e_tests.rs` (506 lines) and `crates/jx2-app/tests/click_to_move_tests.rs`
In `movement_e2e_tests.rs` rename `local_player_sync_packet` to `local_player_sync_packet_with_flags(player_id, mps, state_flags: u16)` (pass `state_flags` through) and wrap `local_player_sync_packet(player_id, mps)` with `0x0001`. Add:
- `spawn_with_state_flags_0006_is_running`: feed `sync_world_packet` then `0x0006` player sync via `feed_network_frame(&encode_s2c(..))`; assert local `run_mode`.
- `toggle_run_mode_queues_exact_c2s_0x24_run_then_walk`: `setup_session`, `toggle_run_mode() == Some(true)`; drain 1 packet; `encode_c2s` is 18 B (`[0] == 0x24`, `[1..5] == LOCAL_PLAYER_ID.to_le_bytes()`, `[5] == 3`, `[6..18]` zero); second toggle gives `[5] == 4`.
- `local_hard_snap_stops_click_walk`: `setup_session`, `obstacle_grid = Some(open_active_grid())`, `request_click_move` to `ACTIVE_MPS.0 + 96` (`Walk`), feed `pos_min_packet(LOCAL_PLAYER_ID, ACTIVE_MPS.0 + 450, ACTIVE_MPS.1, false)` → `NpcDoing::Stand`, `target_mps == None` (import `NpcDoing`).

In `click_to_move_tests.rs` (`walk_run_toggle_updates_active_doing_and_next_packet`), after `toggle_run_mode()` assert `session.drain_outbound_packets().len() == 1` so `packets.len() == 1` counts only MoveTo.
Run: `cargo test -p jx2-app --test movement_e2e_tests --test click_to_move_tests` — Expect: all pass.

## Do NOT touch
- `host.rs` outbound drain (TASK-22-34B); Sit/Mount/PK wiring and other `IMMED_CMD_*` ids (TASK-22-34C).
- Speed constants, `player_setting.ini`, `walk_speed`/`run_speed` (U-22-34-2); `S2C 0x27` `cmd_state` 1, 2, 7+.

## Done when
- [x] `S2C 0x23` (`state_flags 0x0006`) sets `run_mode == true`; `toggle_run_mode` queues `24 <dw_id> 03 00..` then `24 <dw_id> 04 00..` (18 B each).
- [x] `toggle_run_mode_queues_exact_c2s_0x24_run_then_walk` passes (caller: `host.rs SwitchToggle -> toggle_run_mode -> queue_run_mode_command`); `local_hard_snap_halts_walk_and_clears_target` and `local_smooth_drift_keeps_walk_target` pass (caller: `WorldSyncHandler::handle_packet -> on_npc_pos_min_sync -> halt_walk_run`).
- [x] Scoped tests pass: `cargo test -p jx2-world --lib --test position_reconciliation_tests --test network_sync_tests`; `cargo test -p jx2-app --lib --test movement_e2e_tests --test click_to_move_tests --test cross_map_nav_session_tests --test npc_dialog_session_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world --lib --test position_reconciliation_tests -- -D warnings`; `cargo clippy -p jx2-app --lib --test movement_e2e_tests --test click_to_move_tests -- -D warnings`; `cargo fmt -p jx2-world -p jx2-app -- --check`
- [x] Sweep: `git grep -n "\.run_mode = " -- "crates/*/src"` hits only `entity.rs`; `git grep -n "sync_doing_with_run_mode" -- crates` has 0 hits.
- [x] Addendum appended; no write-only field (`entity_flags & 0x100` tested by `player_normal_sync_applies_state_flags`).

## Log (one line per work session, maximum 5)
- 2026-12-09: Appended U-22-34-2 addendum, unified `WorldEntity::set_run_mode`, wired `S2C 0x27` `cmd_state` 3|4 & 5|6, halted walk/run on local hard snap, queued `C2S 0x24` Run/Walk on `toggle_run_mode`, and added 6 tests; `review-7-2` approved.
