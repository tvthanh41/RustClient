# Evidence: Client Automation Census, `PickNearest` (`C2S 0x26/0x03`), Rust API Mapping, and FEAT-18 Reconciliation

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; plus all 28 `.exe`/`.dll` binaries in `D:\Games\Volam\Client-2021-Offline-Original` (including `autovl2.exe` — 1,783,808 B — SHA-256 `eb2a727cf98573d36818557c6403b9a87af1203fd5ac68f71e438634f3ca99ed`, and `vautologs.dll` — 532,992 B — SHA-256 `2cbb499e472269579dae3b93427fc0c701ef4881de547389326070c2f739bfed`)
- **Date:** 2026-12-05
- **Confidence:** observed for multi-encoding binary scans, `PickNearest` -> `C2S 0x26/0x03` disassembly, and current Rust crate APIs; derived for server-protocol anti-bot risk rules and FEAT-18 task reconciliation.
- **Reproduce:** Python multi-encoding byte scan (ASCII + UTF-16LE + GBK + TCVN3) + `objdump -p` across `z_unpacked.exe` and all 28 binaries in `Client-2021-Offline-Original`; `C:\msys64\ucrt64\bin\objdump.EXE -d -M intel --start-address=0x00641170 --stop-address=0x00641198` and `--start-address=0x0040bb63 --stop-address=0x0040bc25` and `--start-address=0x0059001a --stop-address=0x00590160 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`.
- **Used by:** [TASK-18-05](../tasks/FEAT-18/Task-18-05.md), [TASK-18-08](../tasks/FEAT-18/Task-18-08.md)

## 1. Legacy Client Automation Census Across All 29 Binaries (Q5)

To satisfy `REVERSE_ENGINEERING_WORKFLOW.md` §6 (negative-result double-check), `z_unpacked.exe` and all 28 `.exe`/`.dll` binaries in `D:\Games\Volam\Client-2021-Offline-Original` were scanned by **Method 1** (exact byte/regex scans across ASCII, UTF-16LE, GBK, and TCVN3) and **Method 2** (`objdump -p` export/import symbol inspection plus `Open()` jump-table and RTTI vtable disassembly):

1. **Observed 0-hit result:** `AutoEat`, `AutoPotion`, `AutoDrink`, `AutoHeal`, `AutoPick`, `AutoLoot`, `AutoAttack`, `KUiAuto`, `挂机`, `自动吃药`, `自动喝药`, `自动拾取`, and `自动打怪` returned **0 hits** across all 29 binaries in both methods.
2. **Observed false-positive dispositions in `z_unpacked.exe`:**
   - `'AutoPlay'` (`VA 0x0094eeed`, `0x009633c8`, `0x009636c0`): TCVN3 **anti-bot** strings — anti-autoplay CAPTCHA countdown (`"cơ hội trả lời câu hỏi chống autoplay..."`), autoplay-flagged item lock (`"...sử dụng autoplay mà có, hiện đang bị khóa lại"`), and player bot-report notice (`"%s cáo buộc bạn sử dụng autoplay.!"`, paired with `C2S_GamePlugAnti = 0x49`).
   - `Open("neigua")` (`0x008fbba0` index `30`, string at `0x0088b7d8`): Jump-table slot `[0x0064bff4 + 30*4]` targets **`0x0064bfe7`**, the immediate return epilogue (`xor eax, eax; ret`) — a dead stub.
   - `.?AVKAIClientAutoFightEmei@@` (`TypeDescriptor 0x008fa599`, vtable `0x0087965c`, ctor `0x0058f530`): `KAIBase` summoned-companion AI controller parameterized with skill IDs `0x4c` (`76`) and `0x4e` (`78`), not a player automation loop.
   - `BtnTrusteeship` (`0x00892edb`) / `KUiOfflineTrade` (`0x008fd827`): UI widgets for server-side offline EXP / offline stall (`Ủy thác`).
3. **Observed external bot in client folder:** `autovl2.exe` (MFC app containing `VAutoPartyDlg`, `VAutoRescueDlg`, `VAutoReviveDlg`, `vautopk.dat`, UTF-16LE `"Tự động"`) and `vautologs.dll` (`CvAutoLog`, `API_HOOKING_DETECTED`) are standalone third-party automation binaries shipped in the offline repack folder, confirming that auto-potion/auto-grind lived outside the official game client.

## 2. Single-Key `PickNearest()` (`Space`) Wire Path (Q5)

Unlike continuous auto-loot, single-press nearest-item pickup **is** built into `z_unpacked.exe` and bound to `Space` in `\Ui\autoexec.lua`:

