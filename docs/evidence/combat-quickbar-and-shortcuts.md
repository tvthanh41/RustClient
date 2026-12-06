# Evidence — Combat QuickBar and skill shortcuts

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Date:** 2026-11-27
- **Confidence:** observed client writer, UI command table and one saved profile. Derived division of QuickBar, skill shortcuts, and mouse entry handling. Full default profiles and server restore rules remain open.
- **Reproduce:** Set `$client = 'C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe'`. Run `Get-FileHash $client`; use `objdump -d -M intel --start-address=0x50ab00 --stop-address=0x50ab6a $client` and `objdump -s --start-address=0x8fbd90 --stop-address=0x8fbdb0 $client`.
- **Used by:** [TASK-13-16](../tasks/FEAT-13/Task-13-16.md), [TASK-13-17](../tasks/FEAT-13/Task-13-17.md)

The binary is the repository's canonical unpacked JX2-VIP-2022 repack. The saved profile documents one concrete binding set from the companion client tree.

## QuickBar wire and slot model

- The client writer at `0x0050ab00` sends a nine-byte record. The opcode is `0x29` at `+0`, the packed slot is four bytes at `+1`, and the signed entry ID is four bytes at `+5`. For bounded inputs, the packed slot is `(sub_param << 8) + (entry_type << 5) + (page << 3) + col` at `0x0050ab13..0x0050ab2f`. Rust already exposes this layout through `jx2_protocol::C2sSetQuickBar` with its field masks and dispatcher route.
- The entry clear route at `0x00417e37..0x00417e59` sends zero entry ID and type. The caller at `0x0041808f..0x004180b0` supplies type `4`, low 16 bits of the selected ID, page zero, selected column byte, and the original high bits as sub-parameter. Nearby callers at `0x00417ed4` and `0x00417f43` forward type, page, column, and selected IDs. These are assignment or clear requests, separate from the gameplay cast sender.
- The `KUiQuickBar` constructor at `0x0067a720..0x0067a82a` constructs arrays of eight main slots and three alternate bar instances. The layout loader uses `QuickBar`, `CurLine`, and `bar%d` at VAs `0x0088eb90`, `0x0088eba4`, and `0x0088eb9c`. It uses `ShortKeyNum_0` as a UI label template at `0x0067ace6..0x0067ae9d`.

## Skill actions and bindings

| Command | Name VA | Callback VA | Observed behavior |
| --- | --- | --- | --- |
| `ShortcutSkill(n)` | `0x0088b480` | `0x00641490` | Requires one Lua argument and routes to `0x00703e90`. |
| `DirectShortcutSkill(n)` | `0x0088b46c` | `0x00641510` | Requires one Lua argument and routes to `0x00703fc0`. |
| `ShortcutUseItem(n)` | `0x0088b45c` | `0x00641540` | Separate QuickBar entry-action command. |
| `ShortcutUseItemByPage(n, page)` | `0x0088b444` | `0x006415b0` | Separate command for an explicit QuickBar page. |

Both skill paths check the slot against `8` at `0x00703e96` and `0x00703fc6`, respectively. Skill bindings persist independently under keys formatted as `ShortcutSkill_%d` (string VA `0x008964b0`, readers/writers around `0x007039d5` and `0x00703a9a`). The binding-label lookup first searches `ShortcutSkill(%d)` then `DirectShortcutSkill(%d)` at `0x00704201..0x00704247`.

In the sampled `Client-2021-Offline-Original\UserData\0R0Se522fe415l6ed935b0e\UiConfig.ini` (47,954 bytes, SHA-256 `f7fd341ab49051df2ec7c3ebce9d74576f440a2af86f6cded9dbd846d5af8405`), the observed key mapping is:

| Keys | Saved actions | Source lines |
| --- | --- | --- |
| `Q W E A S D Z X C` | `ShortcutSkill(0)` through `ShortcutSkill(8)` | 75–83 |
| Number row `1` through `8` | `ShortcutUseItem(0)` through `ShortcutUseItem(7)` | 85–92 |
| `Shift + 1` through `Shift + 8` | `ShortcutUseItemByPage(0..7, 2)` | 93–100 |
| `Ctrl + 1` through `Ctrl + 8` | `ShortcutUseItemByPage(0..7, 3)` | 101–108 |
| `F1` through `F8` | Help, options, status, items, skills, friend, player name toggle, player life toggle | 56, 60–66, 69 |

Reproduce the saved mapping using `Get-FileHash` and `rg -n 'ShortcutSkill|ShortcutUseItem|AddCommand\("F[1-8]"'` on that file. The sampled profile demonstrates why the feature sketch's fixed function-key and number-row skill assignments would conflict with real bindings. Joins to the existing Rust input types are `jx2_app::InputPipeline`, `jx2_app::KeyCode`, and the world request owner `GameSession`.

## Coverage

- **U-13-16.1, TASK-13-16.** Identify the same-build login restore/echo paths and the complete mapping of item, skill, and mouse assignment types before extending parser or state ownership. The existing `0x29` codec can be exercised for the observed assign and clear payloads independently.
- **U-13-17.1, TASK-13-17.** Confirm the distinction between selecting and directly casting (downstream bridge commands), plus left/right target-versus-ground arbitration and UI event consumption. Follow the action callbacks to the cast admission seam before wiring a pointer or hotkey as a direct cast.
- **U-13-17.2, TASK-13-17.** Verify shipped defaults from the UI archive before treating the sampled per-profile mapping as the default for every install. Retain existing F3/F4/F5 UI command routing when deriving bindings.

## Addendum (2026-11-27)

