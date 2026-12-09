# TASK-22-34C: Wire QuickBar `1..=8` activation and Sit/Mount (`C2S 0x24`) hotkeys

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — issue #9 nothing in game works: QuickBar hotkeys and stance keys are no-ops)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-34B (must be Completed; TASK-22-34A added `queue_run_mode_command` and the `C2sNpcImmedCommandSync` import; this task edits the same file)
- **Evidence:** [docs/evidence/live-protocol-and-movement-audit.md](../../evidence/live-protocol-and-movement-audit.md) — §3 `P-3`, `P-4`, §4 (`C2S 0x24`, `0x26`); page base: [client-automation-and-pickup-seam.md](../../evidence/client-automation-and-pickup-seam.md) line 67 (`ShortcutUseItemByPage` is 1-based, `0x00679440`); entry types: [combat-quickbar-and-shortcuts.md](../../evidence/combat-quickbar-and-shortcuts.md)

## Goal
Pressing `1..=8` (or `Shift`/`Ctrl` + digit) uses the bound QuickBar item (`C2S 0x26/0x02`) or selects the bound skill, and `V`/`M` send `C2S 0x24` Sit/Stand and Mount/Dismount instead of hitting `SwitchTarget::Unsupported`.

## STOP — report back, do not improvise, if:
- A snippet below does not match the code at its anchor symbol, or TASK-22-34A's `queue_run_mode_command` / `IMMED_CMD_RUN` are missing.
- **U-22-34C-1** The PK toggle (`Switch([[pk]])`, `F9`, `Ctrl+H`) is NOT in this task: the legacy handler for target `pk` (`0x00641630` path) and its mode cycle are unobserved, and guessing a `C2sPkCommand::SwitchMode` value could wedge the player in a PK state on the live server. Leave `pk` as `Unsupported`; a follow-up task must first record the handler in an evidence addendum.
- **U-22-34C-2** Rust has no `Sit` doing and `S2C 0x27` `cmd_state` 1/2 are unmapped (TASK-22-34A `U-22-34-3`); Sit therefore toggles a session flag, and a later server stance update may disagree.

## Pre-flight
1. `git status` clean; on the branch above; `git grep -n "fn queue_run_mode_command" -- crates/jx2-app/src` returns 1 hit.
2. `git grep -n "QuickBarTriggered" -- crates/jx2-app/src crates/jx2-screens/src` returns 6 hits (`game_session.rs`: the enum variant and two arms; `host.rs` `~10779`, `~11596`, `~11599`: `should_play_quickbar_sfx` and its test).

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, constants below `IMMED_CMD_WALK` and symbol `queue_run_mode_command`
Add the remaining `C2S 0x24` ids (server `0x005ab1b0`: 1 Stand, 2 Sit, 5 Mount, 6 Dismount) and generalize the packet builder so Run/Walk reuse it:

```rust
const IMMED_CMD_STAND: u8 = 1;
const IMMED_CMD_SIT: u8 = 2;
const IMMED_CMD_MOUNT: u8 = 5;
const IMMED_CMD_DISMOUNT: u8 = 6;
```
Replace `queue_run_mode_command` with:

```rust
    fn queue_run_mode_command(&mut self, running: bool) {
        self.queue_immed_command(if running { IMMED_CMD_RUN } else { IMMED_CMD_WALK });
    }

    fn queue_immed_command(&mut self, cmd: u8) {
        let Some(npc_id) = self.local_player_dw_id() else {
            return;
        };
        self.outbound_packets.push(ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
            npc_id,
            cmd_kind: NpcCommandKind::from(cmd),
            param_x: 0,
            param_y: 0,
            param_z: 0,
        }));
    }
```

### Step 2 — `crates/jx2-app/src/game_session.rs`, new field `sit_requested: bool`, methods `toggle_sit`, `toggle_mount`
Add `sit_requested: bool` to `GameSession` (initialize `false` in the constructor; `Default` literal sites the compiler names). Add (next to `toggle_run_mode`):

