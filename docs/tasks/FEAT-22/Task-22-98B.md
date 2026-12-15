# TASK-22-98B: Implement Left-Click Continuous Auto-Attack & Shift+Right-Click `m_bContinueAttack` Parity

- **Status:** `[x]` Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Priority:** `HIGH`
- **Complexity:** `[Complexity: Medium]` (`Neon - Medium`)
- **Feature:** FEAT-22 — Live Client Playability & Legacy Parity Remediation
- **Depends on:** [TASK-22-98A](Task-22-98A.md)
- **Evidence:** [`docs/evidence/left-click-auto-attack-and-burst-time-gate.md`](../../evidence/left-click-auto-attack-and-burst-time-gate.md) (§1, §2)

## Context & Problem Statement

In the legacy JX2 client (`z_unpacked.exe`), clicking a hostile target with the left-click skill assigned automatically keeps attacking that target (and re-chasing if the target moves out of range) at intervals governed by animation speed and skill cooldown until the target dies or the player issues a non-attack command (e.g. clicking ground to move). Right-clicking performs a single attack unless `Shift` (`VK_SHIFT`) is held.

In the Rust client (`crates/jx2-app/src/game_session.rs`), `PendingChaseAttack` is only populated on `CastRejection::OutOfRange` and is unconditionally cleared (`self.pending_chase_attack = None`) on every `CastDecision::Admitted` (`cast_targeted_or_chase:7062`, `check_pending_chase_attack:7121`, `request_cast:7516`). As a result, a single left-click executes only one attack and stops.

## Scope & Files to Modify

- `crates/jx2-app/src/game_session.rs` (`PendingChaseAttack`, `handle_combat_action`, `cast_targeted_or_chase`, `check_pending_chase_attack`, `request_cast`, and non-attack cancellation paths)
- `crates/jx2-screens/src/host.rs` (propagate left-click vs right-click + `Shift` modifier intent into combat action dispatch, if not already distinguished)
- `crates/jx2-app/tests/combat_input_routing_tests.rs` (unit/integration tests for continuous left-click auto-attack, Shift+right-click, and cancellation boundaries)

## Concrete Implementation Contract

### 1. Carry `continue_attack` intent (`m_bContinueAttack`, `KNpc+0x34cc`)
Match `KNpc::SetActiveSkill` (`0x004a7f48..0x004a7f8f`):
- **Left-click on hostile target:** `continue_attack = true` unconditionally.
- **Right-click on hostile target:** `continue_attack = shift_held` (`true` only while Shift is held, `false` otherwise).
- Extend `PendingChaseAttack` with `continue_attack: bool` to record `(skill_id, target_dw_id, continue_attack)`.

### 2. Retain target lock across admitted casts when `continue_attack == true`
Match `KNpc::DoAttack` (`0x004a35f6..0x004a3624`) and the per-tick auto-attack loop (`0x0058fcfe..0x0058ffdb`):
- In `cast_targeted_or_chase`:
  - On `CastDecision::Admitted(_)`: if `continue_attack` is `true`, **retain** `self.pending_chase_attack = Some(PendingChaseAttack { skill_id, target_dw_id, continue_attack: true, .. })` instead of clearing it to `None`. If `continue_attack` is `false`, clear `self.pending_chase_attack = None`.
  - On `CastDecision::Rejected(CastRejection::OutOfRange { .. })`: store `PendingChaseAttack { skill_id, target_dw_id, continue_attack, .. }` and initiate chase movement as before.
  - On `CastDecision::Rejected(CastRejection::OnCooldown { .. })` when `continue_attack` is `true`: retain `PendingChaseAttack` so the next tick retries once cooldown expires instead of dropping the lock.
