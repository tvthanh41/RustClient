# TASK-22-36A: Keep the local skill-tree route in `WorldEntity.route`, separate from `camp`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — user issue #4, F5 shows one icon)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-34A (must be Completed)
- **Evidence:** [docs/evidence/f5-route-sync-and-chat-sysmsg.md](../../evidence/f5-route-sync-and-chat-sysmsg.md) — §1 (rows 1–5, "Rust defect chain")

## Goal
Add `route: u8` to `WorldEntity`, written only by `S2C 0x23 +0x0a` and `S2C 0x24 +0x42`, so `S2C 0x25` / `0x6d` (which rewrite `camp`) can no longer clobber the route. `local_equip_context().route` then drives F5 layout, skill membership, learn-skill, and equip checks with the real route.

## STOP — report back, do not improvise, if:
- A snippet below does not match the code at its anchor symbol.
- `SkillTable::branch_skill_ids(11)` is `None` or not 14 ids `[103..=113, 2328..=2330]` with `skill_metadata_vfs()` (Step 6) — skill-tree data is not loaded; record a `U-n`.
- `git grep -n -E "\.camp\b" -- crates` shows a reader not listed in the Audit table; classify it before editing.

## Pre-flight
1. `git status` clean; on the branch above.
2. `git grep -n "route: entity.camp" -- crates` returns 1 hit (`world.rs`, `local_equip_context`).

## Audit (Anti-Recurrence rule a) — every `camp` / `route` site in `crates/*/src`
| Site | Reads/writes | Decision |
| :-- | :-- | :-- |
| `sync.rs` `on_player_normal_sync` spawn literal, `apply_player_fields` (`0x23`) | writes `camp`, `current_camp` | keep; **add** `route = p.camp` |
| `sync.rs` `apply_npc_normal` (`0x24 +0x42`) | writes `camp`, `current_camp` | keep; **add** `route = p.camp` |
| `sync.rs` `on_npc_pos_min_sync` (`0x25`), `on_npc_min_sync` (`0x6d`) | writes `camp` only | unchanged — must never write `route` |
| `sync.rs` `spawn_provisional`, `world.rs` template spawn + `test_entity` | init `camp: 0` | add `route: 0` |
| `world.rs` `local_equip_context` | `route: entity.camp` | **switch to `entity.route`** |
| `world.rs` `apply_team_sync` (`owner_camp`, `route: 0`) | team owner context | unchanged (own `U-3` comment) |
| `relation.rs` ~432/537/544 (`target.camp`, `resolved_viewer.camp`) | relation logic | stays on `camp` |
| `game_session.rs` ~647 (`c.route`), ~1989 (`request_learn_skill`), `host.rs` `sync_legacy_f5_route_layout`, `skill_screen.rs` `is_skill_in_active_route` / `listed_skills` | via `local_equip_context().route` | no edit — fixed by the `world.rs` switch |
| `game_session.rs` ~2391 `slot.camp`/`slot.route`, `party.rs`, `team.rs` | team-slot wire values | unchanged |
| F3 route text | no `entity.camp` reader exists in `crates/` | nothing to change |

## Steps
### Step 1 — `crates/jx2-world/src/entity.rs`, struct `WorldEntity`
Replace the `pub camp: u8,` line (above `current_camp`) with:

```rust
    /// Relation camp, rewritten by `0x25` (`flags1 & 7`) and `0x6d` (`value3`); see docs/evidence/f5-route-sync-and-chat-sysmsg.md §1.
    pub camp: u8,
    /// Skill-tree route (`KNpc+0xaa`), written only by `0x23 +0x0a` and `0x24 +0x42`; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §1.
    pub route: u8,
```

### Step 2 — `crates/jx2-world/src/sync.rs`
- `on_player_normal_sync` literal: after `camp: p.camp,` add `route: p.camp,`.
- `spawn_provisional` literal: after `camp: 0,` add `route: 0,`.
- `apply_npc_normal`: after `entity.camp = p.camp;` add `entity.route = p.camp;`.
- `apply_player_fields`: after `entity.camp = p.camp;` add `entity.route = p.camp;`.
- Leave `entity.camp = (p.flags1 & 0x7) as u8;` and `entity.camp = p.flags.value3;` untouched.

