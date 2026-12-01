# Evidence: FEAT-15 Visual Review Findings

- **Artifact:** Headless WGPU `800×600` (`Rgba8Unorm`) renders of `crates/jx2-screens` (`feat/FEAT-15-ui-screens`) against `D:\Games\Volam\Client-2021-Offline-Original\data\font.pak` and `startup_fonts()`
- **Date:** 2026-12-01
- **Confidence:** observed (for emitted draw lists, widget rects, missing backdrop quads, and `glyphs_missing` counts)
- **Reproduce:** Inspect draw-list emitters in `crates/jx2-screens/src/host.rs`, `login.rs`, `role_select.rs`, `main.rs`, `host/{storage,shop,stall,chat,party,quest_log,guild}.rs`, and `crates/jx2-ui/src/item_screen.rs` at `(800, 600)`.
- **Used by:** [TASK-15-23-01](../tasks/FEAT-15/Task-15-23-01.md), [TASK-15-23-02](../tasks/FEAT-15/Task-15-23-02.md)

| ID | Source location | Observation |
| --- | --- | --- |
| **V1** | `crates/jx2-screens/src/{host.rs,login.rs,role_select.rs}`, `host/{storage.rs,shop.rs}`, `crates/jx2-ui/src/item_screen.rs` | `STARTUP_HASH`, `LOGIN_SCREEN_HASH`, `SYSTEM_MENU_HASH`, `F3_EQUIPMENT_HASH` (`draw_f3_overlay`), `F4_INVENTORY_HASH` (`draw_f4_overlay`), `STORAGE_PANEL_HASH` (`draw_storage_overlay`), `STORAGE_SILVER_MODAL_HASH` (`draw_silver_modal_overlay`), `STORAGE_PASSWORD_MODAL_HASH` (`draw_password_modal_overlay`), `SHOP_PANEL_HASH` (`draw_shop_overlay`), `SHOP_BUY_MODAL_HASH` (`draw_buy_modal_overlay`), `SHOP_SELL_MODAL_HASH` (`draw_sell_modal_overlay`), and `SHOP_REPAIR_MODAL_HASH` (`draw_repair_modal_overlay`) emit zero root backdrop `SpriteKey::SOLID` quads. Modals render text/buttons transparently over underlying item grids. `CREATE_ROLE_INI` (`Height=220` at `(220, 140)`) is shorter than `ROLE_SELECT_INI` (`Height=280` at `(220, 140)`), leaving `ENTER WORLD` and `CREATE ROLE` visible underneath. |
| **V2** | `host.rs`, `host/{party.rs,guild.rs,quest_log.rs,stall.rs,storage.rs,shop.rs,chat.rs}`, `item_screen.rs` | At `800×600`, Party Roster HUD `(16, 44, 216, 12+16N)` overlaps `SYSTEM_MENU_HASH` `(48, 40)`, `F4_INVENTORY_HASH` `(20, 40)`, `F3_EQUIPMENT_HASH` `(200, 40)`, and `GUILD_PANEL_HASH` `(150, 54)`. Persistent `CHAT_PANEL_HASH` `(420, 430, 360, 160)` overlaps `STALL_MANAGE_PANEL_HASH` `(120, 48, 500, 400; bottom 448)`, `STALL_BUY_PANEL_HASH` `(140, 48, 500, 400; bottom 448)`, `STORAGE_PANEL_HASH` `(190, 40, 340, 420; bottom 460)`, and `SHOP_PANEL_HASH` `(190, 40, 420, 440; bottom 480; Shop `NEXT` button overlaps Chat's top-left tab bar)`. |
| **V3** | `crates/jx2-screens/src/host/{chat.rs,quest_log.rs}` | `CHAT_PANEL_HASH` (`Width=360`) clips long chat lines at the right edge and breaks out of `channel_tab_rects` after 4 tabs (`Nearby`, `Party`, `Guild`, `World`), omitting the 5th subscribed channel (`System`) before `[GUILD]`. `F11_QUEST_LOG_HASH` (`LIST_WIDTH=200`) clips longer quest rows (`"BIANJING INVESTIGATION - IN PROGRESS"`). |

### Addendum 2026-12-01 — World equipment and Quest Log

- **Observed source:** At commit `92c72d0`, `world_item_layouts` supplies all 36 slots to `build_f3_layout`. At `800×600`, nine slot rows give F3 a root of `(200, 40, 278, 458)`. Its intersection with Chat is `(420, 430, 58, 68)`.
- **Observed font metrics:** The real client font measured the full `BIANJING INVESTIGATION - IN PROGRESS` label wider than the proposed 236-pixel quest row. Run `cargo test -p jx2-screens --test screen_layout_geometry_tests` to reproduce the measurements and verify the two-line fit and the new F3/F4/Chat boundaries.