- The same profile's lines 45–51 bind `LButton` to `Mouse_Action()`, `RButton` to `Mouse_Force1()`, `Shift + LButton` to `Mouse_Force0()`, `Shift + RButton` to `Mouse_Force1()`, `Ctrl + LButton` to `Mouse_Say()`, `Ctrl + RButton` to `Mouse_Menu()`, and `Alt + RButton` to `Mouse_Emote_Menu()`. At the command registration table `0x008fbce8..0x008fbd20`, the first, second, and third actions link to `0x00642c40`, `0x00642f10`, and `0x0066c470`. In this build `Mouse_Force0()` returns zero immediately. The ordinary left and forced-right handlers branch through separate UI/cursor/target gates before forwarding to the engine bridge. Reproduce with `objdump -s --start-address=0x8fbce8 --stop-address=0x8fbd20 $client` and `objdump -d -M intel` over the callback entries.
- The names encode two shortcut routes. The `DirectShortcutSkill` callback reaches `0x00703fc0`, which reads cursor location, resolves a hovered slot, writes binding identity and a mode flag, and clears identical bindings from sibling slots (`0x00703fd0..0x007040b2`). The `ShortcutSkill` path has a binding use branch at `0x00703f7d..0x00703fba` with no action for an empty binding. Occupied bindings dispatch through vtable slot `+0x34` with operation `7` or `5` from their mode flag. A call to `DirectShortcutSkill(n)` alone therefore supplies evidence of binding, and the downstream operation still requires tracing before assigning a cast or selection effect. This narrows U-13-17.1.

## Addendum (2026-11-27) — Skill selection and right-click arbitration

- `KCoreShell`'s constructor stores vtable `0x00860d84` at `0x0040aa31`; the vtable's `+0x34` method is `0x0040c4b0`. Dispatch at `0x0040c597` indexes the table at `0x0040e718` by `op - 1`. Ordinary shortcut operation 5 starts at `0x0040c97c` and uses setter `0x0048abf0` (player `+0x66a4/+0x66a8`). Operation 7 starts at `0x0040cae1` and uses setter `0x0048aca0` (player `+0x66a0/+0x66ac`). Both setters require a known learned entry and positive level no greater than the lookup result, then store the selected skill and level. Both operations with the shortcut argument level zero derive the current level via `0x004220a0` before calling the setter. The operation 5 type-25 exception calls `0x0049d170` with command `0x11` at `0x0040c9a2`. This resolves ordinary shortcut use versus selection while leaving the type-specific command outcome for the cast evidence.
- In the final world-action part of `Mouse_Force1`, `0x00643046..0x00643059` queries at the cursor via vtable `+0x24` (`0x0040ea60`). A hit supplies the returned target to core operation 3 at `0x00643063..0x00643073`. A miss passes the cursor coordinates to core operation 1 at `0x00643087..0x0064309a`. Operation 3 reads the selected skill/level via `0x00422c60/0x00422c80` and supplies the entity-target form to `0x0049ebd0` at `0x0040c925..0x0040c94c` for the ordinary skill branch. Operation 1 calls `0x00516bd0`, which maps the cursor coordinates and supplies the same command entry with the selected skill/level at `0x00516c3b..0x00516c8a`. These branches establish a shared selected-skill owner and two target forms. The left-button interaction and modifiers still need separate caller tracing under U-13-17.1.

Reproduce the dispatch selection with `objdump -s --start-address=0x860d84 --stop-address=0x860dbc $client` and `objdump -s --start-address=0x40e718 --stop-address=0x40e734 $client`. Use `objdump -d -M intel` on `0x0040c97c..0x0040cbbc`, `0x0048abf0..0x0048ad41`, `0x0064303b..0x006430ab`, and `0x00516bd0..0x00516c94`.

The normal left-button fallback keeps movement available. `Mouse_Action` sends cursor coordinates to `KCoreShell` vtable `+0x30` with operation 2 at `0x00642eda..0x00642ef7`. That method (`0x0040ae60`) indexes `0x0040c394` by `op - 2`. The operation 2 entry calls `0x00516ad0`, whose ordinary branch maps the coordinates and issues `0x0049ebd0` command 2 at `0x00516b7c..0x00516bb7`. That strengthens the existing click-to-move seam. Other left-button branches remain subject to U-13-17.1.

## Addendum (2026-12-06): Full Viewport Arbitration & Out-of-Range Chase (`TODO(FEAT-13-17-CHASE)`)

- **Used by:** TASK-21-05, TASK-21-08
- **Superseding detail:** [`docs/evidence/world-viewport-input-and-audio-wiring.md`](world-viewport-input-and-audio-wiring.md) §1 and [`docs/evidence/kobj-mana-pk-runtime-sync.md`](kobj-mana-pk-runtime-sync.md) §3 (`z_unpacked.exe`, `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`).
- **Left-click & right-click branches (`observed`):** `Mouse_Action` (`0x00642c40`) arbitrates picked-item drop -> `FindSelectNPC` (`relation & 0x0c` hostile left-skill attack, `relation & 0x40` 2s-throttled NPC talk, `relation & 0x01` stall) -> `FindSelectObj` (`vtable +0x1c`, pending ground `KObj` pickup) -> walkable ground click-to-move (`vtable +0x30`, op `2`). Left-hold (`0x006430b0`) repeats ground click-to-move; `Mouse_Force1` (`0x00642f10`) casts right-skill on picked NPC (`vtable +0x34`, op `2`) or ground (`op 1`).
- **Out-of-range attack chase (`observed`):** `0x0040c8df..0x0040c951` stores `pending_chase_target` (`[npc + 0xbc4]`) and `0x00590163..0x005903b1` approaches with `cmd = 2` while `dist_sq > threshold_sq` (`threshold = max(byte_12 << 5, byte_13 << 5) + 50`), then issues `Stand` (`cmd = 1`), targeted `Attack` (`cmd = 3`), and clears `[npc + 0xbc4] = -1`.
