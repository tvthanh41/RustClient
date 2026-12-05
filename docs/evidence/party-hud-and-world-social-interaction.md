# Evidence: Party HUD Vitals (`S2C 0x39` Sub `12`), `KUiTeamOverview`, and World Stall/Player Interaction

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Archives:** `D:\Games\Volam\Client-2021-Offline-Original\data\shiina.pak` (`队伍一览信息.ini` hash `0x0fd376e4`, `3,617` B); `ui.pak` (`玩家交互动作界面.ini` hash `0xce713405`, `284` B)
- **Date:** 2026-12-05
- **Confidence:** observed (`z_unpacked.exe` disassembly + extracted PAK INIs); derived only in §4 Rust seam summary
- **Reproduce:** `C:\msys64\ucrt64\bin\objdump.exe -d --start-address=0x004bfe20 --stop-address=0x004bff0a "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"`
- **Used by:** [Task-17-05](../tasks/FEAT-17/Task-17-05.md), [Task-17-06](../tasks/FEAT-17/Task-17-06.md), [Task-17-10](../tasks/FEAT-17/Task-17-10.md)

---

## 1. `S2C 0x39` Sub `11` (`0x4eb094[12]`) Packed Teammate HP/Mana & Position Sync (Observed)

Resolves `party-guild-screen-contract.md` Party `U-1` (`+0x0e` byte previously skipped in `crates/jx2-protocol/src/social.rs:607`):

1. **Dual Handler Dispatch (`0x004eae84..0x004eaec1`):**
   - In `s2c_teamdata` (`0x004eac50`, jump table `0x004eb094`), `sub_cmd == 11` (`sub + 1 == 12`) executes **two** consumers on the exact same packet:
     1. `KPlayerTeam::UpdateMemberPos` (`0x004b0da0..0x004b0e53`): reads `u32 count` at `pkt + 0x06`, iterates `count` entries of **`11` bytes (`0x0b`)** at `pkt + 0x0a`, and writes `+0x05 u16 map_id`, `+0x07 u16 pos_x`, `+0x09 u16 pos_y`.
     2. `KProtocolProcess::s2cTeamMemberState` (`0x004bfe20..0x004bff0a`): iterates the same `count` 11-byte entries at `pkt + 0x0a`, extracts byte `+0x04` (`pkt + 0x0e + i * 11`), unpacks two 4-bit nibbles, and fires `CoreDataChanged(0x4e, &items[0], count)` (`0x004bfef2 -> 0x0040a900`).
2. **Exact 11-Byte Entry Wire Layout (`pkt + 0x0a + i * 11`):**

| Entry Offset | Packet Offset (`i=0`) | Type | Field | Verified Consumer |
| :---: | :---: | :---: | --- | --- |
| `+0x00` | `+0x0a` | `u32` | `dw_id` | `0x004b0ddb` & `0x004bfe8c` (`[item + 0x40]`) |
| `+0x04` | `+0x0e` | `u8` | `packed_vitals`: **`blood_step = byte >> 4`** (`0..=15`), **`mana_step = byte & 0x0f`** (`0..=15`) | `0x004bfea3..0x004bfed8` (`[item + 0x48]`, `[item + 0x4c]`) |
| `+0x05` | `+0x0f` | `u16` | `map_id` | `0x004b0e03` |
| `+0x07` | `+0x11` | `u16` | `pos_x` | `0x004b0e22` |
| `+0x09` | `+0x13` | `u16` | `pos_y` | `0x004b0e41` |

---

## 2. `KUiTeamOverview` (`0x0fd376e4`) Layout, Bar Math, and Click Actions (Observed)

Extracted from `\ui\第三版\队伍一览信息.ini` (`0x0fd376e4` in `shiina.pak`, `3,617` B) and disassembled at `0x0067cce0..0x0067d570`:

1. **Geometry & Slot Stride:**
   - `[Main]`: `Left=5, Top=36, Width=126, Height=228`; up to `7` non-local teammate slots (`[esi + 0xc4]`, vertical pitch `32` px: `[imgRole1..7]` at `Left=0, Top=6 + i*32, Width=97, Height=26`; `[Name1..7]` at `Left=28, Top=9 + i*32, Width=100, Height=12, Color=165,255,203`; `[Flag1..7]` leader flag at `Left=15, Top=3 + i*32, Width=13, Height=17`; `[HeadImgPos]` route icon `25x25` at `(0, 2)`).
   - `[Blood]`: `X=27, Y=19, W=58, H=5`. `[Mana]`: `X=27, Y=25, W=58, H=2`.
   - `[MateTips]`: `MemberTip=<color=green>%s<color><enter><color=yellow>%s<color><enter><color=yellow>%d chuyển %d cấp <color>`.
