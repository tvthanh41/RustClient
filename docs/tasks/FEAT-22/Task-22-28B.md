# TASK-22-28B: Attach normal NPC weapons (`插槽1/2`, `武器名称1/2`) and mounted NPCs (`坐骑` + `马上动作名`) in `NpcResRegistry` and `WorldRenderBridge`

- **Status:** `[ ]` Planned
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — NPC Render Pipeline)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 2.0h — stop and re-plan before exceeding 3.0h
- **Depends on:** `TASK-22-24B`, `TASK-22-28A` (both must be Completed)
- **Evidence:** [docs/evidence/npc-actions-weapons-mounts-audit.md](../../evidence/npc-actions-weapons-mounts-audit.md) — §2.4 (`z_unpacked.exe 0x005f04f1..0x005f0670`, 1,567 armed NPCs & 4 mounted NPCs)

## Goal
Parse the `坐骑` column on `NormalNpcEntry` and wire `slot1/weapon1`, `slot2/weapon2`, and `mount` models into `WorldRenderBridge` so the 1,567 armed NPCs hold their weapons on their body sockets and the 4 mounted NPCs (`杨乐心`, `杨铠`, etc.) render mounted using `马上动作名` clips.

## STOP — report back, do not improvise, if:
- Weapon mesh/mtl paths referenced by `武器名称1`/`武器名称2` in `普通npc资源.txt` require a separate lookup table beyond `普通npc资源信息.txt` / `\settings\npcres\武器*.txt` — inspect `z_unpacked.exe 0x005f0670` and 3 sample rows of `普通npc资源.txt` before wiring weapon lookup.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-render/src/npcres.rs` (`NormalNpcEntry` `~line 971-1046`, `resolve_normal_npc`) and `crates/jx2-world/src/{visual_resources.rs, render_bridge.rs}` (`~line 375-398, 539-550`).

## Steps
### Step 1 — `crates/jx2-render/src/npcres.rs`, parse `坐骑` & expose weapon/mount attachment descriptors for normal NPCs
1. Parse the `坐骑` column into `pub mount: Option<String>` on `NormalNpcEntry` (`npcres.rs:1039-1046`).
2. Extend the normal-NPC resolution descriptor to include:
   - `mounted: bool` (true when `mount` is non-empty, selecting `mounted_basic_actions` from `TASK-22-28A` for the rider's `.ani` clip name),
   - resolved mount mesh/mtl/ani paths (when `mount` resolves via `NpcResRegistry`),
   - up to 2 weapon attachment descriptors `(socket_name, mesh_path, mtl_path)` from `(slot1, weapon1)` and `(slot2, weapon2)`.

Run: `cargo test -p jx2-render --lib --test npcres_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-world/src/{visual_resources.rs, render_bridge.rs}`, attach NPC weapons to sockets and enqueue NPC mounts
1. In `visual_resources.rs` & `render_bridge.rs`: when loading a normal NPC visual, also load any non-empty weapon attachments (`slot1/weapon1`, `slot2/weapon2`) and mount model (`坐骑`); gracefully skip a missing weapon/mount asset with `tracing::debug!` without failing the base NPC body.
2. When enqueueing the NPC into `SceneQueue`, evaluate each attached weapon's world transform via `body.get_socket_world_matrix(socket_name)` and enqueue the mount + rider + weapons cleanly (reusing the same socket-attachment pattern as `CharacterModel`).
3. Add unit tests in `crates/jx2-render/tests/npcres_tests.rs` and `crates/jx2-world/tests/render_bridge_tests.rs` verifying:
   - `NormalNpcEntry` parses `坐骑`, `插槽1`/`武器名称1`, `插槽2`/`武器名称2`.
   - An armed normal NPC enqueues its weapon mesh at the socket transform; a mounted NPC uses `马上动作名` (`骑马空手站立`) and enqueues both mount and rider.

Run: `cargo test -p jx2-world --lib --test render_bridge_tests --test render_bridge_cache_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `.3e` trap/portal effects (`U-22-1`) or remote-player `S2C 0x24` `figure`/`sex` (`U-22-2`)

## Done when
- [ ] `NormalNpcEntry` parses `坐骑` and resolves `slot1/weapon1`, `slot2/weapon2`, and mount paths
- [ ] `WorldRenderBridge` attaches and enqueues normal NPC weapons on sockets and mounts with `马上动作名` clips
- [ ] Scoped tests pass: `cargo test -p jx2-render --lib --test npcres_tests`; `cargo test -p jx2-world --lib --test render_bridge_tests --test render_bridge_cache_tests`
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-render -p jx2-world --lib --test npcres_tests --test render_bridge_tests -- -D warnings`; `cargo fmt -p jx2-render -p jx2-world -- --check`
- [ ] No field/state is written but never read

## Log (one line per work session, maximum 5)
