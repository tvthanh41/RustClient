# Evidence: Life Skills, Crafting & Gathering Parity

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `SO2GameSvrD_unpacked.bin` — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`
- **Date:** 2026-12-16
- **Confidence:** `observed` (binary VAs, `.rdata`/PAK hashes, packet builders, Rust source anchors, `rg` caller counts) / `derived` (server handler wire layouts, intended runtime consumers) / `inferred` (UI consumer wiring pending `TASK-15-39`)
- **Reproduce:** `objdump -d -M intel --start-address=0x... --stop-address=0x... C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`; `objdump -d -M intel --start-address=0x... --stop-address=0x... SO2GameSvrD_unpacked.bin`; `rg -n "CraftCatalog|C2sBaGuaSuit|C2sItemCompose|C2sCatchLifeSkill|C2sSwordCollector|C2sComposeSilingMount|LEGACY_LIFE_SKILL_ICON_HASH|BntJiaoHu8|gathering_active" crates/`
- **Used by:** R-08A, TASK-14-14, TASK-15-39-01, TASK-15-39-02, TASK-15-39-03

---

## Section 1 — Claim Validation Matrix (5 Claims from `R-08A`)

| # | Claim (from `R-08A.md`) | Verdict | Precision correction / anchor |
| :---: | :--- | :--- | :--- |
| 1 | `CraftCatalog` loads 12 tables; `crafting.rs` reads only `recipes` + first `gather_skills` key (10 unwired) | **Confirmed** | `craft.rs:8-22, 140-201`; sole production consumer `host/crafting.rs` reads 2/12 tables (`recipes`, `gather_skills`); strictly **10/12** have 0 production readers |
| 2 | `BaguaCompose` duplicate hash; `LifeSkillIcon` load-only | **Confirmed** (major overlap & global nuance) | `crafting.rs:206` duplicate `0x4A58_3615` already tasked in `TASK-15-36` (`R-05A`, Step 1); `0x2af9_7e06` IS live as F5 Tab 1 (`KUiLiveSkill`, `skill_screen.rs:25`, `host.rs:1298,1303-1308`), so `crafting.rs:35,162,365` is a dead duplicate load |
| 3 | `BntJiaoHu8` & F5 LifeSkill -> `ComposeItem`; 4 sub-screens unreachable | **Confirmed** (`R-02`/`R-04` overlaps) | `BntJiaoHu8` already removed/hidden by `TASK-15-27` (`R-02`); F5 rebind owned by `TASK-13-20` (`R-04`); `NewGather`, `BaguaCompose`, `SwordCollector`, `ComposeMount` unreachable (`CraftingUiState` lacks `on_open_ui`; `OPEN_TARGET_TABLE` gaps) |
| 4 | Crafting sends hardcode `params: [0; 4]` | **Partially Confirmed** | **Only** `0x58` `C2sBaGuaSuit::Sub2` hardcodes `params: [0; 4]` (`crafting.rs:255-261`, `enhance.rs:495-502`); `0x2e` & `0x51` match legacy builders; `0x59/0x5a/0x61/0x62` are 1-byte unit packets |
| 5 | `BtnStopGather` local-only | **Confirmed** | `crafting.rs:327-328,456-460` clears `gathering_active` locally with no C2S packet; `gathering_active` is display-only; legacy `KUiNewGather` uses `OperationRequest(0x2a, 0, 1)` start / `(0x18, 0, 0, 0)` stop / `(0x07, 0, 0, 1)` close |

### Claim 1 — `CraftCatalog` 12 tables vs 2 read

**Verdict: Confirmed** (`observed`).

- `CraftCatalog` (`crates/jx2-item/src/craft.rs:8-22, 140-201`) loads **12** tables.
- Sole production consumer is `crates/jx2-screens/src/host/crafting.rs`, which reads only **2** tables:
  - `recipes` at `crafting.rs:141,228,472-478,593` (plus `recipe(id)` at `:228,593`).
  - `gather_skills` at `crafting.rs:144,581` (minimum key selection + name display).
- Helper methods `recipes_for_skill` (`craft.rs:210`) and `compose_price_for_index` (`craft.rs:218`) have **0** callers.
- Strictly **10/12 tables** have **0** production readers: `compose_skills`, `compose_types`, `gather_tools`, `gather_maps`, `compose_prices`, `compose_rates`, `siling_base_items`, `siling_chances`, `siling_chance_descs`, `siling_materials`.
- `parity_enhance_craft_tests.rs:107-124` asserts non-empty load on real PAKs, but that is a test, not a production consumer.

### Claim 2 — `BaguaCompose` duplicate hash & `LifeSkillIcon` load-only

**Verdict: Confirmed (with major overlap & global nuance)** (`observed`).

- `crafting.rs:206` (`CraftingUiState::preferred_hashes_for`) passes `(BAGUA_COMPOSE_PANEL_HASH, BAGUA_COMPOSE_PANEL_HASH)` (`0x4A58_3615`) and never loads `0x14f2_0c20` (`\ui\第三版\八卦-合成.ini`) — **already tasked in `TASK-15-36` (`R-05A`, Step 1)**. Note dual-ownership of `0x14f2_0c20` (`LEGACY_BAGUA_COMPOSE_ENH_HASH`) between `enhance.rs` and `crafting.rs`.
- `LEGACY_LIFE_SKILL_ICON_HASH = 0x2af9_7e06` (`\ui\第三版\生活技能.ini`) is loaded and unused inside `crafting.rs:35,162,365`; **however**, `0x2af9_7e06` **IS** already opened in production as F5 Tab 1 (`KUiLiveSkill`) via `skill_screen::LEGACY_F5_LIVE_SKILL_HASH` (`skill_screen.rs:25`, `host.rs:1298,1303-1308`). Thus `crafting.rs:35,162,365` is a dead duplicate load to prune.

### Claim 3 — `BntJiaoHu8` & F5 LifeSkill -> `ComposeItem` (4 sub-screens unreachable)

**Verdict: Confirmed (with `R-02`/`R-04` overlaps)** (`observed`).

- `BntJiaoHu8` (`world_huds.rs:24,41,53`) -> `Open([[crafting]])` -> `ComposeItem` — **already removed/hidden by `TASK-15-27` (`R-02`)** because legacy `BntJiaoHu8` is `DummyWnd=1` at `(19,15)` beneath `BntStateChess`.
- F5 `KUiLiveSkill` buttons (`skill_screen.rs:48,674-678`) all bind `Open("crafting")` — `TASK-13-20` (`R-04`) rebinds them to `resolve_live_skill_recipe_open` (`:1242-1270`), which still targets `"crafting"` without branching gather vs compose or forwarding `(skill_type, skill_id, level)`.
- `NewGather`, `BaguaCompose`, `SwordCollector`, and `ComposeMount` are **all unreachable** in live play:
  - `CraftingUiState` does not implement `on_open_ui` (dropping `S2cOpenUiSync` `0x0c` `UpgradeSwordCollectorEquipment.ini` and `0x10` `ComposeMount.ini` + `0x0f` fallthrough).
  - `"gather"` / `"newgather"` are absent from `script_bridge.rs:230-235` `OPEN_TARGET_TABLE` despite `crafting.rs:406` matching them.
  - `"compose"` (`script_bridge.rs:229`) routes to `Enhance` instead of `Crafting`.

### Claim 4 — Crafting sends hardcode `params: [0; 4]`

**Verdict: Partially Confirmed** (`observed` / `derived`).

- **`0x58` `C2sBaGuaSuit::Sub2`** (`crafting.rs:255-261` & `enhance.rs:495-502`): **YES** — hardcodes `params: [0; 4]` (`Sub0`/`Sub1` never emitted). Client builder `z_unpacked.exe 0x0050c450` (66 B `0x42`) proves wire layout: `[0x58, 0x02, pad/reserved:u32, arg1..arg4:4*u32 (+6..+21), item_ids:10*u32 (+26..+65)]`.
- **`0x2e` `C2sItemCompose`**: **NO** — uses `selected_recipe_id as u16` & `craft_count`; matches `z_unpacked.exe 0x00507e40` (`((arg2 << 16) | arg1)`) and server `0x00669114`.
- **`0x51` `C2sCatchLifeSkill`**: **NO** — uses `C2sCatchLifeSkill::catch(selected_gather_skill_id)` -> `[0x51, op:u32, skill_id:u32]`, matching `z_unpacked.exe 0x005085e0` & server `0x006695de` -> Lua `OnCatchLifeSkill`; **but** `selected_gather_skill_id` has no UI selector so it is pinned to the minimum key (`crafting.rs:144-146`).
- **`0x59/0x5a` `SwordCollectorUpgrade/Clean`** (server `0x0066b712`/`0x0066b778`) and **`0x61/0x62` `ComposeSilingMountBegin/Cancel`** (server `0x0066b7de`/`0x0066b844`): **NO** — all four are verified 1-byte zero-payload unit packets.

### Claim 5 — `BtnStopGather` local-only

**Verdict: Confirmed** (`observed` / `derived`).

- `crafting.rs:327-328,456-460` clears `gathering_active` locally without sending any C2S packet, and `gathering_active` is display-only (never ticks or drives `KUiComposeProgress`/`KUiGatherProgress`).
- Legacy `KUiNewGather` (`z_unpacked.exe 0x006cb4a0` polls `GetGameData(0x26)` to toggle `BtnStartGather +0x3518` vs `BtnStopGather +0x378c`):
  - `0x006c9574` calls `OperationRequest(0x2a, 0, 1)` to start.
  - `0x006c9656` calls `OperationRequest(0x18, 0, 0, 0)` to stop.
  - `0x006ca0d9` calls `OperationRequest(0x07, 0, 0, 1)` on close.
- Verified dispatch detail (`observed`):
  - `OperationRequest(0x2a, 0, 1)` (`0x0040ae60` case `0x2a` -> `0x0050bd80(0x26, 1)`) encodes 6-byte `C2S 0x26` sub `0x26` param `1`.
  - `OperationRequest(0x18, 0, 0, 0)` (`0x0041e560` case `0x18` -> `0x00422ce0(local_npc, 0)`) and `OperationRequest(0x07, 0, 0, 1)` (case `0x07` -> global `0x009be670 = 1`) mutate local gather/UI state without a direct C2S packet.
- Progress bar boundary: `KUiGatherProgress` (`0xcef6_b2cb`) is mount-channel only; `KUiComposeProgress` (`0x0d8e_fa20`) is persistently spawned by `TASK-15-29` (`R-02`) with `ScreenHost::set_compose_progress` awaiting `R-08A` producer wiring.

---

## Section 2 — `CraftCatalog` 12-Table Coverage Matrix & Crafting Wire Contract Table

### 2.1 `CraftCatalog` 12-table coverage matrix (`crates/jx2-item/src/craft.rs`)

| # | Constant & VFS path | Rust field (`CraftCatalog`) | Production reader(s) | Status |
| :---: | :--- | :--- | :--- | :--- |
| 1 | `SKILLS_COMPOSE_TAB_PATH` — `\settings\skill\skills_compose.txt` | `compose_skills: HashMap<u32, ComposeSkillDef>` | 0 | **Unwired** |
| 2 | `SKILLS_COMPOSE_TYPE_TAB_PATH` — `\settings\skill\skills_compose_type.txt` | `compose_types: HashMap<u32, String>` | 0 | **Unwired** |
| 3 | `SKILLS_GATHER_TAB_PATH` — `\settings\skill\skills_gather.txt` | `gather_skills: HashMap<u32, GatherSkillDef>` | `crafting.rs:144-146` (min key), `:581` (name) | Read |
| 4 | `GATHER_TOOL_TAB_PATH` — `\settings\skill\gather_tool.txt` | `gather_tools: Vec<GatherToolDef>` | 0 | **Unwired** |
| 5 | `GATHER_MAP_INI_PATH` — `\settings\skill\gather_map.ini` | `gather_maps: Vec<GatherMapEntry>` | 0 | **Unwired** |
| 6 | `COMPOSE_RECIPE_TAB_PATH` — `\settings\skill\compose\recipe.txt` | `recipes: Vec<CraftRecipeDef>` + `recipes_by_id: HashMap<u32, usize>` | `crafting.rs:141-143`, `:228`, `:472-478`, `:593` | Read |
| 7 | `COMPOSE_PRICE_TAB_PATH` — `\settings\item\composeprice.txt` | `compose_prices: Vec<u32>` | 0 (`compose_price_for_index` `:218` has 0 callers) | **Unwired** |
| 8 | `COMPOSE_RATE_TAB_PATH` — `\settings\item\composerate.txt` | `compose_rates: Vec<Vec<u32>>` | 0 | **Unwired** |
| 9 | `SILING_MOUNT_BASEITEM_TAB_PATH` — `\settings\item\compose\siling_mount_baseitem.txt` | `siling_base_items: Vec<SilingMountBaseItem>` | 0 | **Unwired** |
| 10 | `SILING_MOUNT_CHANCE_TAB_PATH` — `\settings\item\compose\siling_mount_chance.txt` | `siling_chances: HashMap<ItemKey, u32>` | 0 | **Unwired** |
| 11 | `SILING_MOUNT_CHANCE_DESC_TAB_PATH` — `\settings\item\compose\siling_mount_chance_desc.txt` | `siling_chance_descs: Vec<(u32, String)>` | 0 | **Unwired** |
| 12 | `SILING_MOUNT_MATERIAL_TAB_PATH` — `\settings\item\compose\siling_mount_material.txt` | `siling_materials: Vec<SilingMountMaterial>` | 0 | **Unwired** |

- Totals: **2/12 tables read**, **10/12 tables unwired**; helper methods `recipes_for_skill` (`craft.rs:210-215`) and `compose_price_for_index` (`craft.rs:218-220`) have 0 callers. All 12 load optionally in `CraftCatalog::from_vfs` (`craft.rs:157-201`; missing file -> empty).

### 2.2 Crafting C2S wire contract table (7 packets)

| Opcode | Rust codec (`crates/jx2-protocol/src/item.rs`) | Client builder (`z_unpacked.exe`) | Server handler (`SO2GameSvrD`) | Wire layout | Hardcode verdict |
| :--- | :--- | :---: | :---: | :--- | :--- |
| `0x2e` `ItemCompose` | `C2sItemCompose` (`:3345`, Fixed 5 B) | `0x00507e40` (`((arg2 << 16) | arg1)`) | `0x00669114` | `[0x2e, param_lo:u16 (recipe_id), param_hi:u16 (count)]` | **No** — `crafting.rs:219-224` uses `selected_recipe_id as u16` + `craft_count` |
| `0x51` `CatchLifeSkill` | `C2sCatchLifeSkill` (`:3215`, Fixed 9 B) | `0x005085e0` | `0x006695de` -> Lua `OnCatchLifeSkill` | `[0x51, op:u32 (=1), skill_id:u32]` | **No** — `C2sCatchLifeSkill::catch(selected_gather_skill_id)`; `selected_gather_skill_id` pinned to min key (no UI selector) |
| `0x58` `BaGuaSuit` (`Sub2`) | `C2sBaGuaSuit::Sub2` (`:3583`, Fixed 66 B) | `0x0050c450` (66 B `0x42`) | `0x0066b57a` | `[0x58, sub=2, reserved_02:u32 (+2..+6), arg1..arg4:4*u32 (+6..+21), reserved_16:u32 (+22..+25), item_ids:10*u32 (+26..+65)]` | **YES — hardcoded `params: [0; 4]`** at `crafting.rs:255-261` & `enhance.rs:495-502`; `Sub0`/`Sub1` never emitted |
| `0x59` `SwordCollectorUpgrade` | `C2sSwordCollectorUpgrade` (`:3683`, Fixed 1 B) | `0x005d8060` | `0x0066b712` | `[0x59]` (1-byte zero-payload unit packet) | **No** — unit packet |
| `0x5a` `SwordCollectorClean` | `C2sSwordCollectorClean` (`:3713`, Fixed 1 B) | — (unit codec) | `0x0066b778` | `[0x5a]` (1-byte zero-payload unit packet) | **No** — unit packet |
| `0x61` `ComposeSilingMountBegin` | `C2sComposeSilingMountBegin` (`:3743`, Fixed 1 B) | — (unit codec) | `0x0066b7de` | `[0x61]` (1-byte zero-payload unit packet) | **No** — unit packet |
| `0x62` `ComposeSilingMountCancel` | `C2sComposeSilingMountCancel` (`:3773`, Fixed 1 B) | — (unit codec) | `0x0066b844` | `[0x62]` (1-byte zero-payload unit packet) | **No** — unit packet |

---

## Section 3 — Cross-Task Boundaries & Ownership

| Subject | Owning task / research | Notes |
| :--- | :--- | :--- |
| `BntJiaoHu8` -> `Open([[crafting]])` (`world_huds.rs:24,41,53`) | `TASK-15-27` (`R-02`) | Already removed/hidden (`DummyWnd=1` at `(19,15)` beneath `BntStateChess`); no `FEAT-15` change needed in `TASK-15-39`. |
| `KUiComposeProgress` HUD spawn + `ScreenHost::set_compose_progress` | `TASK-15-29` (`R-02`) | Persistent PAK HUD (`0x0d8e_fa20`); `TASK-15-39` only wires the producer (`CraftingUiState::compose_progress` -> `set_compose_progress`). `KUiGatherProgress` (`0xcef6_b2cb`) is mount-channel only. |
| F5 `KUiLiveSkill` button split (`TabPage_1_btnBaseSkill1` / `btnSkill1..4`) | `TASK-13-20` (`R-04`) | Rebinds scripts + `resolve_live_skill_recipe_open`; `TASK-15-39` consumes `LiveSkillRecipeOpen` `(skill_type, skill_id, level)` and branches gather vs compose. |
| `crafting.rs:206` duplicate `(BAGUA_COMPOSE_PANEL_HASH, BAGUA_COMPOSE_PANEL_HASH)` & overlay removal | `TASK-15-36` (`R-05A`, Step 1) | Fixes `preferred_hashes_for` to open `0x14f2_0c20` (`LEGACY_BAGUA_COMPOSE_ENH_HASH`, dual-owned with `enhance.rs`) and removes synthetic overlay. |
| Lua `Open(...)` parsing (`S2C 0x28/08`, 70-entry table) | `TASK-16-07` (`R-03`) | Owns Lua `Open(...)` target parsing; **no new `FEAT-16` task needed**. |
| `OpenUiSync 0x0c` (`UpgradeSwordCollectorEquipment.ini`) | `TASK-15-39` (`CraftingUiState`), **not** `TASK-15-38` (`EnhanceUiState`) | `TASK-15-38` owns the 13 enhance/Bagua/epurate/knife-stone IDs (`0x00, 0x02..=0x05, 0x07..=0x09, 0x0b, 0x12..=0x15`); `TASK-15-39` owns `0x0c` + `0x0f` fallthrough + `0x10` (`SwordCollector` / `ComposeMount`). |
| `enhance.rs:495-502` `C2sBaGuaSuit::Sub2 { params: [0; 4] }` | `TASK-15-38` (`R-07`, `EnhanceUiState`) | `TASK-15-39` fixes `crafting.rs:255-261` only; `EnhanceUiState` belongs to `TASK-15-38`. |
| `C2S 0x26/0x26` typed sub-opcode registry | `TASK-05-21` (`R-06B`) | `TASK-15-39` emits the 6-byte frame via existing `C2sNotify::new(0x26, 1)` for legacy `OperationRequest(0x2a, 0, 1)`. |
| `LEGACY_LIFE_SKILL_ICON_HASH` (`0x2af9_7e06`) | Already live (`skill_screen.rs:25`, `host.rs:1298,1303-1308`) | `crafting.rs:35,162,365` is a dead duplicate load to prune in `TASK-15-39`. |

## 2026-12-28 Addendum — TASK-15-39-01 implementation

- The user directed execution on the clean, `main`-derived `feat/TASK-15-39-01` branch. The task’s historical branch name identifies the original feature plan.
- The routing tests use the installed client VFS to initialize `WorldSimulation` and `GameSession` through the public APIs used by `parity_hooks_tests.rs`. The integration tests register fallback panel layouts through `world_item_layouts()` and inject encoded server packets through `GameSession::feed_network_frame`. The F5 unit test supplies a synthetic `CraftCatalog` and omits the VFS from `ParityModuleCtx` so crafting selection is independent of the installed skill tables.

## 2026-12-28 Addendum — TASK-15-39-01: Baseline sibling-test exception

- **Decision:** Accept 2 pre-existing `system_huds_parity_tests` failures as documented baseline exceptions; do not hold `TASK-15-39-01` or fix `KUiLoading` on this branch.
- **Alternatives considered:** (1) hold the task until `TASK-15-48-05` remediates `KUiLoading` and rebase; (2) fix the out-of-scope `KUiLoading` guard here; (3) accept documented baseline exceptions with 100% of owned/affected behavior passing.
- **Rationale:** `anti_enthrallment_switches_stage_buttons_tip_and_click_message` (`system_huds_parity_tests.rs:856`) and `notice_func_zone_gates_buttons_by_map_id_and_dispatches_open` (`:1301`) fail identically on clean baseline `067fb91b` via the `TASK-15-48-02` `enter_legacy_economy_world`/`KUiLoading` cached-`VfsFailure` click-blocking regression. Neither overlaps `TASK-15-39-01`'s ACs, STOP gates, or Pre-flight (no `world_huds.rs`/`AntiEnthrallment`/`NoticeFuncZone` changes); 14/16 tests in that suite pass, including all crafting/opensync-adjacent tests, and the `3v3`/`topscore` dispatches are covered by `script_bridge_tests` (6/6) and `parity_hooks_tests` (13/13). Matches the `TASK-10-20-03` and `TASK-14-15-02` precedents. `KUiLoading` remediation stays tracked separately (`TASK-15-48-05`) before Feature Review / full workspace gate.
## 2026-12-28 Addendum — TASK-15-39-02: Unspecified Bagua/ComposeMount text bindings & legacy progress test assertions

- **Decision:**
  - `BaguaCompose` `txtDescription` keeps `status_banner` (`self.status_banner.as_deref().unwrap_or("Ready")`), matching `TASK-15-36-01` and existing live behavior.
  - `BaguaCompose` `txtLinqi` renders neutral `"Linqi: N/A"` because `CraftDisplaySnapshot`/`CraftCatalog` carry no Lingqi value and no spec defines one.
  - `BaguaCompose` `txtNeedMoney` renders `format!("Need: {}", snap.compose_price.unwrap_or(0))` using the snapshot's existing `compose_price` field.
  - `ComposeMount` `txtRuleDesc` renders `status_banner` (`self.status_banner.as_deref().unwrap_or("Ready")`) so status feedback remains visible after `txtChanceContent` takes structured chance text.
  - Existing unit test assertions in `crafting.rs` (~lines 1463–1467, 1521–1533) that checked the temporary `COMPOSE_PROGRESS_PANEL_HASH` open are updated per `TASK-15-39-02` Step 2.2 to assert `state.compose_progress().is_some()` after `SCRIPT_CRAFT_CONFIRM`, `COMPOSE_PROGRESS_PANEL_HASH` not opened, and `compose_progress().is_none()` once reset to idle; the vacuous `COMPOSE_PROGRESS_PANEL_HASH` loop is removed.
- **Alternatives considered:** (1) leave `txtLinqi`, `txtNeedMoney`, and `txtRuleDesc` unwritten (leaves stale/empty `$Text` on promoted `WndText` widgets); (2) introduce new Bagua Lingqi data tables (out of scope for `TASK-15-39-02` and unverified in evidence); (3) keep temporary `COMPOSE_PROGRESS_PANEL_HASH` test assertions (contradicts Step 2.2 removal).
- **Rationale:** Preserves non-empty `$Text` on promoted PAK `WndText` widgets without inventing unverified gameplay tables, keeps live status-banner visibility, and aligns unit tests with `TASK-15-29-02`/`TASK-15-39-02` Step 2.2.