```rust
    /// `Switch([[sit]])`: queues `C2S 0x24` Sit/Stand (server `0x005ab1b0`); returns `true` when now sitting.
    pub fn toggle_sit(&mut self) -> bool {
        self.sit_requested = !self.sit_requested;
        self.queue_immed_command(if self.sit_requested { IMMED_CMD_SIT } else { IMMED_CMD_STAND });
        self.sit_requested
    }

    /// `Switch([[horse]])`: queues `C2S 0x24` Mount/Dismount from the local riding flag (`entity_flags & 0x2`).
    pub fn toggle_mount(&mut self) -> Option<bool> {
        let key = self.sim.world.local_player?;
        let riding = self.sim.world.get(key)?.entity_flags & 0x2 != 0;
        self.queue_immed_command(if riding { IMMED_CMD_DISMOUNT } else { IMMED_CMD_MOUNT });
        Some(!riding)
    }
```
In `request_click_move`, on the path that queues a `C2S 0x23` move, add `self.sit_requested = false;` (moving always stands up).

### Step 3 — `crates/jx2-app/src/game_session.rs`, symbols `handle_combat_action` (`ShortcutUseItem*` arms), `trigger_quickbar_slot` (new)
Replace both arms with calls (the legacy plain `ShortcutUseItem` is page `0`; `ByPage` is 1-based, evidence line 67):

```rust
            crate::CombatAction::ShortcutUseItem(slot) => self.trigger_quickbar_slot(0, slot),
            crate::CombatAction::ShortcutUseItemByPage { slot, page } => {
                self.trigger_quickbar_slot(page.saturating_sub(1), slot)
            }
```
Add (below `assign_quickbar`):

```rust
    /// Uses the item (`entry_type 5`, `entry_id` = item id) or selects the skill (`entry_type 4`, low 16 bits) bound at `(page, col)`.
    fn trigger_quickbar_slot(&mut self, page: u8, col: u8) -> CombatInputOutcome {
        if let Some(entry) = self.quickbar.get(page, col) {
            match entry.entry_type {
                5 => {
                    if let Ok(item_id) = u32::try_from(entry.entry_id) {
                        let _ = self.request_use_bag_item(item_id);
                    }
                }
                4 => {
                    let _ = self.select_skill(entry.entry_id as u16);
                }
                _ => {}
            }
        }
        CombatInputOutcome::QuickBarTriggered(col)
    }
```
(`QuickBarTriggered` stays the return for SFX 13 so `should_play_quickbar_sfx` is unchanged.)
Run: `cargo check -p jx2-app`
Expect: compiles, 0 warnings.

### Step 4 — `crates/jx2-screens/src/script_bridge.rs`, symbols `SwitchTarget`, `SWITCH_TARGET_TABLE`
Add `Sit` and `Horse` variants (keep `Unsupported` for `pk`; change its trailing comment to `// pk (U-22-34C-1), unknown targets`) and table rows `("sit", SwitchTarget::Sit)`, `("horse", SwitchTarget::Horse)`.

### Step 5 — `crates/jx2-screens/src/host.rs`, `ScriptHostCommand::SwitchToggle` arm (`~line 7644`)
After the `SwitchTarget::Run` arm add:

```rust
                            SwitchTarget::Sit => {
                                let _ = world.session.toggle_sit();
                                result.redraw = true;
                            }
                            SwitchTarget::Horse => {
                                let _ = world.session.toggle_mount();
                                result.redraw = true;
                            }
```

