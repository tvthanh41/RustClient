# TASK-22-94A: Wire `S2C 0x27` `cmd_state == 0x0c` (Dodge/Miss/Dy) and Extend `OverheadFeedbackQueue` for Kinds `6..=9`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Complexity:** `[Complexity: Medium]` (`Neon - Medium`)
- **Depends on:** [TASK-22-84](Task-22-84.md)
- **Evidence:** [docs/evidence/combat-overhead-feedback.md](../../evidence/combat-overhead-feedback.md) — Addendum (2026-12-14)

## Goal
Stop silently dropping `S2C 0x27` (`S2cNpcSecondarySync`) subcommand `cmd_state == 0x0c` (`KNpc::SendClientCommand(12, param1)` via `0x004e5270`) by extending `OverheadFeedbackQueue` in `jx2-combat` to accept textual markup kinds `6..=9` (`(redmiss)`, `(whitemiss)`, `(reddy)`, `(whitedy)`) with legacy lifetimes `[8, 8, 7, 7]` ticks (`z_unpacked.exe 0x00b7fc64`), and routing `cmd_state == 0x0c` (`p.param1 in 6..=9`) in `SyncHandler::on_npc_secondary_sync` (`crates/jx2-world/src/sync.rs`).

## STOP — report back, do not improvise, if:
- `OverheadFeedbackQueue::push` callers expect `amount <= 0` to remain rejected for numeric kinds — keep `amount <= 0` rejected in `push` and add dedicated `push_markup` for textual kinds `6..=9`.
- `S2C 0x27` `cmd_state == 0x0c` receives `p.param1` outside `6..=9` — out-of-range `p.param1` must be ignored without panicking, incrementing `unhandled_subcommands`, or mutating `doing`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-combat/src/feedback.rs` (`OVERHEAD_KIND_LIFETIMES`, `lifetime_ticks`, `OverheadFeedbackQueue::push`, `OverheadFeedbackEntry`, `format_aliases`), `crates/jx2-combat/src/lib.rs`, and `crates/jx2-combat/tests/combat_feedback_queue_tests.rs`.
3. Inspect `crates/jx2-world/src/sync.rs` (`apply_packet` ~line 301 and `on_npc_secondary_sync` lines 1622–1700) and `crates/jx2-world/tests/combat_feedback_render_tests.rs`.

## Steps
### Step 1 — `crates/jx2-combat/src/feedback.rs`, `crates/jx2-combat/src/lib.rs`, and `crates/jx2-combat/tests/combat_feedback_queue_tests.rs`
1. Expand `OVERHEAD_KIND_LIFETIMES` to cover `z_unpacked.exe 0x00b7fc64` kinds `0..=12`, and add named markup kind constants (re-exported from `crates/jx2-combat/src/lib.rs`):

```rust
/// Per-kind tick lifetimes for kinds `0..=12`. Legacy table VA: `0x00b7fc64`.
pub const OVERHEAD_KIND_LIFETIMES: [i32; 13] = [8, 28, 8, 7, 28, 54, 8, 8, 7, 7, 27, 54, 12];
pub const OVERHEAD_KIND_RED_MISS: u8 = 6;
pub const OVERHEAD_KIND_WHITE_MISS: u8 = 7;
pub const OVERHEAD_KIND_RED_DY: u8 = 8;
pub const OVERHEAD_KIND_WHITE_DY: u8 = 9;
```

2. Add `OverheadFeedbackQueue::push_markup`:

```rust
    /// Enqueues a non-numeric textual markup feedback event (`6..=9`) at `current_tick`, wrapping modulo 20.
    /// Legacy anchor: `z_unpacked.exe 0x0049de0b..0x0049e011` (`KNpcRes::AddOverheadMarkup` `0x004f7d40`).
    pub fn push_markup(&mut self, kind: u8, current_tick: u64) {
        if !(OVERHEAD_KIND_RED_MISS..=OVERHEAD_KIND_WHITE_DY).contains(&kind) {
            return;
        }
        let slot_index = self.write_idx;
        self.slots[slot_index] = Some(OverheadFeedbackEntry {
            slot_index,
            amount: 0,
            kind,
            created_tick: current_tick,
        });
        self.write_idx = (self.write_idx + 1) % OVERHEAD_RING_CAPACITY;
    }
