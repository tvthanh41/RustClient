# Evidence: F5 Route Sync, Skill-Pad Layout, and Chat System Notifications

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; server `SO2GameSvrD_unpacked.bin` (SHA-256 prefix `ca9fb6ec`); `ServerFiles/enter_world.pcap` (19,540 B S2C stream, 246 `Standard4` frames); `update_c.pak`, `shiina.pak`, `ui.pak`, `settings.pak`
- **Date:** 2026-12-09
- **Confidence:** observed (disassembly, pcap bytes, PAK extraction); derived (Rust mapping at `HEAD b98ae60`)
- **Reproduce:** `objdump -d -M intel --start-address=0x004e2a90 --stop-address=0x004e2c58 z_unpacked.exe`; `objdump -d -M intel --start-address=0x00414990 --stop-address=0x00414bc0 z_unpacked.exe`; pcap S2C frame decode with `crates/jx2-net` framer.
- **Used by:** TASK-22-36A, TASK-22-36B, TASK-22-37A, TASK-22-37B

## 1. F5 shows one icon: `route` is overwritten by `camp`

| # | Claim | Location |
| :-- | :-- | :-- |
| 1 | `S2C 0x23` copies `+0x0a` (**route**, `0..=32`) to `KNpc+0xaa`, derives faction → `+0xab` (`0x00495fc0`), camp → `+0xac` (`0x00496230`). | `0x004e2a90..0x004e2c58` (`0x004e2bff..0x004e2c02`) |
| 2 | Only four writers of `KNpc+0xaa`: init `0x0049c07f`, `S2C 0x23` `0x004e2c02`, `S2C 0x24 +0x42` `0x004e3538`, route-change `0x005091cc`. | exe-wide scan |
| 3 | `S2C 0x25` (`flags1 & 7`, `0x004e4ea3..0x004e4eb8`) and `S2C 0x6d` (`flags.value3`, `0x004e4590..0x004e45a4`) write **attribute `0x9b`** (`call 0x00514520(0x9b,val,0)`), never `+0xaa`. | disasm |
| 4 | `KUiSkills` (`0x006d4d0e..0x006d4d40`) → `ICoreShell` vtable `+0x2c` (`0x00414990` case 0) copies `BYTE [KNpc+0xaa]` into `buf+0xc0` (`0x00414baa..0x00414bb4`), then indexes the 33-entry route table at `0x008fdbe8`. Route `11` = `技能树_丐帮净衣.ini` (hash `0xf2ac33c8`, `SkillNum=14`, `SkillBox_0..13` = ids `103..113, 2328..2330`); route `0/1` = `技能树_无路线.ini` (`0xdb793830`, `SkillNum=0`). | disasm, `update_c.pak` |
| 5 | `enter_world.pcap` Frame #6 `S2C 0x25` for local `dw_id=0xb52e`: `25 2e b5 00 00 b5 93 00 0f 62 01 64 00 10 10 00 00` → `flags1=0x1010`, `flags1 & 7 == 0`. Frame #1 carries 12× and Frame #3 2× `S2C 0x32 sub=0x03` (`32 03 <u16 id><u16 lvl>`); `0x004e7c88` is the only network caller of `KSkillList::SetLevel` (`0x0051a0a0`). | pcap |

Rust defect chain (observed): `crates/jx2-world/src/sync.rs` ~603/1741 stores `+0x0a` into `entity.camp`; ~1058-1060 `on_npc_pos_sync` overwrites `entity.camp = flags1 & 7` (→ `0`); ~1086 `on_npc_min_sync` overwrites with `flags.value3`; `crates/jx2-world/src/world.rs` ~950 `local_equip_context()` returns `route: entity.camp`; `crates/jx2-screens/src/host.rs` ~896-936 `sync_legacy_f5_route_layout` picks `0xdb793830` for route `0`; `crates/jx2-screens/src/host/skill_screen.rs` composes `0xc6f24499 + 0xdb793830 + 0xedd10ced` (`SkillBox_Jump`, `SkillId=20`) so only one icon (level `1`) draws. Collateral: F3 route text, `evaluate_equip_requirements`, `is_skill_in_active_route` (`skill_screen.rs` ~431), `request_learn_skill` (`game_session.rs` ~1976) all read the corrupted value. Learned-skill wire (`S2cPlayerAttrSync::learned_skill_delta`, `crates/jx2-protocol/src/player.rs` ~456; `LocalSkillRoster`, `crates/jx2-combat/src/roster.rs` ~16) matches the wire — not a defect.

## 2. F5 tab labels overflow

`0xc6f24499` (`update_c.pak`, 2,770 B): `BtnInfoPad_0..3` have `Width=57, Height=20, Top=30, Font=12, MultiLine=0` at `Left=5,60,115,170`; labels `Võ công`, `Sống`, `Mật tịch`, `Phó Mật tịch`; `[WndSubTitle]` has placeholder `$Text=Võ Đang Bút`. `0xdb793830` `[TxtSubTitle]`/`[Info]` omit `._WndType=` (treated as `WndWindow`, so the no-route text does not draw). Rust: `MainHead` lacks `CLIPS_CHILDREN` so `widget.clip` is `RectI::UNBOUNDED` (`crates/jx2-ui/src/tree/mod.rs` ~573-599); `emit_widget` emits label `UiTextCmd` with `scissor: widget.clip`, `multiline:false` (`crates/jx2-ui/src/render/draw_list.rs` ~640, 684-710); renderer neither wraps nor ellipsizes (`renderer.rs` ~431-451).

