# RESEARCH Task Index: Post-FEAT-23 Parity Research Queue

- **Source Catalog:** [`docs/evidence/client-feature-gap-and-parity-catalog.md`](../../evidence/client-feature-gap-and-parity-catalog.md)
- **Process:** [`docs/06_RESEARCH_TASK_FRAMEWORK.md`](../../06_RESEARCH_TASK_FRAMEWORK.md)
- **Aggregate Counts:** Total: `31` | Completed: `31` | Closed (Invalidated/Resolved): `0` | In Progress: `0` | Planned: `0`

## Research Queue & Status

| Research ID | Priority | Title | Owned Unknowns | Target Feature(s) | Status | Depends On |
| :--- | :---: | :--- | :--- | :--- | :---: | :--- |
| [R-01](R-01.md) | `P0` | IBShop ("Ngự Các") End-to-End Parity | `U-GAP-1` | `FEAT-15`, `FEAT-05`, `FEAT-14` | `[x]` Completed | — |
| [R-02](R-02.md) | `P0` | Missing World-Entry Persistent HUDs, `KUiInteractiveBar` & `KUiRoleStatus` | `U-GAP-3` | `FEAT-15`, `FEAT-21` | `[x]` Completed | — |
| [R-03](R-03.md) | `P0` | Server-Driven UI & Multiplexed S2C Dispatch (`0x7a`, `0x28`, `0x32/0x07`, `0x7c`, `0x33`, `0x34`) | `U-GAP-2` | `FEAT-05`, `FEAT-16`, `FEAT-15` | `[x]` Completed | — |
| [R-04](R-04.md) | `P0` | Core UI & Session Stage-2 Integration Closure Sweep | — | `FEAT-15`, `FEAT-14`, `FEAT-13` | `[x]` Completed | — |
| [R-05A](R-05A.md) | `P0` | Legacy PAK UI Replacement for 14 Synthetic Screens & Missing PAK Hashes | `U-GAP-3` | `FEAT-15` | `[x]` Completed | R-05B |
| [R-05B](R-05B.md) | `P0` | `jx2-ui` `KWnd*` Widget Framework, Scroll/Popup/Tooltip & Layout Engine Parity | — | `FEAT-10` | `[x]` Completed | — |
| [R-06A](R-06A.md) | `P0` | Remaining S2C Opcodes, Opaque Tails & Multiplexed Sub-Tables | `U-GAP-4` | `FEAT-05` | `[x]` Completed | — |
| [R-06B](R-06B.md) | `P0` | Remaining C2S Opcodes, Action Sub-Tables & Orphaned Senders | `U-GAP-4` | `FEAT-05` | `[x]` Completed | — |
| [R-07](R-07.md) | `P1` | Enhancement, Bagua/LingShi, Gem, EquipFeed/Evolution, Suit & WeaponEffect | — | `FEAT-14`, `FEAT-15` | `[x]` Completed | — |
| [R-08A](R-08A.md) | `P1` | Life Skills, Crafting & Gathering Systems | — | `FEAT-14`, `FEAT-15`, `FEAT-16` | `[x]` Completed | — |
| [R-08B](R-08B.md) | `P1` | Merchant Shop, Repair, Trade, Stall, Storage, Auction & Offline Trade | — | `FEAT-14`, `FEAT-15`, `FEAT-16`, `FEAT-17` | `[x]` Completed | — |
| [R-09](R-09.md) | `P1` | Combat Modifiers, Extended Cast Costs, Skill Chaining, Traps, PK & Procedural Lua | — | `FEAT-13`, `FEAT-18` | `[x]` Completed | — |
| [R-10](R-10.md) | `P1` | World Entity Sync (`0x23..0x27`), `NpcDoing 13..=28`, Remote `KPlayer` & Tables | — | `FEAT-11`, `FEAT-12` | `[x]` Completed | — |
| [R-11](R-11.md) | `P1` | Character Progression Systems (Pet, Meridian, Fair, LeftPearl, Momentum, Collection, Charm, Gu) | `U-GAP-5` | `FEAT-11`, `FEAT-14`, `FEAT-15` | `[x]` Completed | R-06A |
| [R-12A](R-12A.md) | `P1` | Friends, Blacklist, Mail & Chat Systems | `U-GAP-5` | `FEAT-17`, `FEAT-15` | `[x]` Completed | R-06A, R-06B |
| [R-12B](R-12B.md) | `P1` | Guild (Tong), Party, Marriage & Master-Prentice Systems | `U-GAP-5` | `FEAT-17`, `FEAT-15` | `[x]` Completed | R-06A, R-06B |
| [R-13](R-13.md) | `P1` | Quests, Triggers, Dialogs, Bounty/Guides/Dice & Client Automation | — | `FEAT-16`, `FEAT-18`, `FEAT-15` | `[x]` Completed | — |
| [R-14](R-14.md) | `P1` | Map Search, Regional Links, Minimap Controls, Dynamic Obstacles & Pathfinding | — | `FEAT-12`, `FEAT-15` | `[x]` Completed | — |
| [R-15A](R-15A.md) | `P1` | Combat VFX, Trails, Lighting, Shadows, Weather & Environment Rendering | `U-GAP-6` | `FEAT-06`, `FEAT-07` | `[x]` Completed | — |
| [R-15B](R-15B.md) | `P2` | Cosmetics, DDS `.spr` Pipeline & 3D UI Preview Widgets | `U-GAP-6` | `FEAT-07`, `FEAT-10`, `FEAT-15` | `[x]` Completed | — |
| [R-16A](R-16A.md) | `P1` | Typography, Rich-Text Sprites, Clickable Links & CJK/GBK Fallback | `U-GAP-7` | `FEAT-08`, `FEAT-10` | `[x]` Completed | — |
| [R-16B](R-16B.md) | `P1` | Audio Director, Weather/Game Events, Volume Attenuation & Positional SFX | — | `FEAT-09`, `FEAT-15` | `[x]` Completed | — |
| [R-17](R-17.md) | `P1` | Lua 4.0 VM, `KLuaScript` Bindings, Shortcuts & `ScriptHostCommand` | `U-GAP-8` | `FEAT-18` | `[x]` Completed | — |
| [R-18A](R-18A.md) | `P2` | Startup/Video Screens, Auth Security (2FA/AntiPlug), Cipher Modes & Network Resilience | `U-GAP-8` | `FEAT-04`, `FEAT-15`, `FEAT-02` | `[x]` Completed | — |
| [R-18B](R-18B.md) | `P2` | VFS Precedence, `UiConfig.ini` / `config.ini` Persistence, IME & Cross-Platform Packaging | — | `FEAT-01`, `FEAT-02`, `FEAT-03`, `FEAT-19` | `[x]` Completed | — |
| [R-19](R-19.md) | `P1` | Economy, Item Lock, Storage Sort & Gather Drop-Weight Parity | `U-IB-1`, `U-1`, `U-2`, `U-3`, `U-22-109-2` | `FEAT-15`, `FEAT-14`, `FEAT-17`, `FEAT-05` | `[x]` Completed | — |
| [R-19B](R-19B.md) | `P1` | Follow-Up: Yinpiao S2C Sync, Item Lock Cursor Mode, Storage Sort Scope & Gather `0x80` Routing | `U-IB-1`, `U-1`, `U-2`, `U-3`, `U-22-109-2` | `FEAT-17`, `FEAT-14`, `FEAT-15`, `FEAT-05` | `[x]` Completed | - |
| [R-20](R-20.md) | `P1` | HUD 3v3 Countdown, `WeaponEffectActive` Wire State & `KUiWorldmap` Options Parity | `U-HUD-1`, `U-1`, `U-WMAP-1` | `FEAT-15`, `FEAT-05`, `FEAT-12`, `FEAT-07` | `[x]` Completed | — |
| [R-20B](R-20B.md) | `P1` | Follow-Up: HUD 3v3 Countdown Producer (S2C `0xaa`), `WeaponEffectActive` Toggle Vtable & `KUiWorldmap` Options | `U-HUD-1`, `U-1`, `U-WMAP-1` | `FEAT-15`, `FEAT-05`, `FEAT-12`, `FEAT-07` | `[x]` Completed | - |
| [R-21](R-21.md) | `P2` | Active Missing PAK-Backed `KUi*` Screens (`StrengthRank`, `Jbz`, `FloatMsgWnd`, `InformationTimeCount`, `StateChess`) | `U-SCR-1`..`U-SCR-4` | `FEAT-15`, `FEAT-05`, `FEAT-18` | `[x]` Completed | — |
| [R-21B](R-21B.md) | `P2` | Follow-Up: Active PAK-Backed `KUi*` Screens (`BtnRank` Target, `StrengthRank`/`Jbz` Opcodes, TimeCount INI & Triggers, `StateChess` Protocol) | `U-SCR-1a`, `U-SCR-1b`, `U-SCR-2a`, `U-SCR-2b`, `U-SCR-3a`, `U-SCR-3b`, `U-SCR-4a` | `FEAT-15`, `FEAT-05`, `FEAT-18` | `[x]` Completed | - |
