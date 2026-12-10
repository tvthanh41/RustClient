# TASK-22-52A: Add `LogicalAction::is_looping` and non-looping/`snap_to_end` playback controls to `Model3D` and `PaperdollCharacter`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, monster/player death animation looping remediation)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** TASK-22-51C (must be Completed)
- **Evidence:** [docs/evidence/npc-animation-loop-and-playback.md](../../evidence/npc-animation-loop-and-playback.md) — §1, §2, §3

## Goal
Define the canonical `LogicalAction::is_looping` policy matching `KNpc::Paint` (`0x004a0e00..0x004a23a3`) and add safe `set_looping` / `snap_to_end` and non-looping clamp controls on `Model3D` and `PaperdollCharacter`.

## STOP — report back, do not improvise, if:
- `Model3D` or `PaperdollCharacter` in `crates/jx2-render/src/model.rs` no longer holds `is_looping` / `is_finished` / `elapsed_ms`.
- Any existing `jx2-render` test requires `Death`/`Hurt`/`Attack1` to report `is_looping() == true`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Verify `LogicalAction` in `crates/jx2-render/src/npcres.rs` has 15 variants (`FightStand..=CritAttack`).

## Steps
### Step 1 — `crates/jx2-render/src/npcres.rs`, symbol `LogicalAction::is_looping` *(new)*
Add `is_looping` on `LogicalAction` (indices `0..=4` loop; `5..=14` play once):

```rust
    /// Returns `true` for looping stances/locomotion (`0..=4`) and `false` for one-shot actions (`5..=14`).
    /// See `docs/evidence/npc-animation-loop-and-playback.md` (`KNpc::Paint` `0x004a0e6b..0x004a23a3`).
    #[must_use]
    pub const fn is_looping(self) -> bool {
        matches!(
            self,
            Self::FightStand
                | Self::GuardStand
                | Self::NormalStand
                | Self::Walk
                | Self::Run
        )
    }
```

### Step 2 — `crates/jx2-render/src/model.rs`, symbols `Model3D::set_looping`, `Model3D::snap_to_end`, `PaperdollCharacter::set_looping`, `PaperdollCharacter::snap_to_end`, `PaperdollCharacter::update`
- Add `Model3D::set_looping(&mut self, looping: bool)`: set `self.is_looping = looping`; when `looping`, reset `self.is_finished = false` so transitioning from a completed one-shot fallback clip back to `Stand` does not stay frozen.
- Add `Model3D::snap_to_end(&mut self)`: set `self.is_looping = false`, clamp `self.elapsed_ms = total_duration_ms()` (when finite and `> 0.0`), and set `self.is_finished = true` (`0x004a153d..0x004a155c` `Corpse`).
- Add `PaperdollCharacter::set_looping(&mut self, looping: bool)` and `PaperdollCharacter::snap_to_end(&mut self)` propagating across `head`, `body`, `leg`, and `mount` (setting `self.elapsed_ms` to `current_clip_duration_ms()` on snap).
- In `PaperdollCharacter::update`: when `!self.is_looping`, clamp `self.elapsed_ms` to `current_clip_duration_ms()` (when finite and `> 0.0`), and call `part.set_looping(self.is_looping)` inside the `head/body/leg` sync loop so toggling back to `true` clears `part.is_finished`.

### Step 3 — `crates/jx2-render/tests/npcres_tests.rs` & `crates/jx2-render/tests/model_tests.rs`
Add tests verifying:
- `LogicalAction::is_looping` returns `true` for `0..=4` and `false` for `5..=14`.
- Non-looping `Model3D` finishes once (`is_finished == true`, `elapsed_ms == total_dur`, pose pinned at `num_frames - 1` over further `update` ticks); calling `set_looping(true)` clears `is_finished` and resumes advancing.
- `PaperdollCharacter` non-looping clamps `elapsed_ms` and `snap_to_end()` holds the final frame immediately across `head`/`body`/`leg`/`mount`.

Run: `cargo test -p jx2-render --lib --test model_tests --test npcres_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/role_preview.rs` (character-select idle preview intentionally sets `is_looping = true`).
- `crates/jx2-world/**` (wired in `TASK-22-52B`).

## Done when
- [x] `LogicalAction::is_looping` partitions all 15 variants (`0..=4` `true`, `5..=14` `false`).
- [x] `Model3D` and `PaperdollCharacter` expose `set_looping` and `snap_to_end`, and non-looping playback clamps without sticky `is_finished` freezes.
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test model_tests --test npcres_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --lib --test model_tests --test npcres_tests -- -D warnings` and `cargo fmt -p jx2-render -- --check`.
- [x] No unread field/state added.

## Log (one line per work session, maximum 5)
- 2026-12-10: Implemented `LogicalAction::is_looping`, `Model3D`/`PaperdollCharacter` `set_looping`/`snap_to_end`, and non-looping clamp; scoped `jx2-render` tests/clippy/fmt clean and Neon review approved.