## 3. System notifications dropped (Issue #8)

All 318 callers of `CoreDataChanged(0x28)` (`0x0040a900 → 0x006336e0 → 0x00635abc → KUiMsgCentrePad::SystemMessageArrival 0x0066a710`) were traced against server emitters.

| Opcode | Server emitter | Wire | Client handler | Rust status |
| :-- | :-- | :-- | :-- | :-- |
| `S2C 0x5d` (Lua `Msg2Player`) | `LuaMsg2Player 0x00e3bd60..0x00e3be6f` → `0x0064fe6a` | fixed 135B: `+0` `0x5d`, `+1..+7` pad, `+7..+0x87` `char[128]` NUL TCVN3 | `0x004ecf00` → `0x004c00e0(pkt+7)` | **no variant, `RawUnknown`** |
| `S2C 0x66` | `0x00e3be70..0x00e3c28a` (`0x00e3bfdd`, `0x00e3c1dd`, `0x00f5a4a3`, `0x00f5a4cf`) | fixed 135B: `+1` u32 `0`, `+5` i16 param, `+7` `char[128]` | `0x004ecf30` → `0x004c0160(pkt+7, param)` | misnamed `NpcHurtSync`, no codec |
| `S2C 0x51` | `0x0064e25a` (38 callers), `0x0064d19e` | `[0x51,u32 wLen,i16 msg_id,NUL str]` | `0x004eb470` → `0x004bfa00(msg_id, pkt+7, 0)` for every id; extra quest update if `msg_id==0x21` | only `0x21` handled; pcap Frame #3 `51 07 00 00 00 dc 05 00` = `msg_id 1500` dropped |
| `S2C 0x98` | `0x0064e316` | `[0x98,u32 wLen,i16 msg_id,u16 cur,u16 max,NUL str]` | `0x004eb560` formats `"%s %d/%d"` → `0x004bfa00` | only `0x21` handled |
| `S2C 0x64` | `0x0064e3e4` (3 callers) | `[0x64,u32 wLen,i16 msg_id,NUL s1,NUL s2]` | `0x004eb710` → `0x004bfb50` (`sprintf` two `%s`) | misnamed `NpcAttackSync`, no codec |
| `S2C 0x3d sub 8`, `channel_id == 0xffffffff` | server broadcast | pcap Frame #5 (92B): sender `Chú ý`, channel `0xffffffff`, msg `Số liệu xếp hạng [3V3]Server Nguồn đã đổi mới` | `ChannelMessageArrival 0x00630803..0x00630863`: `cmp esi,0xffffffff` remaps to the subscribed GM/`[Hệ thống]` channel (type 4, id 0) or system room `0x00667390` | stored as `Channel{0xffffffff,"Chú ý"}` → renders `[CH] Chú ý:`; filtered out of `Hệ thống` tab |

- `0x004bfa00` resolves `msg_id` in `\settings\string_resource.txt` (`0x00457b40`, hash `0xd9b99a00`, 108 lines, ids `1..=1700`; `33="Tiến độ nhiệm vụ: Đã diệt %s"`, `1400="%s"`, `1500="%s"`, `1700="<color=Gold>%s <color>Lưu trữ thành công"`) and fires `CoreDataChanged(0x28)`: category `0` → chat, `1400..=1499` → category 2, `1500..=1599` → category 3.
- Rust: `GameSession` `ServerPacket::TaskProgressText`/`TaskProgressPacked` (`crates/jx2-app/src/game_session.rs` ~3266-3278) only test `msg_id == QUEST_PROGRESS_MSG_ID (0x21)` and never use `string_resources` (already loaded, `host.rs` ~2707 → `game_session.rs` ~443). `ChatStore::apply_chat_channel` (`crates/jx2-social/src/store.rs` ~131-140) maps only `sender.is_empty() && channel_id != TONG_CHANNEL_ID` to `System`; `ChatTabFilter::System` (`crates/jx2-social/src/grammar.rs` ~47-57) accepts only `System` or `GM_CHANNEL_ID (0)`.
- Already working: `S2C 0x42` (`S2cSystemMessageId`, 41 callers `0x0064e1fc`) and `S2C 0x28 msg_type=9` (`0x00652256`, 19 callers).

## 4. Unknowns

- **U-1** `S2C 0x3e` (`0x005e5fd0`, friend/online notice, seen 1× in pcap), `S2C 0x2a` (`0x004e5480`, death/revive notice) and `S2C 0x32/0x33` feedback notices (`0x004e79cb..0x004e7be3`, `0x004e9bb4`) also reach `CoreDataChanged(0x28)` but are out of scope; record as follow-up, not tasked.
- **U-2** Whether the GM channel is subscribed at the moment `channel_id == 0xffffffff` arrives is not observed; the remap must fall back to `System` source when it is not.

## Addendum (2026-12-09)

- **Correction to §1 row 4 (Location):** The `SkillNum=14` copy of `0xf2ac33c8` (`技能树_丐帮净衣.ini`) is located in `shiina.pak` (`off=0x241e156`, `usz=6985`), not `update_c.pak` (an older 11-skill copy resides in `ui.pak`, `off=0x70f4d`, `usz=6467`). `0xdb793830` (`技能树_无路线.ini`) is located in `ui.pak` (`off=0x7519c`, `usz=2037`).