### Step 3 — `crates/jx2-world/src/world.rs`
In the template-spawn literal (`camp: 0,` ~396) and the `#[cfg(test)] fn test_entity` literal (`camp: 1,` ~1922) add `route: 0,` right after `camp`. In `local_equip_context` replace `route: entity.camp,` with `route: entity.route,`.

### Step 4 — test literals (compile fix, behavior-neutral)
After the `camp:` line of the `WorldEntity { .. }` literal in each file add `route: 0,`: `crates/jx2-world/tests/combat_cast_fsm_tests.rs`, `damage_tag_sync_tests.rs`, `fsm_and_movement_tests.rs`, `movement_obstacle_tests.rs`, `relation_common/mod.rs` (`test_entity`), `world_overhead_color_tests.rs` (`base_entity`), `world_player_visual_tests.rs` (`player_entity`), `world_tick_guard_tests.rs` (`create_entity`), `world_visual_transform_tests.rs` (`synthetic_entity`). Do not touch `camp:` lines inside protocol-struct literals (`S2cPlayerNormalSync`, `S2cNpcNormalSync`).

Run: `cargo check -p jx2-world --tests`
Expect: compiles, 0 `E0063 missing field route`.

### Step 5 — NEW `crates/jx2-world/tests/route_vs_camp_sync_tests.rs`
Header: `use jx2_protocol::npc::{NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcMinSync, S2cNpcNormalSync, S2cNpcPosMinSync}; use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync}; use jx2_protocol::{ProtocolDispatcher, ServerPacket}; use jx2_world::{NpcTemplateTable, RegionCoord, WorldState, WorldSyncHandler};`. Copy verbatim from `stat_equip_sync_tests.rs`: `setup_world`, `deliver_encoded`, `player_sync_packet(player_id, route, sex, figure, level, stats, anti_addiction)` and `other_player_spawn_packet`, but give the latter a `route: u8` parameter written to `camp:`. Then:

```rust
const POS: PackedNpcPosition = PackedNpcPosition { mps_x: 128, mps_y: 128, life_percent: 100, dir: 0, flag_bit30: false };

#[test]
fn route_survives_0x25_and_0x6d_camp_overwrites() {
    let (mut world, mut sync) = setup_world();
    deliver_encoded(&mut world, &mut sync, player_sync_packet(1001, 11, RoleSex::Male, 1, 42, [0; 5], AntiAddictionState::default()), 1);
    let key = world.local_player.expect("local player");
    assert_eq!(world.local_equip_context().unwrap().route, 11);
    let pos = ServerPacket::NpcPosMinSync(S2cNpcPosMinSync { id: 1001, position: POS, flags1: 0x1010, flags2: 0 });
    deliver_encoded(&mut world, &mut sync, pos, 2);
    assert_eq!((world.get(key).unwrap().camp, world.local_equip_context().unwrap().route), (0, 11));
    let flags = NpcMinFlags { value3: 3, ..NpcMinFlags::default() };
    let min = ServerPacket::NpcMinSync(S2cNpcMinSync { id: 1001, life_percent: 100, dir: 0, flags });
    deliver_encoded(&mut world, &mut sync, min, 3);
    assert_eq!((world.get(key).unwrap().camp, world.local_equip_context().unwrap().route), (3, 11));
}

#[test]
fn npc_normal_sync_plus_0x42_sets_route() {
    let (mut world, mut sync) = setup_world();
    deliver_encoded(&mut world, &mut sync, other_player_spawn_packet(2002, 14), 1);
    let key = world.get_by_dw_id(2002).expect("spawned");
    assert_eq!(world.get(key).unwrap().route, 14);
}
```

Run: `cargo test -p jx2-world --test route_vs_camp_sync_tests`
Expect: 2 passed, 0 failed.

### Step 6 — `crates/jx2-screens/tests/skill_screen_tests.rs` (1214 lines, under the 1500 limit — extend)
Extend imports: `jx2_protocol::npc::{PackedNpcPosition, S2cNpcPosMinSync, S2cSyncWorld}` and add `SkillTable` to the `jx2_world::{..}` list. Append (reuses `skill_metadata_vfs`, `world_host`, `bind_local_player_with_route`, `feed_s2c`, `feed_learned_skill_raw`, `key_down`):

