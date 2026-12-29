# Evidence: `GameSession` Decomposition (`game_session.rs`)

- **Source Artifact(s):**
  - `crates/jx2-app/src/game_session.rs` — `448,924` bytes — SHA-256 `0116fbc4c44c3d57215660c842fbbdb86ccb25c5dbcf9aef7b0607da2b541ed5` (`11,374` total / `10,645` prod / `729` inline test).
  - Related (deferred): `crates/jx2-app/src/shop.rs` — `49,595` bytes — SHA-256 `50b709c3771ae1c93c5ba890878a052e6c3b3b4ca8dc02251d6d8a1d6fb02770` (`1,443` prod).
  - Re-export surface: `crates/jx2-app/src/lib.rs` — `4,026` bytes — SHA-256 `c6cf1f0025c3e7150bbff420c0921d2bb07bb60f913a70f7ad6e51538c05266b`.
- **Baseline Commit:** `79681bd39797fcdd40226f5d02b527ba169f97f0`
- **Date:** 2026-12-29
- **Confidence:** **Observed** (hashes, line counts, 32 public re-exports in `lib.rs` [31 defined in `game_session.rs` + `LocalStatAllocationState`], 88-field struct inventory, 5 functions `>= 150L`, ordering/reset invariants); **Derived** (Phase 1 module sizes); **Recommended** (Phase 1/2 split plans and test scope).
- **Reproduce:** `Get-FileHash -Algorithm SHA256 crates/jx2-app/src/game_session.rs, crates/jx2-app/src/lib.rs, crates/jx2-app/src/shop.rs`; inspect `struct GameSession` (`L818–906`), `advance_clock_ms` (`L1759`), `step_automation` (`L1859`), `request_party_action` (`L4137`), `feed_network_frame_inner` (`L5961`), `sync_reconciler_events` (`L7989`), `drain_sendable_outbound_packets` (`L8041`), `step_simulation` (`L8234`), `check_cast_with_range_and_combo_root` (`L9359`), `request_cast_inner` (`L9588`).
- **Used by:** `TASK-24-12` through `TASK-24-15`

---

## 1. Existing Sibling Modules & Public Re-Export Surface (**Observed**)

Already-extracted sibling modules in `crates/jx2-app/src/`:
`shop`, `trade`, `storage`, `stall`, `news_and_sysmsg`, `npc_dialog`, `user_settings`, `combat_input`, `automation`, `progression`.

All **31** public re-exports from `game_session` in `crates/jx2-app/src/lib.rs:L29–39` (must remain unchanged):
1. `CombatInputOutcome`
2. `EquippedBookView`
3. `GameSession`
4. `GameSessionParityExt`
5. `IncomingInteractiveRequest`
6. `InteractiveSessionState`
7. `ItemProtectionError`
8. `ItemProtectionOp`
9. `ItemProtectionOutcome`
10. `ItemProtectionRequest`
11. `ItemSessionSetupError`
12. `LifeSkillEntry`
13. `LifeSkillStore`
14. `LocalCharacterDamage`
15. `LocalPlayerBaseInfo`
16. `LocalPlayerIdentity`
17. `LocalStatAllocationState`
18. `MarriageInfoView`
19. `MasterPrenticeAction`
20. `MasterPrenticeMemberView`
21. `MasterPrenticeState`
22. `MasterPrenticeView`
23. `OfflineTradeView`
24. `ParityS2cEvent`
25. `PendingSkillUiCommand`
26. `PetAssistSkillView`
27. `PetEntryView`
28. `PetRosterView`
29. `ShowChatAudioEvent`
30. `SystemMessageEvent`
31. `TcpFrameSummary`
*(plus constant `MAX_VISUAL_FRAME_DELTA_MS` on the same `pub use game_session::{...}` block).*

---

## 2. Complete 88-Field `GameSession` Inventory (**Observed**, `L818–906`)

### 2.1 `10` Public Fields (preserved verbatim — NOT wrapped in Phase 2)
`game_loop`, `sim`, `auto_move`, `astar`, `cmd_emitter`, `reconciler`, `quickbar`, `skill_shortcuts`, `left_skill`, `right_skill`.