1. `PickNearest` (`0x00641170..0x00641197`): verifies `g_pCoreShell != NULL` (`ds:0x00b8d37c`) and `0x00638300() != 0`, then invokes `g_pCoreShell->OperationRequest(0x1c, 0, 0)` (`vtable 0x00860d84 + 0x30 = 0x0040ae60`).
2. `KCoreShell::OperationRequest` case `0x1c` (`[0x0040c394 + (0x1c - 2)*4] -> 0x0040bb63..0x0040bc20`): calls `KObjSet::FindNearestObj` (`0x00510710`, radius `0x64 = 100`, scanning the player's local `KRegion` and 8 neighbor regions `[region + 0x98 + i*4]`), then stores `obj_dw_id = KObj[obj_idx].m_nID` (`stride 0x7e8`) into `[KPlayer + 0xbbc]` and `obj_idx` into `[KPlayer + 0xbc0]`.
3. `KPlayer` pickup step (`0x0059001a..0x0059015b`): walks toward the ground object (`0x005900e8: call 0x0049ebd0`, `NpcCommand = 2`) when out of reach, and once in reach transmits **6-byte `C2S_Notify` (`0x26`) sub-opcode `0x03`** (`0x005900ef..0x00590103`: `[0x26, 0x03, obj_dw_id: u32 LE]`) and zeroes `[KPlayer + 0xbbc]` / `[KPlayer + 0xbc0]`.

## 3. Existing Rust API Mapping and Server-Protocol Risks (Q5)

| Capability | Existing Rust API / Seam | Current Readiness & Server-Protocol Risk |
| :--- | :--- | :--- |
| Local HP% check | `WorldEntity.life_percent: u8` (`crates/jx2-world/src/entity.rs`, updated by `S2C 0x23`, `0x25`, `0x26` in `sync.rs`) | **Ready.** Safe read-only client state. |
| Local MP% check | `S2cPlayerNormalSync.mana` (`+0x2b`) / `field_27` (`+0x27`) decoded in `jx2-protocol`, but **not** tracked on `WorldState` across `S2C 0x32`/`0x33` (`game_session.rs` `TODO(FEAT-13-05-MANA)`, `actor_mana: None`) | **Blocked (`U-18-2`).** Auto-MP must stay disabled/no-op until ongoing MP sync is verified and wired. |
| Bag / QuickBar potion use | `GameSession::request_use_bag_item(&mut self, item_id: u32) -> bool` (`game_session.rs`, emits `C2sUseItem` = `C2S 0x26/0x02` for `ROOM_BAG` usable items) + `GameSession.quickbar` (`jx2-combat`) | **Ready with mandatory rate-limit.** Server runs anti-autoplay heuristics (`C2S 0x49` / CAPTCHA `0x0094eeed`). Must default to **disabled**, enforce `>= 500 ms` cooldown between `C2S 0x26/0x02` sends, and suppress when dead, stalling, trading, or bag-sorting. |
| Nearest hostile target (`auto-target`) | `WorldState` entity iteration + `WorldEntity::mps_pos()` + `WorldState::evaluate_relation` returning `RelationOutcome::Raw(RelationRaw(0x8))` (`game_session.rs`) | **Ready.** Updating `selected_entity` locally sends **0 packets**; zero server-ban risk when kept client-local (no automatic `C2S 0x23`/`0x24` attack spam). |
| Ground pickup (`PickNearest` / `auto-loot`) | Wire request is `C2S 0x26/0x03` (`6` B), **but** `S2cOpcode::ObjAddSync` (`0x2c`) .. `ObjRemove` (`0x2f`) are unparsed stubs (`jx2-protocol/src/dispatcher.rs`) and `jx2-world` has no `KObj` table | **Blocked (`U-18-3`).** Sending `C2S 0x26/0x03` with unverified/guessed `obj_dw_id` is a severe protocol-violation risk. Expose `GameSession::request_pick_nearest_obj() -> bool` returning `false` (0 packets) until `S2C 0x2c..0x2f` `KObj` state lands. |

## 4. Reconciliation of `FEAT-18-LUA-AND-AUTOMATION.md` Proposed Tasks (Q6)

| Feature-doc task | Reality check | Final FEAT-18 task allocation |
| :--- | :--- | :--- |
| **18.1** `mlua` sandbox (`jx2-script`) | Valid core goal, but legacy VM is **Lua 4.0** (126 exports in `LuaLibDll.dll`, not 27), requiring Lua 4.0 stdlib/syntax normalization + VFS `Include` + no-op client `Import`. | **[TASK-18-01](../tasks/FEAT-18/Task-18-01.md)** (`crates/jx2-script`: VM sandbox, memory/instruction caps, Lua 4.0 compat shim, VFS `Include`). |
| **18.2** UI Lua bindings (`jx2-ui/src/lua_bridge.rs`) | `OpenWindow`/`CloseWindow`/`PlaySound` do **not** exist in `z_unpacked.exe`; real UI/shortcut API is the 111-entry `0x008fbce8` table (`AddCommand`, `Open`, `Switch`, `Focus`, `Shortcut*`, `PickNearest`, etc.), and `jx2-screens` (not `jx2-ui`) owns `ScreenHost` + `GameSession`. | Split cleanly by layer: **[TASK-18-02](../tasks/FEAT-18/Task-18-02.md)** (`ShortcutRegistry`, `AddCommand`/aliases, `[ScriptAuto]` INI codec, command queue in `jx2-script`) + **[TASK-18-04](../tasks/FEAT-18/Task-18-04.md)** (`ScreenHost` `script_bridge.rs` + `drain_scripts()` wiring). |
| **18.3** `KShortcutKeyCentre` & `SmartEsc` (`jx2-input` — crate does not exist) | Default hotkeys in `FEAT-18` doc were wrong; persistence is `UiConfig.ini` `[ScriptAuto]`, not `config.ini`; **`SmartEsc` is already implemented** in `DawnUiShell::smart_esc` + `ScreenHost::handle_input_inner`. | **Drop standalone `SmartEsc` implementation.** Wire `Open("system")` to `ScreenHost`'s existing Esc routine in **[TASK-18-04](../tasks/FEAT-18/Task-18-04.md)**, and wire `/` command/alias dispatch + `Space -> PickNearest` in **[TASK-18-05](../tasks/FEAT-18/Task-18-05.md)**. |
| **18.4** Automation hooks (`jx2-game` — crate does not exist) | Legacy client has **no** built-in bot; `jx2-app` owns `GameSession`. Auto-HP + client-only nearest-hostile target are safe opt-in QoL; auto-MP (`U-18-2`) and `C2S 0x26/0x03` pickup (`U-18-3`) must be gated. | **[TASK-18-03](../tasks/FEAT-18/Task-18-03.md)** (`crates/jx2-app/src/automation.rs` + `GameSession` opt-in debounced HP potion, hostile target selector, and gated `request_pick_nearest_obj` seam) + **[TASK-18-05](../tasks/FEAT-18/Task-18-05.md)** (`ScreenHost` `/auto` toggle & tick integration). |

## 5. Open Unknowns

- **U-18-2** — Ongoing local player MP (`cur_mana` / `max_mana`) attribute IDs in `S2C_PlayerAttrSync` (`0x32`) and `S2C_PlayerAttr2Sync` (`0x33`) are not yet projected onto `WorldState` (`game_session.rs` `TODO(FEAT-13-05-MANA)`). Owned by [TASK-18-05](../tasks/FEAT-18/Task-18-05.md) as an explicit guard: do not synthesize MP% or send MP-potion `C2S 0x26/0x02` packets until `0x32`/`0x33` mana sync is wired.
- **U-18-3** — Ground object spawn/state/removal decoders (`S2C 0x2c..0x2f` `ObjAddSync`..`ObjRemove`) and `WorldState` `KObj` storage (`sizeof(KObj) == 0x7e8` at `0x0040bbf9`) are unimplemented (`TODO(FEAT-12-OBJECTS-MISSILES)`). Owned by [TASK-18-05](../tasks/FEAT-18/Task-18-05.md) / [TASK-18-08](../tasks/FEAT-18/Task-18-08.md) as a hard protocol-safety guard: `request_pick_nearest_obj()` must return `false` and emit zero `C2S 0x26/0x03` packets until authoritative `KObj` state exists.

## Addendum (2026-12-05)

- **Verified Rust API details for `TASK-18-05` (`jx2-app` / `jx2-world`):**
  1. `QuickBarState` (`crates/jx2-combat/src/quickbar.rs`) uses **0-based pages `0..=3`** (`QUICKBAR_PAGES = 4`, page `0` = main bar `1..8`, pages `2`/`3` = Shift/Ctrl bars), and `GameSession::handle_quickbar_sync` (`game_session.rs:3487-3506`) stores bag/equip items with **`entry_type == 5`** and `entry_id = item_id as i32`.
  2. `GameSession::local_player_stall_state(&self)` returns `Option<u8>`, and `GameSession::is_local_player_trade_busy(&self)` (`game_session.rs:3972`) checks only stall/death, **not** an active trade window; active trade suppression must explicitly check `matches!(self.trade.stage(), TradeStage::Active { .. })` (`crates/jx2-app/src/trade.rs:22`).
  3. `WorldState` selects entities via `WorldState::select_entity_by_dw_id(&mut self, dw_id: u32) -> bool` (`crates/jx2-world/src/world.rs:676`); there is no `set_selected_entity` method.
- **Task decomposition update:** FEAT-18's initial 5-task split was divided into 8 smaller atomic tasks (`TASK-18-01` through `TASK-18-08`) so every task is executable by Hydrogen Medium or Hydrogen High in one pass: VM sandbox (`18-01`), Lua 4.0 compat (`18-02`), pure-Rust `ShortcutRegistry`/`[ScriptAuto]` (`18-03`), `ShortcutRuntime` Lua bindings (`18-04`), `jx2-app` automation (`18-05`), `jx2-screens` `script_bridge` (`18-06`), `ScreenHost` hotkey/`RunScript`/Esc wiring (`18-07`), and `/command`/`PickNearest`/`/auto` integration (`18-08`).

## Addendum (2026-12-06)

- **`usable.txt` `(genre == 1, detail == 0)` HP-potion census (observed):** Inspecting `D:\Games\Volam\Dev2021\Client2021\settings\item\usable.txt` (`89,307` bytes, SHA-256 `07bafdb8d437056a1d4a4d27aeb9e692df59b4d0a5a75f1fda821a662f39d43e`; companion to `update_c.pak` `0x6c24f7da` in [item-template-catalog.md](item-template-catalog.md)), there are **187** rows with `(genre = 1, detail = 0)`. Checking 0-based effect columns `7, 9, 11, 13` (1-based cols `8, 10, 12, 14`):
  - Only **48** rows carry a life-restoring attribute (`state_life_restore_per8f`, `state_life_per_per8f`, or `imme_life_percent_add`), e.g. `(1,0,1..=6)` HP potions and `(1,0,12..=16)` dual HP+MP potions.
  - **139** rows have **no HP-restore attribute**, including pure MP potions `(1,0,7..=11)` (`state_neili_restore_per8f` / `state_neili_per_per8f`), wound cures `(1,0,17..=26)` (`state_cure_outside_wound` / `state_cure_inside_wound`), antidotes `(1,0,27..=30)` (`state_poison_damage_poi_dec`), and PK stat/immunity/invincibility pills.
  - Therefore, filtering solely on `genre == 1 && detail == 0` misclassifies 139 non-HP items (including MP potions blocked by `U-18-2`) as HP potions; auto-HP must require `ItemTemplate::restores_life()` derived from `usable.txt` cols `7, 9, 11, 13` (used by [TASK-18-05-01](../tasks/FEAT-18/Task-18-05-01.md)).
- **`ShortcutUseItemByPage(slot, page)` page indexing correction (`0x00679420..0x0067944c`):** Disassembly of `0x00679440..0x0067944c` (`lea ecx, [eax - 1]; cmp ecx, 3; ja ...`) proves Lua's `ShortcutUseItemByPage(slot, page)` takes a **1-based** page (`1..=4`) and subtracts `1` to obtain the 0-based `QuickBarState` page (`0..=3`). Thus `Shift+1..8` (`page = 2`) targets 0-based page `1`, and `Ctrl+1..8` (`page = 3`) targets 0-based page `2` (refining the 2026-12-05 addendum note).

## Addendum (2026-12-06): Resolution of `U-18-2` (Local Mana) and `U-18-3` (`S2C 0x2c..=0x2f` `KObj` Sync)

- **Used by:** TASK-21-01, TASK-21-04, TASK-21-05
- **Superseding detail:** [`docs/evidence/kobj-mana-pk-runtime-sync.md`](kobj-mana-pk-runtime-sync.md) §1–§2 (`z_unpacked.exe`, `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`).
- **`U-18-2` resolved (`observed`):** Neither `S2C 0x32` (`0x004e7850`) nor `S2C 0x33` (`0x004e9740`) carries local mana. Initial local `life_max` (`+0x1f`), `life` (`+0x23`), `mana_max` (`+0x27`), `mana` (`+0x2b`), and `stamina` (`+0x31`) arrive in `S2C 0x23` (`0x004e2c70..0x004e2da7`), and authoritative live updates arrive in **`S2C 0x34` (`NpcTagValueSync`, `0x005087b0`)** via tags `0x10`/`0x11` (`max_life`), `0x12`/`0x13` (`life`), `0x14`/`0x15` (`max_mana`), `0x16`/`0x17` (`mana`), `0x18` (`max_stamina`), and `0x19` (`stamina`).
- **`U-18-3` resolved (`observed`):** Exact `KObj` wire layouts and sizes (`g_nProtocolSize` offset `0x004f7638`) verified for `S2C 0x2c` (`ObjAddSync`, VarU32 min 33B, `0x004e5e10`), `S2C 0x2d` (`ObjSyncState`, Fixed 6B, `0x004e6040`), `S2C 0x2e` (`ObjSyncData` client refresh, VarU32 min 33B, `0x004e6140` — not a trap-only packet), and `S2C 0x2f` (`ObjRemove`, Fixed 6B, `0x004e6350`), plus `KObjSet::FindNearestObj` (`0x00510710` -> `0x00510d70`, filtering `kind == 2 || 3` by Manhattan distance) and `0x00590000..0x0059015e` (`<= 200` MPS Euclidean emits `C2S 0x26/0x03`, `> 200` MPS approaches).