### Step 6 — tests
`crates/jx2-app/tests/combat_quickbar_tests.rs` (252 lines; append, reusing its `real_vfs`, `sync_world_packet`, `player_sync_packet`, `encode_s2c_frame`): 
- `quickbar_item_slot_uses_bag_item`: place an item via the existing `S2C 0x31` helper used in `item_session_tests.rs` (copy its small builder), `assign_quickbar(0, 0, 5, 0, item_id)`, `handle_combat_action(CombatAction::ShortcutUseItem(0), ..)`, then `drain_outbound_packets` contains `ClientPacket::UseItem` with room `ROOM_BAG` and the item's `x/y`.
- `quickbar_page_is_one_based_for_by_page`: bind page `2` col `1`; `ShortcutUseItemByPage { slot: 1, page: 3 }` emits the use packet; `page: 2` emits nothing.
- `quickbar_skill_slot_selects_skill`: `assign_quickbar(0, 2, 4, 0, <learned skill id>)` → outcome `QuickBarTriggered(2)` and `selected_skill == Some((id, _))`.
- `sit_and_mount_toggles_emit_immed_commands`: `toggle_sit()` → `NpcImmedCommandSync` cmd `2`, again → `1`; `toggle_mount()` → cmd `5`; after setting `entity_flags |= 0x2` → cmd `6`.

`crates/jx2-screens/tests/lua_shortcut_host_tests.rs` (881 lines; append, reusing its host builder): `switch_sit_and_horse_reach_session` — run `ScriptHostCommand::SwitchToggle` with targets `sit` and `horse` and assert the session outbound queue holds the two `C2S 0x24` packets (mirror the existing `Switch([[run]])` test); `classify_switch_target("pk")` stays `Unsupported`.

Run: `cargo test -p jx2-app --test combat_quickbar_tests --test combat_input_routing_tests --test combat_input_router_tests`; `cargo test -p jx2-screens --test lua_shortcut_host_tests --test script_bridge_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- `Switch([[pk]])` / `C2sPkCommand` wiring (U-22-34C-1); `Switch([[run]])` and run-mode state (TASK-22-34A); host outbound gating (TASK-22-34B); `request_use_bag_item` admission rules (TASK-22-38).

## Done when
- [x] With item id `N` bound at page 0 col 0, pressing `ShortcutUseItem(0)` queues `C2S 0x26/0x02` for `N`'s bag cell; `ShortcutUseItemByPage { page: 3 }` reads QuickBar page index `2`.
- [x] `V` queues `C2S 0x24` cmd `2` then `1`; `M` queues cmd `5`, or `6` while `entity_flags & 0x2` is set.
- [x] Tests `quickbar_item_slot_uses_bag_item`, `sit_and_mount_toggles_emit_immed_commands`, `switch_sit_and_horse_reach_session` pass (production caller: `ScreenHost` key event -> `ScriptHostCommand` -> `GameSession::handle_combat_action` / `toggle_sit` / `toggle_mount` -> outbound queue -> host drain).
- [x] Scoped tests pass: the Step 6 commands plus `cargo test -p jx2-app --lib`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app --lib --test combat_quickbar_tests -- -D warnings`; `cargo clippy -p jx2-screens --lib --test lua_shortcut_host_tests -- -D warnings`; `cargo fmt -p jx2-app -p jx2-screens -- --check`.
- [x] Sweep: `git grep -n "QuickBarTriggered(slot)" -- crates/jx2-app/src` returns 0 hits; `sit_requested` is read by `toggle_sit` and written by `request_click_move`.
- [x] No field/state is written but never read (`sit_requested` is read by `toggle_sit`).

## Log (one line per work session, maximum 5)
- 2026-12-09: Implemented QuickBar activation (`trigger_quickbar_slot`, 1-based `ByPage` via `wrapping_sub(1)`) and Sit/Mount `C2S 0x24` (`toggle_sit`, `toggle_mount`, `SwitchTarget::{Sit,Horse}`); fixed review-9-1 findings (`sit_requested` reset & pre-spawn guard, sit-move-sit/reset tests, `page: 0` test, reverted unintended `lua_shortcut_host_tests.rs` diff); scoped tests passed (`jx2-app` 3+4+1+7+7=22 passed, `jx2-screens` 36+4+8+4=52 passed), clippy & fmt clean, sweep 0 hits.