### 2.2 `78` Private Fields (mapped to Phase 2 sub-structs where applicable)

| Group | Fields (`78` total) |
| :--- | :--- |
| Unwrapped core (`32`) | `items`, `item_session_epoch`, `chat`, `string_resources`, `news_marquee`, `friends`, `mail`, `emote_catalog`, `interactive`, `pet_templates`, `party`, `guild`, `guild_base_refresh_epoch`, `guild_box_open`, `silver`, `trade`, `seller_stall`, `buyer_stall`, `storage`, `storage_owner_dw_id`, `offline_trade`, `fair_catalog`, `charm_catalog`, `pending_talk_npc_id`, `pending_pickup_obj_id`, `pending_chase_attack`, `follow_target_dw_id`, `pending_skill_ui_sync`, `life_skills`, `npc_dialog`, `countdown_tick_ms_rem`, `common_input` |
| Unwrapped clock/net/flags (`12`) | `session_clock_ms`, `session_clock_sub_ms_ns`, `outbound_packets`, `pending_waypoint_sync`, `sync_end_received`, `last_sync_time_tick`, `server_tick`, `server_frame`, `sit_requested`, `mount_channel`, `energy_recover_ticks`, `warned_unknown_s2c` |
| Phase 2 `AutomationState` (`7`) | `last_automove_pos`, `automove_stuck_ticks`, `automation_cfg`, `last_auto_potion_ms`, `last_auto_buff_ms`, `last_auto_pickup_ms`, `last_automation_outcome` |
| Phase 2 `CrossMapNavState` (`5`) | `world_path`, `pending_wayout_sel_chain`, `pending_wayout_npc`, `pending_cross_map_resume`, `cross_map_owner_dw_id` |
| Phase 2 `MasterPrenticeSession` (`4`) | `master_prentice`, `master_prentice_sync_requested`, `master_prentice_epoch`, `master_prentice_control_epoch` |
| Phase 2 `ParityEventQueues` (`5`) | `system_message_events`, `pending_open_ui`, `parity_s2c_events`, `pending_audio_effects`, `pending_do_script_actions` |
| Phase 2 `ShopCatalogs` (`8`) | `shop_catalog`, `shop`, `equip_shop_catalog`, `equip_recycle_table`, `enhance_catalog`, `equip_shop`, `ib_shop_catalog`, `ib_shop` |
| Phase 2 `QuestSubsystems` (`5`) | `quest`, `quest_catalog`, `client_triggers`, `quest_triggers`, `quest_config_tables` |

Count check: `10 (pub) + 32 + 12 + 7 + 5 + 4 + 5 + 8 + 5 = 88`.
*Phase 2 invariant: do NOT wrap `sim`, `items`, `outbound_packets`, or any of the 10 `pub` fields.*

---

## 3. Functions `>= 150` Lines (**Observed**)

| Function | Anchor | Lines |
| :--- | :--- | ---: |
| `feed_network_frame_inner` | `L5961` | 1,103 |
| `request_cast_inner` | `L9588` | 292 |
| `check_cast_with_range_and_combo_root` | `L9359` | 223 |
| `step_automation` | `L1859` | 205 |
| `request_party_action` | `L4137` | 153 |

---

## 4. Behavioral & Ordering Invariants (**Observed**)

1. **TCP burst sequential processing:** Each decoded S2C frame in a burst is applied and reconciled sequentially before the next frame executes.
2. **Decode-error path:** Always invoke `sync_reconciler_events()` (`L7989`) even when a frame fails to decode.
3. **`S2C 0x21 SyncEnd` ordering:** Emit `C2S 0x22` + `38` channel subscriptions, preserving `drain_sendable_outbound_packets()` (`L8041`) drain order.
4. **`S2C 0x22 SyncWorld` preservation:** Map transition preserves `quickbar` and skill bindings.
5. **`PlayerNormalSync` item-owner check:** Verify item owner before triggering role-switch reset.
6. **Exact 3-way economy-panel reset matrix:** Distinct reset behaviors for `ItemSessionReset` vs `SyncWorld` vs `RoleSwitch { has_new_role }` (consolidated behind a single 3-mode `close_or_reset_economy_panels` in Phase 1 `economy.rs`).
7. **10-step post-dispatch reconciliation order:** `PrePacketSnapshot` captured before dispatch and reconciled in exact step order via `reconcile_post_packet_state`.
8. **`step_simulation` priority chain (`L8234`) & clock coupling:** `advance_clock_ms` (`L1759`) drives `step_automation` (`L1859`); preserve exact call order and cooldown gating.