- In `request_cast` (`7516`): do **not** unconditionally wipe `self.pending_chase_attack = None` when the cast is driven by an active `continue_attack` target lock (only clear when a non-continuing or ground-targeted cast replaces it).
- In `check_pending_chase_attack`:
  - When `request_cast` returns `CastDecision::Admitted(_)`: if `chase.continue_attack` is `true`, keep `self.pending_chase_attack = Some(chase)`; otherwise clear to `None`.
  - When `request_cast` returns `CastDecision::Rejected(CastRejection::OnCooldown { .. })` or `CastDecision::Rejected(CastRejection::ActorUnavailable)` while local player is still in `NpcDoing::Attack | NpcDoing::Cast`: keep `self.pending_chase_attack = Some(chase)` and wait for the animation/cooldown to finish (do not cancel the lock or emit redundant packets).
  - When `request_cast` returns `CastDecision::Rejected(CastRejection::OutOfRange { .. })`: keep chasing the target (`max(40, (range * 2) / 3)`).

### 3. Preserve all legacy cancellation points
Match `KNpc::CanExecuteCommand` (`0x004a0648..0x004a066e`), ground-click (`0x0040c649`), target death (`0x0058fec9`), and `DoAttack` failure (`0x004a2f8b`):
- Clear `self.pending_chase_attack = None` on:
  - Target missing, despawned, dead (`NpcDoing::Death | NpcDoing::Corpse`), or no longer hostile.
  - Local player death or map transition.
  - Any non-attack voluntary command (ground click Walk/Run, Sit, Jump/Leap, Pickup, Talk/Interact, AutoMove).
  - Hard cast rejections (`InsufficientMana`, `InsufficientLife`, `InsufficientStamina`, `ForbiddenInCity`, `ForbiddenOnHorse`, `RequiresWarhorse`, `WeaponMismatch`, `WeaponBroken`, `SkillNotLearned`, `TargetInvalid`, `TargetDead`).

## Required Tests (Allowed + Blocked / Boundary Paths)

In `crates/jx2-app/tests/combat_input_routing_tests.rs`:
1. **Left-click continuous auto-attack (in range):** Single left-click on a live hostile NPC emits attack #1 immediately; stepping ticks through the full `total_frames + cooldown` interval emits attack #2 automatically with **zero** extra clicks and **zero** early packets during the interval.
2. **Left-click chase + continue:** Left-clicking an out-of-range hostile NPC chases into range, executes attack #1, then continues with attack #2 once cooldown/animation expires (and resumes chasing if the target moves out of range again).
3. **Right-click single-shot vs Shift+right-click:** Right-click without Shift executes exactly 1 attack and clears the target lock; right-click with Shift held retains `continue_attack` and auto-repeats.
4. **Cancellation boundaries:** Ground movement click, target death (`NpcDoing::Death`), and `InsufficientMana` each clear the auto-attack lock and emit zero further attack packets on subsequent ticks.

## Out of Scope / STOP Conditions

- **Do NOT** change server-side combat pacing or modify `BurstTime` resolution (`TASK-22-98A`).
- **Do NOT** send `C2sNpcCommandSync::attack` packets while `NpcDoing::Attack`/`NpcDoing::Cast` or cooldown is active — every auto-repeat MUST pass through `request_cast` gating.
- **STOP** and ask if `ScreenHost` (`crates/jx2-screens/src/host.rs`) routes left-click and right-click through a shared `CombatAction` variant that cannot be extended without breaking downstream screen tests.

## Done When

- `cargo test -p jx2-app --test combat_input_routing_tests` passes (0 failures).
- `cargo test -p jx2-app --test combat_cast_stages_tests` passes (0 failures).
- `cargo clippy -p jx2-app -p jx2-screens --tests -- -D warnings` passes cleanly.

## Log

- `2026-12-15`: Completed `TASK-22-98B` (`exec-2` `gemini-4-neon-medium`, `fix-2-1` `gemini-4-neon-high`, `review-2-2` `gemini-4-neon-high` APPROVED). Implemented left-click continuous auto-attack & Shift+right-click `m_bContinueAttack` parity across `jx2-screens` and `jx2-app`, preserving stagger/transient-block retention and voluntary cancellation boundaries; verified with `combat_input_routing_tests` (10/10), `viewport_right_and_zoom_tests` (11/11), and `jx2-ui` build check.
