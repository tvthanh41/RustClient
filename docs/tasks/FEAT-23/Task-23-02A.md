# TASK-23-02A: [SUBAGENT-02] Complete `0x31` item fields, stack split, item lock ops, storage sort & shop/trade/stall gaps

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 4h — stop and re-plan before exceeding 6h
- **Depends on:** TASK-23-00C
- **Evidence:** [docs/evidence/parity-audit-protocol-and-opcodes.md](../../evidence/parity-audit-protocol-and-opcodes.md) §4; [docs/evidence/parity-audit-ui-screens-and-widgets.md](../../evidence/parity-audit-ui-screens-and-widgets.md) §2

## Goal
Decode and consume all remaining `S2C 0x31` item fields (`luck`, `expire_time`, stack/lingqi/suit, Gu/LingShi/Pet/Armory remaps), complete `ItemPermissionContext` (`can_split`, `equipment.rs` sub-items), and wire missing interactions in `KUiTradeConfirmSeparate`, `KUiItemLockOp`, Storage (`BtnSortOut`), Shop (repair price preview, sell qty), EquipShop (qty stepper), Trade (Yinpiao), and Stall (guestbook).

## STOP — report back, do not improvise, if:
- `Yinpiao` balance sync tag (`U-1`) is missing from `S2C 0x34` decode in `jx2-world/src/sync.rs` (owned by `SUBAGENT-03`).
- `C2S 0x54` sub-opcodes `0x02..0x0e` or `C2S 0x45`/`0x40` lack required fields in `jx2-protocol` (`TASK-23-00A`).

## Pre-flight
1. `git status` clean; `TASK-23-00C` is Completed.
2. Inspect `crates/jx2-item/src/attributes.rs` and `crates/jx2-screens/src/host/{shop,storage,trade,stall,item_protection}.rs`.

## Steps
### Step 1 — `crates/jx2-item/src/{attributes.rs,inventory.rs,equipment.rs,permissions.rs}`
1. Consume `S2C 0x31` `fields[0x05..0x09]` (`luck`), non-book `[0x1e..0x22]` (stack/lingqi/suit), `[0x22..0x26]` (`expire_time`), `generator_param`, `random_seed`, `extra_param`, and Gu `(2,0x10)` / LingShi `(2,0x12)` / Pet `(2,0x14)` / Armory `(0,0x71..=0x75)` layouts (`attributes.rs`).
2. Add missing inventory rooms (`Immediacy`/`Enhance`/`Compound`/`GuildBox`) in `inventory.rs`, attached sub-item resolution (steps 20–21) in `equipment.rs`, and `can_split` evaluation in `permissions.rs`.

Run: `cargo test -p jx2-item --test item_attribute_tests --test inventory_state_tests --test equipment_slot_tests`
Expect: all item attribute, inventory, and equipment tests pass.

### Step 2 — `crates/jx2-app/src/{shop.rs,storage.rs,trade.rs,stall.rs}` & `crates/jx2-screens/src/{equip_shop_panel.rs,host/item_protection.rs,host/storage.rs,host/shop.rs,host/trade.rs,host/stall.rs}`
1. Wire `KUiTradeConfirmSeparate` stack split (`C2S 0x40`), `KUiItemLockOp` `BtnLock`/`BtnViewLockItem`/`BtnConfirmUnlock` (`C2S 0x54`), and `KUiStoreBox` `BtnSortOut`/`BtnSeparate`.
2. Compute actual repair price in `KUiTradeConfirmRepair` (removing hardcoded `"0"`), enable `BtnIncrease`/`BtnDecrease` on `KUiTradeConfirmSell` & `KUiEquipShop` (`count` stepper), wire Trade `Yinpiao` slots, and implement Stall `BtnViewMessage`/`BtnLeftMessage` + confirm stack quantity steppers.

Run: `cargo test -p jx2-app --test shop_session_tests --test storage_session_tests --test trade_session_tests --test stall_session_tests`
Expect: all economy session tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-ui/src/item_screen.rs` (owned by `SUBAGENT-03`), `crates/jx2-screens/src/host.rs`, `crates/jx2-protocol/**`.

## Done when
- [x] `S2C 0x31` luck/expire/stack/lingqi/suit & Gu/LingShi/Pet/Armory fields render in item tooltips and drive permissions
- [x] Repair preview displays real silver/copper cost instead of `"0"`; stack split, storage sort, equip-shop qty, stall messages, and lock ops are interactive
- [x] Scoped tests pass: `cargo test -p jx2-item --lib`, `cargo test -p jx2-item --test item_attribute_tests --test inventory_state_tests`, `cargo test -p jx2-app --test shop_session_tests --test storage_session_tests --test trade_session_tests --test stall_session_tests`, `cargo test -p jx2-screens --lib`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-item -p jx2-app -p jx2-screens --lib -- -D warnings` and `cargo fmt -p jx2-item -p jx2-app -p jx2-screens -- --check`
- [x] Sweep: repair preview `"0"` literal in `host/shop.rs` removed

## Log (one line per work session, maximum 5)
- 2026-12-15: Completed via Swarm (`exec-6-r` / `fix-6-1` `gemini-4-hydrogen-high`, `review-6-2` `gemini-4-neon-high` APPROVED).
