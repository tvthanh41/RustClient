# TASK-22-28A: Fix `NpcResRegistry::parse_basic_actions` headers and add deterministic `.ani` clip fallback so `UnknownClip` never deletes NPC visuals

- **Status:** `[ ]` Planned
- **Severity:** `CRITICAL`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — NPC Render Pipeline)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-27` (must be Completed)
- **Evidence:** [docs/evidence/npc-actions-weapons-mounts-audit.md](../../evidence/npc-actions-weapons-mounts-audit.md) — §2.2 (`基本动作表.txt`, 790-`.ani` clip coverage audit)

## Goal
Parse the real `基本动作表.txt` columns (`基础动作`, `马下动作名`, `马上动作名`) so normal NPCs animate Walk/Run/Attack/Hurt/Death instead of leaving `basic_actions` empty, and add deterministic `.ani` clip fallback so missing clips (`行走01`/`行走02`/`站立01`) gracefully fall back instead of deleting the NPC from the 3D scene.

## STOP — report back, do not improvise, if:
- Any test in `crates/jx2-render/tests/npcres_tests.rs` or `crates/jx2-world/tests/render_bridge_tests.rs` strictly expects `UnknownClip` to fail for an empty `.ani` (keep `Err(UnknownClip)` only when an `.ani` has zero clips!).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-render/src/npcres.rs` (`parse_basic_actions` `~line 1081-1097`, action lookup `~line 429`), `crates/jx2-world/src/visual_resources.rs` (`assemble_validated_model` `~line 615-623`), and `crates/jx2-world/src/render_bridge.rs` (`reconcile_active_entities` `~line 409-435`).

## Steps
### Step 1 — `crates/jx2-render/src/npcres.rs`, fix `parse_basic_actions` headers & store mounted action names
1. In `parse_basic_actions`: look up `"基础动作"` (fallback `"Doing"` for synthetic unit tests), `"马下动作名"` (fallback `"动画名"`), and optional `"马上动作名"` (for mounted NPCs in `TASK-22-28B`).
2. Verify all 15 rows of `基本动作表.txt` (`普通站立 -> 站立01`, `行走 -> 行走01`, `奔跑 -> 行走02`, `被击 -> 被击01`, `击倒/死亡 -> 被击03`, `攻击1 -> 攻击00`, `攻击2/暴击 -> 攻击01`, `爬起 -> 爬起01`, etc.) populate `basic_actions` and `mounted_basic_actions`.

Run: `cargo test -p jx2-render --lib --test npcres_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-world/src/{visual_resources.rs, render_bridge.rs}`, add deterministic clip fallback instead of deleting NPCs
1. Implement `resolve_available_clip(anim_set: &AnimationSetFile, requested: &str, mounted: bool) -> Option<&str>` returning:
   - `requested` if present in `anim_set`,
   - else deterministic fallback chain: `行走02 -> 行走01 -> 站立01 -> 站立02 -> 待机 -> Animation01` (or mounted prefix `骑马空手奔跑 -> 骑马空手行走 -> 骑马空手站立` when `mounted`),
   - else the first clip name in `anim_set` (returning `None` only when `anim_set` contains zero clips).
2. Use `resolve_available_clip` in `assemble_validated_model` (`visual_resources.rs:615-623`) and clip-switch updates in `reconcile_active_entities` (`render_bridge.rs:409-435`) so an NPC with only `站立01`/`站立02` (such as `001b.Ani`, `029a.Ani`, `029b.Ani`) or `待机` (`木质栅栏`/`果树`) stays rendered instead of calling `self.visuals.remove(&key)`.
3. Add regression tests in `crates/jx2-render/tests/npcres_tests.rs` and `crates/jx2-world/tests/render_bridge_tests.rs` verifying real `基本动作表.txt` headers and missing-clip fallback (`Run -> Walk -> 站立01`, and `站立01` absent -> `待机` / first clip).

Run: `cargo test -p jx2-world --lib --test render_bridge_tests --test render_bridge_cache_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- NPC weapon attachments & mount mesh loading (owned by `TASK-22-28B`)
- `npcs.txt` 32-bit hash lookup (completed in `TASK-22-27`)

## Done when
- [ ] `parse_basic_actions` parses `基础动作`/`马下动作名`/`马上动作名` (retaining `Doing`/`动画名` fallback for synthetic tests)
- [ ] Missing clips fall back deterministically (`行走02 -> 行走01 -> 站立01 -> 站立02 -> 待机 -> first clip`) and never delete an active NPC visual
- [ ] Scoped tests pass: `cargo test -p jx2-render --lib --test npcres_tests`; `cargo test -p jx2-world --lib --test render_bridge_tests --test render_bridge_cache_tests`
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-render -p jx2-world --lib --test npcres_tests --test render_bridge_tests -- -D warnings`; `cargo fmt -p jx2-render -p jx2-world -- --check`
- [ ] No field/state is written but never read

## Log (one line per work session, maximum 5)
