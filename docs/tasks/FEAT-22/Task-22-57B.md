# TASK-22-57B: Enforce cast FSM gate, immediate `DoAttack` cooldown, `C2S 0x23` ordering, and `AnkyloseTime`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3.5h
- **Depends on:** TASK-22-57A
- **Evidence:** [docs/evidence/right-click-cast-target-clamp-and-fsm-gates.md](../../evidence/right-click-cast-target-clamp-and-fsm-gates.md) — §3, §5 (`RC-3`)

## Goal
Block overlapping `Attack` commands while `Attack` or `Cast` is active (`0x004a0090..0x004a03c0`), call `send_command` before queuing `C2S 0x23`, record cooldown immediately on `DoAttack` entry (`0x004a3b73`, `action_offset = total_frames`), and derive `total_frames` from `BurstTime + AnkyloseTime`.

## STOP — report back, do not improvise, if:
- Any test outside `combat_cast_fsm_tests.rs` or `combat_cast_stages_tests.rs` fails because `Attack` no longer self-interrupts `Attack`/`Cast` or because `request_cast` uses `ankylose_time`.
- `combat_cast_stages_tests.rs` requires a non-local remote test change beyond local `total_frames` / `Doing` assertions.

## Pre-flight
1. `git status` clean; on branch `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TASK-22-57A` is Completed and `SkillCombatRow::ankylose_time` exists.

## Steps
### Step 1 — `crates/jx2-world/src/fsm.rs`, `can_change_doing`
Before the `Hurt | Knockdown` guard, block `NpcCommand::Attack` while `Attack` or `Cast` is active (`0x004a0090..0x004a03c0`):
```rust
    // Local/active Attack (m_Doing == 7) or Cast (m_Doing == 8) cannot be interrupted by a new Attack (`0x004a0090..0x004a03c0`).
    if matches!(current_doing, NpcDoing::Attack | NpcDoing::Cast)
        && cur_frame < total_frames.max(1)
        && matches!(cmd, NpcCommand::Attack { .. })
    {
        return false;
    }
```
Run: `cargo test -p jx2-world --lib --test combat_cast_fsm_tests`
Expect: all tests pass.

### Step 2 — `crates/jx2-app/src/game_session.rs`, `request_cast`
Reorder `request_cast` so `send_command` gates packet emission, compute `total_frames = release_frame.saturating_add(ankylose)`, and record cooldown immediately on `DoAttack` entry (`0x004a3b73`):
```rust
let release_frame = combat_row.map_or(17, |r| r.burst_time).max(1) as u32;
let ankylose_frames = combat_row.map_or(0, |r| r.ankylose_time).max(0) as u32;
let total_frames = release_frame.saturating_add(ankylose_frames);
let cooldown_delay_ticks =
    self.resolve_skill_cast_interval(admitted.skill_id, admitted.skill_level);
// Run send_command BEFORE pushing C2S 0x23 (`0x004a086a`).
let Some(local_key) = self.sim.world.local_player else {
    return CastDecision::Rejected(CastRejection::ActorUnavailable);
};
// ... resolve (target_x, target_y) from wire_target ...
if !matches!(
    self.sim.world.send_command(
        local_key,
        NpcCommand::Attack { target_x, target_y, frames: Some(u16::try_from(total_frames).unwrap_or(u16::MAX)) },
    ),
    Ok(true)
) {
    return CastDecision::Rejected(CastRejection::ActorUnavailable);
}
// Attach ActiveCastState and record cooldown immediately with action_offset = total_frames (`0x004a3b73`).
let timing_adjust = self.sim.world.local_skills.timing_adjust(admitted.skill_id) as i32;
self.sim.world.cooldowns.record_cooldown(
    admitted.skill_id,
    self.sim.loop_rate,
    total_frames,
    cooldown_delay_ticks,
    0,
    timing_adjust,
);
self.outbound_packets.push(ClientPacket::NpcCommandSync(pkt));
```
Keep `world.rs:1855-1864` `DoCast` release refresh (`action_offset = 0`, `0x004a3e96`) intact.

Run: `cargo test -p jx2-app --lib`
Expect: lib tests pass.

### Step 3 — `crates/jx2-world/tests/combat_cast_fsm_tests.rs` & `crates/jx2-app/tests/combat_cast_stages_tests.rs`
1. In `combat_cast_fsm_tests.rs`, add test verifying `NpcCommand::Attack` while `NpcDoing::Attack` or `NpcDoing::Cast` returns `Ok(false)` and leaves `cur_frame` intact.
2. In `combat_cast_stages_tests.rs`, update local assertions at `~lines 252, 533-550` from `release_frame + 4` to `release_frame + ankylose_time`, and add tests verifying: (a) second `request_cast` during `Attack` windup or `Hurt` returns `Rejected(ActorUnavailable)` and queues `0` `C2S 0x23` packets, (b) `cooldowns.remaining_ticks` is non-zero immediately after `request_cast`, and (c) `ID = 107` (`BurstTime = 18, AnkyloseTime = 0`) sets `total_frames = 18`.

Run: `cargo test -p jx2-app --test combat_cast_stages_tests --test combat_session_tests`
Expect: all tests pass.

## Do NOT touch
- `crates/jx2-world/src/world.rs` `DoCast` release `action_offset = 0` (`TASK-22-55A`), `PendingChaseAttack` (`TASK-22-57C`), `chat.rs` (`TASK-22-57D`).

## Done when
- [x] `can_change_doing` blocks `Attack` during active `Attack`/`Cast`; `request_cast` runs `send_command` before `outbound_packets.push`, records cooldown immediately with `action_offset = total_frames`, and uses `BurstTime + AnkyloseTime`
- [x] Tests in `combat_cast_fsm_tests.rs` and `combat_cast_stages_tests.rs` pass (caller: `GameSession::request_cast -> WorldState::send_command -> can_change_doing`)
- [x] Scoped tests pass: `cargo test -p jx2-world --lib --test combat_cast_fsm_tests`, `cargo test -p jx2-app --lib --test combat_cast_stages_tests --test combat_session_tests`, `cargo test -p jx2-screens --test skill_cooldown_sweep_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world --lib --test combat_cast_fsm_tests -- -D warnings`, `cargo clippy -p jx2-app --lib --test combat_cast_stages_tests -- -D warnings`, `cargo fmt -p jx2-world -p jx2-app -- --check`
- [x] Sweep: `release_frame + 4` in `crates/jx2-app/src/` returns 0 hits
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-10: Enforced local-only `Attack`-during-`Attack` and global `Cast` FSM gate (`0x004a0090..0x004a03c0`), `send_command` before `C2S 0x23`, immediate `DoAttack` cooldown, and `BurstTime + AnkyloseTime` with updated sibling tests; `Neon - High` re-review approved.
