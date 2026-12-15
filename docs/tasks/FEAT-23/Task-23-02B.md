# TASK-23-02B: [SUBAGENT-02] Implement Enhancement, Bagua/Gem Socketing, Crafting, IBShop & `C2S 0x51`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 5h — stop and re-plan before exceeding 7h
- **Depends on:** TASK-23-02A
- **Evidence:** [docs/evidence/parity-audit-gameplay-configs-and-lua.md](../../evidence/parity-audit-gameplay-configs-and-lua.md) §1.2, §3.2; [docs/evidence/parity-audit-ui-screens-and-widgets.md](../../evidence/parity-audit-ui-screens-and-widgets.md) §1

## Goal
Load the missing enhancement, Bagua/Lingshi, gem, suit, weapon-effect, crafting/gather, and IBShop `\settings\*` tables into `jx2-item`, wire `C2S 0x51 CatchLifeSkill` & `C2S 0x2c..0x33, 0x50, 0x58..0x5a, 0x61..0x62` actions, and implement the enhancement, crafting, and IBShop screens in `host/{enhance,crafting,ib_shop}.rs`.

## STOP — report back, do not improvise, if:
- Any `\settings\item\*` or `\settings\skill\compose\*` table uses an unlisted AES key or missing column mapping not in `XxConfig`.
- `KUiIbPreview` 3D dressing room requires modifying `role_preview.rs` (owned by `SUBAGENT-06`) instead of calling its public preview API.

## Pre-flight
1. `git status` clean; `TASK-23-02A` is Completed.
2. Confirm `host/enhance.rs`, `host/crafting.rs`, and `host/ib_shop.rs` stubs exist from `TASK-23-00C`.

## Steps
### Step 1 — `crates/jx2-item/src/{catalog.rs,attributes.rs,shop_catalog.rs}` (+ new `enhance.rs`/`craft.rs` in `jx2-item/src/`)
1. Load armor/accessory enhancement tables (`\settings\item\enhance\*_enhance.txt`), Bagua/Lingshi (`ba_gua_*`, `lingshiattr.txt`, `stonelim.txt`, `epurate_*`), Gems (`item_gem.txt`, `common_enhance_*`), Suits (`suit_name.txt`, `suit_attribute.txt`), `magicdesc.ini`, and `\settings\weaponeffect\*.txt`.
2. Load Life-Skill gather & recipe tables (`\settings\skill\{skills_compose,skills_gather,gather_tool,compose\recipe}.txt`, `composeprice.txt`, `composerate.txt`) and IBShop tables (`\settings\item\{ib.txt,ibsort.ini}`, `vip_card.txt`).

Run: `cargo test -p jx2-item --test item_catalog_tests --test item_attribute_tests --test shop_catalog_tests`
Expect: all new table parsers load and validate cleanly.

### Step 2 — `crates/jx2-app/src/shop.rs` & `crates/jx2-screens/src/host/{enhance.rs,crafting.rs,ib_shop.rs}` + `crates/jx2-item/tests/parity_enhance_craft_tests.rs`
1. Enable Coin/IB currency purchases in `shop.rs` (removing `CoinCurrencyUnsupported` failure when coin balance covers price) and wire `C2S 0x51 CatchLifeSkill` + crafting/enhance C2S packet builders.
2. Implement `KUiEnhanceItem`/`KUiBesetItem`/`KUiBaguaCompose`/`KUiEquipRecycle` (`host/enhance.rs`), `KUiComposeItem`/`KUiComposeProgress`/`KUiNewGather` (`host/crafting.rs`), and `KUiIbFrame`/`KUiIbMainButton` (`host/ib_shop.rs`), plus tests in `crates/jx2-item/tests/parity_enhance_craft_tests.rs`.

Run: `cargo test -p jx2-item --test parity_enhance_craft_tests`
Expect: enhance, Bagua, craft, and IBShop tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/{host.rs,role_preview.rs}`, `crates/jx2-app/src/game_session.rs`, `crates/jx2-protocol/**`.

## Done when
- [x] Enhance, Bagua, Gem, Suit, WeaponEffect, LifeSkill recipe/gather, and IBShop tables load from VFS (`ItemCatalog` / new `jx2-item` modules)
- [x] `C2S 0x51 CatchLifeSkill` and item enhance/socket/craft/IBShop flows are wired end-to-end via `host/{enhance,crafting,ib_shop}.rs`
- [x] Test `parity_enhance_craft_tests` passes in `crates/jx2-item/tests/parity_enhance_craft_tests.rs`
- [x] Scoped tests pass: `cargo test -p jx2-item --lib`, `cargo test -p jx2-item --test parity_enhance_craft_tests --test item_catalog_tests --test shop_catalog_tests`, `cargo test -p jx2-app --test shop_session_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-item -p jx2-app -p jx2-screens --lib -- -D warnings` and `cargo fmt -p jx2-item -p jx2-app -p jx2-screens -- --check`
- [x] Sweep: `CoinCurrencyUnsupported` no longer blocks valid IB/coin shop items

## Log (one line per work session, maximum 5)
- 2026-12-15: Completed via Swarm (`exec-7-r` / `fix-7-1` `gemini-4-hydrogen-high`, `review-7-2` `gemini-4-neon-high` APPROVED).