```

3. Update `format_aliases(kind: u8, amount: i32) -> Vec<String>` so kinds `6..=9` return `vec!["(redmiss)".to_string()]`, `vec!["(whitemiss)".to_string()]`, `vec!["(reddy)".to_string()]`, `vec!["(whitedy)".to_string()]` (`z_unpacked.exe 0x00873250..0x00873294`), keeping `0..=5` unchanged and `>= 10` returning `Vec::new()`.
4. Update `crates/jx2-combat/tests/combat_feedback_queue_tests.rs`:
   - Update `lifetime_table_and_fallback_match_legacy_values` for the 13-entry table (`6 => 8`, `7 => 8`, `8 => 7`, `9 => 7`, `13 => 54`, `255 => 54`).
   - Update `formats_aliases_for_kinds_0_to_5_and_empty_for_kind_6_and_above` to assert `6..=9` aliases and `10`/`11` empty.
   - Add `markup_kinds_use_legacy_lifetimes_and_share_ring` and `push_markup_rejects_out_of_range_kinds`.

Run: `cargo test -p jx2-combat --lib --test combat_feedback_queue_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-world/src/sync.rs` & `crates/jx2-world/tests/combat_feedback_render_tests.rs`
1. In `SyncHandler::apply_packet` (`sync.rs:301`), pass `current_tick` into `self.on_npc_secondary_sync(world, p, current_tick)`.
2. Update `SyncHandler::on_npc_secondary_sync(&mut self, world: &mut WorldState, p: &S2cNpcSecondarySync, current_tick: u64)` (keeping `if world.local_player == Some(key) && p.flag == 0 { return; }` intact, and updating doc/TODO comments to list `0x0c` as handled while `0x0d` stays unmapped):

```rust
            // z_unpacked.exe 0x0049de0b..0x0049e011: 6=(redmiss), 7=(whitemiss), 8=(reddy), 9=(whitedy);
            // out-of-range param1 returns early in KNpcRes::AddOverheadMarkup (0x004f7d40).
            0x0c => {
                if (6..=9).contains(&p.param1) {
                    if let Some(entity) = world.get_mut(key) {
                        entity
                            .overhead_feedback
                            .push_markup(p.param1 as u8, current_tick);
                    }
                }
                self.stats.updated += 1;
            }
```

3. Add integration tests in `crates/jx2-world/tests/combat_feedback_render_tests.rs` (never `network_sync_tests.rs`, >1,500 lines):
   - `s2c_0x27_cmd_0x0c_enqueues_dodge_and_dy_into_render_frame_without_mutating_doing`: sends `S2cNpcSecondarySync` (`cmd_state = 0x0c`, `param1 = 6, 7, 8, 9`, `flag = 1`), asserts `RenderFrame::combat_feedback` contains `amount == 0`, matching `kind`, aliases, lifetimes (`8, 8, 7, 7`), `doing` unchanged, and `unhandled_subcommands == 0`.
   - `s2c_0x27_cmd_0x0c_respects_local_flag_and_ignores_out_of_range_param1`: verifies `param1 = 5` and `10` enqueue nothing without incrementing `unhandled_subcommands`, unknown `id` is ignored, and local player skips `flag = 0` while accepting `flag = 1`.

Run: `cargo test -p jx2-world --test combat_feedback_render_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `S2C 0x26` `on_npc_command_sync` (`0x0c` remains `NpcCommand::None` per `world_npc_doing_sync_tests.rs:457`).
- `crates/jx2-screens/src/world_overlays.rs` (rendering of kinds `6..=9` is owned by `TASK-22-94B`).
- `S2C 0x35` / `0x36` / `0x37` numeric feedback handlers or `entity_flags |= 0x10`.

## Done when
- [x] `OVERHEAD_KIND_LIFETIMES` covers kinds `0..=12` (`[8, 28, 8, 7, 28, 54, 8, 8, 7, 7, 27, 54, 12]`) and `OVERHEAD_KIND_RED_MISS..=OVERHEAD_KIND_WHITE_DY` are exported.
- [x] `OverheadFeedbackQueue::push_markup` enqueues kinds `6..=9` with aliases `(redmiss)`..`(whitedy)` while rejecting out-of-range kinds; `push` still rejects `amount <= 0`.
- [x] `SyncHandler::on_npc_secondary_sync` handles `0x0c` for `p.param1 in 6..=9` without incrementing `unhandled_subcommands` or mutating `doing` (production caller: `SyncHandler::apply_packet -> on_npc_secondary_sync`).
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test combat_feedback_queue_tests` and `cargo test -p jx2-world --lib --test combat_feedback_render_tests --test network_sync_tests --test world_npc_doing_sync_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat --lib --test combat_feedback_queue_tests -- -D warnings`, `cargo clippy -p jx2-world --lib --test combat_feedback_render_tests --test network_sync_tests --test world_npc_doing_sync_tests -- -D warnings`, `cargo check -p jx2-screens`, and `cargo fmt -p jx2-combat -p jx2-world -- --check`.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-14: Architect — Created task from `z_unpacked.exe` `S2C 0x27` (`0x004e5270` -> `0x0049de0b..0x0049e011`, `cmd_state == 0x0c`), `0x00b7fc64` lifetime table, and `sync.rs`/`feedback.rs` audit.
- 2026-12-14: 4 Neon — Extended `OVERHEAD_KIND_LIFETIMES` (`0..=12`), added `OVERHEAD_KIND_RED_MISS..=OVERHEAD_KIND_WHITE_DY`, `OverheadFeedbackQueue::push_markup`, and `format_aliases` for kinds `6..=9`, and wired `S2C 0x27` `cmd_state == 0x0c` in `SyncHandler::on_npc_secondary_sync`; tests 85 passed (18 jx2-combat + 67 jx2-world); clippy/check/fmt clean.
