# TASK-22-73B: Shared Vietnamese item and book tooltips

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** [TASK-22-73A](Task-22-73A.md)
- **Evidence:** [Item tooltip formatting](../../evidence/item-tooltip-formatting.md) (2026-12-12 corrections take precedence), [F5 appendix data and U-BK-1](../../evidence/f5-book-appendices-and-subbook.md), [practice lookup](../../evidence/book-skill-activation-and-max-level.md#addendum-2026-12-12--practice-lookup-and-sample-data)

## Goal

Share Vietnamese item details across inventory, equipment, secondary panels, QuickBar and chat. Distinguish a template preview from a specific item instance.

## STOP conditions

- Stop and record evidence if a required panel cannot identify even a template, or if a required instance rule conflicts with the cited binary. Never substitute a different owned item with the same template.
- Keep unverified player adjustments and permission inputs unknown. Resolve U-22-73-2 before claiming permission parity. Document the gap in the owning evidence before claiming parity. Omit the signed bonus when U-BK-1 is unresolved.

## Pre-flight

1. Check the branch and working tree. Inspect `jx2-ui/src/item_screen.rs`, `jx2-app/src/game_session.rs`, `jx2-screens/src/host.rs` and its panel modules.
2. Trace each surface's hit test, item identity, price source, visibility and draw order. Identify affected integration targets under [Quality Gate §8](../../ENGINEERING_QUALITY_GATE.md).

## Steps

1. In `jx2-item`, expose verified consumable duration and evaluate sell, trade, drop and split for the supplied context using the documented permission branches. Keep runtime decisions out of the template. Expose required data through `GameSession` without introducing an app dependency on UI.
2. Refactor `build_item_tooltip_lines` in `jx2-ui` to accept template data, optional instance and attribute data, player context, skill names and panel price. Keep the title, defenses, damage, weight (including zero), flavor, positive consumable duration, available requirements and price independent of attribute tables. Preserve title and affix rules and the durability visibility checks from 73A. Preserve Vietnamese currency formatting and use the actual offer price on sales panels.
3. Use the verified effective requirement for `Cần: {reborn} chuyển {level} cấp`, compare with the player's combined level and color unmet requirements red. Apply the figure and route conditions from the addendum. When only template facts are available show the base requirement without claiming eligibility. Render known permissions in legacy order with disabled tokens gray. Measure and draw inline color spans on the same row, without literal markup or clipping.
4. For main and sub-books with details, use `BookItemDetails::from_raw`. Show `Cấp:` with current level alone and `Luyện:` with stored practice over `next_level_practice(particular, current_level)`. Use the item's own positive skill level and a resolved nonempty skill name for mastery. With positive page count, show `Bảng phụ lục:`, then four affinity rows with the equipped-only signed bonus when available. Group Gold names by addenda type, preserving slot order and gaps. Resolve names via `ItemCatalog` key `(2, 6, particular)` and type via `addenda_id` and `BookAppendixCatalog`. Keep F5 effect text separate. Standalone `yếu quyết` use the common template path.
5. Route F3/F4 hovers and `ScreenHost` overlays for Storage, Shop, Equip Shop, Trade, Stall (seller and buyer) and QuickBar items (type 5) through this formatter. Preserve hover delay, modal precedence, dismissal and skill-tooltip suppression. Replace the English `GameSession::format_item_template_tooltip` path at the chat item-link click with the shared template preview. Update the chat test that expects a debug ID.

## Do NOT touch

- Skill registration, casting, F5 behavior or packet decoding.
- TASK-22-73A's description and attribute exclusion rules.

## Done when

- [x] `template_preview_without_tables` and `item_permissions_and_requirements` cover absent tables versus empty affixes, duration, zero weight, missing instance data, permission differences for identical templates, requirement boundaries and rendered colors.
- [x] `book_tooltip_uses_instance_and_socket_names` checks both details, nonzero practice over zero, a nonterminal denominator, zero pages, sparse sockets, missing skill names, signed and absent bonuses, and an unequipped copy. Verify actual text, order and colors.
- [x] `item_hover_across_panels` exercises each listed surface through input and draw commands, including prices, delayed display, stale hover removal and modal overlap. `ctrl_click_f4_bag_and_f3_equip_inserts_item_link_without_drag_and_click_shows_tooltip` verifies Vietnamese template content and dismissal.
- [x] Run unit tests for changed crates and all affected integration targets, including `jx2-ui`'s `item_tooltip_tests`, `item_screen_geometry_tests` and the affected `jx2-screens` panel, chat, QuickBar and `skill_bar_hud_tests` suites. Check downstream API consumers, lint libraries and tested targets with warnings denied, and check formatting per §8.

## Log

- 2026-12-12 — Reviewed planned rendering rules, data dependencies and test targets against the client and Rust callers.
- 2026-12-12: 4 Neon — Implemented shared Vietnamese item/book tooltips across F3/F4, Storage, Shop, Equip Shop, Trade, Stall, QuickBar, and chat links with U-22-73-2 permissions and inline color spans; 252+ tests passed; clippy/fmt clean.
- 2026-12-12: 4 Neon — fix iteration 1: zeroed book col[25] (`[item+0xba8]`) for 0x6b/0x70 with regression test and evidence correction, expanded `item_tooltip_tests` coverage, fixed Vietnamese label checks and added skill-tooltip suppression test, delegated `split_affix_rich_text`; tests 289 passed.
