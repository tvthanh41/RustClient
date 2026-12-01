# Evidence: FEAT-15 Visual Review Findings

- **Artifact:** Headless WGPU `800×600` (`Rgba8Unorm`) renders of `crates/jx2-screens` (`feat/FEAT-15-ui-screens`) against `D:\Games\Volam\Client-2021-Offline-Original\data\font.pak` and `startup_fonts()`
- **Date:** 2026-12-01
- **Confidence:** observed (for emitted draw lists, widget rects, missing backdrop quads, and `glyphs_missing` counts)
- **Reproduce:** Inspect draw-list emitters in `crates/jx2-screens/src/host.rs`, `login.rs`, `role_select.rs`, `main.rs`, `host/{storage,shop,stall,chat,party,quest_log,guild}.rs`, and `crates/jx2-ui/src/item_screen.rs` at `(800, 600)`.
- **Used by:** [TASK-15-23-01](../tasks/FEAT-15/Task-15-23-01.md)

| ID | Source location | Observation |
| --- | --- | --- |
| **V1** | `crates/jx2-screens/src/{host.rs,login.rs,role_select.rs}`, `host/{storage.rs,shop.rs}`, `crates/jx2-ui/src/item_screen.rs` | `STARTUP_HASH`, `LOGIN_SCREEN_HASH`, `SYSTEM_MENU_HASH`, `F3_EQUIPMENT_HASH` (`draw_f3_overlay`), `F4_INVENTORY_HASH` (`draw_f4_overlay`), `STORAGE_PANEL_HASH` (`draw_storage_overlay`), `STORAGE_SILVER_MODAL_HASH` (`draw_silver_modal_overlay`), `STORAGE_PASSWORD_MODAL_HASH` (`draw_password_modal_overlay`), `SHOP_PANEL_HASH` (`draw_shop_overlay`), `SHOP_BUY_MODAL_HASH` (`draw_buy_modal_overlay`), `SHOP_SELL_MODAL_HASH` (`draw_sell_modal_overlay`), and `SHOP_REPAIR_MODAL_HASH` (`draw_repair_modal_overlay`) emit zero root backdrop `SpriteKey::SOLID` quads. Modals render text/buttons transparently over underlying item grids. `CREATE_ROLE_INI` (`Height=220` at `(220, 140)`) is shorter than `ROLE_SELECT_INI` (`Height=280` at `(220, 140)`), leaving `ENTER WORLD` and `CREATE ROLE` visible underneath. |