2. **Data Binding & Bar Width Formula (`0x0067cce0..0x0067d2e4`):**
   - `CDC 0x4d` (`0x00633197`) -> `UpdateData` (`0x0067d180`) -> `LoadMembers` (`0x0067cce0`): excludes self (`strcmp` at `0x0067cd60`), swaps leader to slot `0` (`0x0067d230`), seeds initial Blood/Mana step to full, and copies `route` (`+0x7ba`) and `level` (`+0x7bb`, rendered in yellow `0xffffff00` at `(x + 16, y + 18)`).
   - `CDC 0x4e` (`0x006331d9`) -> `UpdateMemberState` (`0x0067d290`): matches `dw_id` via `0x0067d080` and updates `[slot + 0x7b8] = blood_step` (`0..=15`) and `[slot + 0x7b9] = mana_step` (`0..=15`).
   - `PaintBar` (`0x0067d0b0..0x0067d140`): computes `missing_w = ((15 - step.min(15)) * W) / 15` (`imul 0x88888889; sar 3`), so **`fill_w = (u32::from(step.min(15)) * W) / 15`**.
3. **Click & Modifier Dispatch (`0x0067d460..0x0067d570`):**
   - **Plain `LeftClick` on teammate card (`0x0067d4a0 -> 0x0067d521`):** Calls `KUiPlayerBar::InputNameMsg(0, member_name, 1)` (`0x00675880`), pre-filling `"/<MemberName> "` in chat input.
   - **`Ctrl + LeftClick` on teammate card (`0x0067d52b -> 0x0067d150`):** Calls `g_pCoreShell->vtable[+0x34](2, -(member_dw_id as i32), 0)` (`0x0040c5b6`), resolving the teammate's AOI `KNpc` by `dw_id` (`0x004ef770`) and selecting/targeting them in world state when in range.

---

## 3. World Stall-Banner Hit-Test & Player Social Actions (`0x00676760`, `0x0040bc57`, Observed)

Resolves `trade-stall-screen-contract.md` `U-4`:

1. **`KCoreShell::OperationRequest` Stall Inspect Case (`0x0040c390[29] -> 0x0040bc57`):**
   - Looks up target `KNpc` (`0x00496b30`), closes conflicting shop/trade windows (`0x0050f290`), caches target `dw_id` in `0x00b85120`, and calls `0x0050f120(1, target_dw_id)` -> **`0x0050b940` (`C2S 0x44` `C2sStallViewStall`)**.
2. **World Click Hit-Testing (`KUiInteractiveBar::WndProc` `0x006767a0..0x00676890`):**
   - On `WM_LBUTTONDOWN` (`0x0201`), tests character body at `(x, y)` via `g_pCoreShell->GetTargetAtScreen` (`vtable+0x18`, mask `0x63fff`) -> `OperationRequest(0x3a, 0x06, target)`.
   - If body hit misses, tests overhead stall banners (`0x006386d0` -> `OperationRequest(0x3a, 0x13, &screen_pt)` at `0x0067681e..0x0067687c`), allowing direct `LeftClick` on a stalling player's golden overhead banner (`KNpcRes::PaintStall` `0x004f98d0`: font `12` px, `RGB(252, 198, 98)` `0x0ffcc662` at `z_offset`) to inspect their stall (`C2S 0x44`).
3. **Interactive Player Action Set (`KUiInteractiveBar` `0x00674c40..0x00674df0`, jump table `0x00674e08`):**
   - Exposes player-to-player actions via cursor flags (`0x0062db20` on `0x00b97e78`): `0x08000` (Trade -> `C2S 0x2b`), `0x10000` (Party Invite/Apply -> `C2S 0x2a`), `0x20000` (Follow), `0x400000` (Inspect Stall -> `C2S 0x44`), plus Whisper (`InputNameMsg` `0x00675880`). `KUiInteractiveBox` (`0xce713405`) provides the cancel-interaction button when a cursor mode is armed.

---

## 4. Rust Ownership Seam (Derived)

- `jx2-protocol` decodes `+0x0e` in `S2cTeamMemberPos` as `blood_step: u8` (`0..=15`) and `mana_step: u8` (`0..=15`); `jx2-world` stores them on `TeamSlot` (default `15` on join/snapshot); `jx2-app` projects `blood_step`, `mana_step`, and live AOI `level: Option<u8>` onto `PartyMemberView`.
- `jx2-world/src/nameplate.rs` computes deterministic `StallBanner` screen bounds on `OverheadOverlayDescriptor` so `ScreenHost` hit-tests overhead stall signs and stalling player bodies directly into `ScreenHost::inspect_stalling_entity(seller_dw_id)` (`C2S 0x44`), alongside a `Ctrl + RightClick` player context menu (`Whisper`, `Invite/Apply Party`, `Invite Trade`, `Inspect Stall`).