```rust
#[test]
fn f5_route_11_keeps_branch_after_0x25_and_shows_learned_levels() {
    let vfs = skill_metadata_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());
    bind_local_player_with_route(&mut host, 11);
    let pos = PackedNpcPosition { mps_x: 128, mps_y: 128, life_percent: 100, dir: 0, flag_bit30: false };
    feed_s2c(&mut host, &ServerPacket::NpcPosMinSync(S2cNpcPosMinSync { id: 1001, position: pos, flags1: 0x1010, flags2: 0 }));
    feed_learned_skill_raw(&mut host, 103, 4);
    let session = host.world_session_mut().expect("world session");
    assert_eq!(session.sim.world.local_equip_context().unwrap().route, 11);
    assert_eq!(SkillTable::branch_layout_hash(11), 0xf2ac_33c8);
    let ids = session.sim.world.skills.branch_skill_ids(11).expect("route 11 tree").to_vec();
    assert_eq!((ids.len(), ids[0], ids[10], ids[11], ids[13]), (14, 103, 113, 2328, 2330));
    let name = session.sim.world.skills.display_name(103).expect("skill 103 name").to_string();
    assert_eq!(host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics).opened, Some(F5_SKILLS_HASH));
    let draw = host.draw_list(10, &metrics);
    let expected = format!("{name} LV 4");
    assert!(draw.texts().any(|t| t.text.starts_with(&expected)), "row 0 must read {expected:?}");
}
```

Run: `cargo test -p jx2-screens --test skill_screen_tests f5_route`
Expect: 2 passed (existing `f5_route_sync_switches_branch_membership` + new), 0 failed.

## Do NOT touch
- `S2cPlayerNormalSync.camp` / `S2cNpcNormalSync.camp` wire field names in `crates/jx2-protocol` (rename would churn ~20 test files; out of scope).
- `relation.rs`, `team.rs`, `apply_team_sync` `route: 0`, party HUD route labels.
- F5 layout/label overflow (TASK-22-36B); `0x23 +0x0a` → `current_camp` mapping.

## Done when
- [x] After `0x23` route `11`, `0x25` `flags1=0x1010`, `0x6d` `value3=3`: `camp` is `0` then `3`, `local_equip_context().route` stays `11`.
- [x] Test `route_vs_camp_sync_tests::route_survives_0x25_and_0x6d_camp_overwrites` passes (production caller: `WorldSyncHandler::handle_packet -> on_npc_pos_min_sync / on_npc_min_sync -> WorldState::local_equip_context -> sync_legacy_f5_route_layout`).
- [x] Test `f5_route_11_keeps_branch_after_0x25_and_shows_learned_levels` passes (route 11 → hash `0xf2ac33c8`, 14 ids, level `4` row).
- [x] Scoped tests pass: `cargo test -p jx2-world --lib` and `--test route_vs_camp_sync_tests --test stat_equip_sync_tests --test network_sync_tests --test world_relation_custom_camp_tests`; `cargo test -p jx2-screens --test skill_screen_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world --lib --test route_vs_camp_sync_tests -- -D warnings`; `cargo clippy -p jx2-screens --test skill_screen_tests -- -D warnings`; `cargo fmt -p jx2-world -p jx2-screens -- --check`.
- [x] Sweep: `git grep -n "route: entity.camp" -- crates` returns 0 hits; `git grep -n -E "route: p\.camp|entity\.route = p\.camp" -- crates/jx2-world/src` returns exactly 3 hits.
- [x] No field/state is written but never read (`WorldEntity.route` is read by `local_equip_context`).

## Log (one line per work session, maximum 5)
- 2026-12-09: Separated `WorldEntity::route` from `camp`, switched `local_equip_context().route` to `entity.route`, added `route_vs_camp_sync_tests.rs` & `f5_route_11_keeps_branch_after_0x25_and_shows_learned_levels` (`shiina.pak`), and appended evidence addendum; `review-11-1` approved.