---

## 5. Phase 1 Symbol Movement Map (`game_session/mod.rs` + 14 Prod Submodules + `tests.rs`)

All production submodules stay **`<= 1,090` L** (**Derived**):

| Target file | Est. lines | Primary contents |
| :--- | ---: | :--- |
| `game_session/mod.rs` | ~560 | `GameSession`, constructors, `lib.rs` re-export surface, clock/outbound entrypoints |
| `game_session/parity.rs` | ~290 | `GameSessionParityExt`, `ParityS2cEvent`, parity event queues |
| `game_session/master_prentice.rs` | ~510 | `MasterPrentice*` types, sync/control/action methods |
| `game_session/character_and_pets.rs` | ~760 | `LocalPlayer*`, `LocalStatAllocationState`, `Pet*`, `Fair`/`Charm` views |
| `game_session/automation_driver.rs` | ~280 | `step_automation` (with HP/MP potion dedup) & automation state |
| `game_session/economy.rs` | ~1,090 | Shop/EquipShop/IBShop/Trade/Stall/Storage/OfflineTrade + 3-mode `close_or_reset_economy_panels` |
| `game_session/items.rs` | ~810 | Item types, equip/book/protection/weight/pickup helpers |
| `game_session/item_ops.rs` | ~660 | Move/use/sort/split operations + S2C item handlers |
| `game_session/quest_and_dialog.rs` | ~600 | Quest store/triggers, NPC dialog, `CommonInput`, countdown tick |
| `game_session/social.rs` | ~930 | Chat/Friends/Mail/Party (`request_party_action`)/Guild/Marriage/Interactive |
| `game_session/navigation.rs` | ~890 | `step_simulation` movement/auto-move/cross-map wayout navigation |
| `game_session/combat_skills.rs` | ~580 | Skill roster/shortcuts/QuickBar/life skills/mount channel |
| `game_session/combat_cast.rs` | ~1,090 | `request_cast_inner`, `check_cast_with_range_and_combo_root`, chase attack |
| `game_session/network_dispatch.rs` | ~880 | `feed_network_frame_inner` -> `feed_*` + `dispatch_s2c_packet` + domain handlers |
| `game_session/network_reconcile.rs` | ~400 | `PrePacketSnapshot` + `reconcile_post_packet_state` + `sync_reconciler_events` |
| `game_session/tests.rs` | 729 (test) | `7` inline tests moved from `game_session.rs` |

---

## 6. Phase 2 Structural Refinement (`TASK-24-15`)

1. Introduce the 6 private sub-state structs listed in §2.2 (`AutomationState`, `CrossMapNavState`, `MasterPrenticeSession`, `ParityEventQueues`, `ShopCatalogs`, `QuestSubsystems`) without wrapping `sim`, `items`, `outbound_packets`, or any of the 10 `pub` fields.
2. Decompose `request_cast_inner` (`292` L) and `check_cast_with_range_and_combo_root` (`223` L) into named validation/normalization/emission helpers (`<= 150` L each).

---

## 7. Verification Scope & Open Unknowns

- **Test targets (Observed):** `41/45` `jx2-app` integration tests + key `jx2-screens` smoke tests + `7` inline tests in `game_session/tests.rs`.

### Open Unknowns

- **`U-24-5` (owned by `TASK-24-14` / external `FEAT-15-40-02`):** `OfflineTradeState::pending_s2c_sync` (`game_session.rs:L922`, `TODO(FEAT-15-40-02)`) and exact convergence of the 3-way economy-panel reset matrix await verified `SO2GameSvrD` offline-trade item-list sync capture. Phase 1 preserves current behavior verbatim via the 3-mode `close_or_reset_economy_panels`.
