# FEAT-17: Chat Channels, Parties, Guilds & World Trading/Stall Interactions

| Field | Value |
| :--- | :--- |
| **Feature ID** | `FEAT-17` |
| **Phase** | Phase 4 — Core Gameplay Systems |
| **Complexity** | Medium / High (decomposed into 10 Hydrogen-ready tasks) |
| **Owning / Modified Crates** | `crates/jx2-social`, `crates/jx2-protocol`, `crates/jx2-world`, `crates/jx2-app`, `crates/jx2-screens` |
| **Depends On** | `FEAT-04` (Networking & Protocol), `FEAT-11` (World Entities & Nameplates), `FEAT-14` (Inventory & Item Templates), `FEAT-15` (Legacy UI Host & Baseline Social Panels), `FEAT-16` (NPC Dialog & `S2C 0x28` Framing) |
| **Task Index** | [`docs/tasks/FEAT-17/INDEX.md`](../tasks/FEAT-17/INDEX.md) |
| **Evidence** | [`chat-commands-itemlinks-and-news.md`](../evidence/chat-commands-itemlinks-and-news.md), [`party-hud-and-world-social-interaction.md`](../evidence/party-hud-and-world-social-interaction.md), [`guild-roster-and-board-contract.md`](../evidence/guild-roster-and-board-contract.md), [`chat-screen-contract.md`](../evidence/chat-screen-contract.md), [`party-guild-screen-contract.md`](../evidence/party-guild-screen-contract.md), [`trade-stall-screen-contract.md`](../evidence/trade-stall-screen-contract.md), [`overhead-nameplate-and-stall-draw.md`](../evidence/overhead-nameplate-and-stall-draw.md) |

---

## 1. Overview & FEAT-15 Baseline

`FEAT-15` established the foundational `crates/jx2-social` crate (`ChatStore`, `PartySocialState`, `GuildStore`), `GameSession` trade/stall state machines (`TradeSessionState`, `SellerStallState`, `BuyerStallState`), and baseline UI panels (`KUiMsgCentrePad` + `KUiPlayerBar`, `KUiTeamManage`, `KUiTeamOverview`, `KUiTongManageMain` summary, `KUiTrade`, `KUiStallManage`, `KUiStall`).

`FEAT-17` completes the end-to-end multiplayer social and economy gameplay loop by closing every deferred binary contract (`U-1..U-7`) and wiring all remaining runtime producers and UI/world interaction seams across four pillars:

1. **Multichannel Chat Grammar, Item Links, System Strings, News Marquee, and Overhead Bubbles:**
   - Slash/prefix input routing (`KUiPlayerBar::OnSend`, `0x00676f30`): `/TargetName msg` whispers (`C2S 0x71 sub 0x07`), `&Alias msg` channel routing (`0x00673310`, plus `#` Team and `!` Guild convenience prefixes), GM channel `?`/`[gm]` guard (`0x00677151`), and the 10-slot recent-whisper target ring (`+0x5150`).
   - Legacy `0x181bce67` (`消息集合面板_右.ini`) 5-tab filtering (`Tổng hợp`, `Mật`, `Hệ thống`, `Môn phái`, `Bang phái`), legacy RGB channel colors, per-channel `SendMsgInterval` rate limits (`Nearby 3s`, `Team 1s`, `World/Faction/Tong/Union 10s`, `GM 15s`, `City` read-only), and `Ctrl + LeftClick` on sender names to prefill `/SenderName ` (`0x0066b3a4 -> 0x00675880`).
   - Client rich-text item links (`<item=g,d,p>[Name]</item>`, `0x0089ac18`, `0x0074598a`): `Ctrl + LeftClick` on an item in F4/F3 inserts its template tag into chat input; clicking `<item=g,d,p>` in the chat log displays its `ItemCatalog` tooltip.
   - Localized system message lookup from `\settings\string_resource.txt` (`0xd9b99a00`, `0x00457b40`) for `S2C 0x42` (`S2cSystemMessageId`) and `S2C 0x28` (`msg_type == 9`, while `0` Talk and `1` Say remain NPC dialog), plus top-of-screen scrolling news marquee (`KUiNewsMessage`, `0xffdaff4f`, `0x00671ab0`) driven by `S2C 0x28` `msg_type == 2..=4` (`0x004bff10 -> CDC 0x29`).
   - Overhead chat bubbles (`KNpcRes::PaintChatBubble`, `0x004f91c0`) above AOI speakers on `Nearby` (`[Gần]`) chat arrival (`0x006308a2`), suppressing the normal nameplate stack until the bubble expires.

2. **Party HUD Vitals (`S2C 0x39` Sub `11` / `0x4eb094[12]`) & Teammate Interactions:**
   - Unpack byte `+0x0e` of each 11-byte entry in `S2C 0x39 sub 11` (`0x004eae84 -> 0x004bfe20 -> CDC 0x4e`) into 4-bit `blood_step` (`byte >> 4`, `0..=15`) and `mana_step` (`byte & 0x0f`, `0..=15`) alongside `(map_id, pos_x, pos_y)`.
   - Render `KUiTeamOverview` (`0x0fd376e4`, `0x0067cce0..0x0067d570`) Blood (`58x5`) and Mana (`58x2`) bars (`fill_w = (step * 58) / 15`), teammate level badge, `[MateTips]` tooltip, `LeftClick` whisper prefill (`/Name `), and `Ctrl + LeftClick` AOI target selection (`0x0040c5b6`).

3. **Guild (`Bang Hội`) Member Roster, Rule/Notice Boards, `BaseInfo` Metrics, and Bulk Event Log:**
   - Complete `S2C 0x62` (`CTongRetProcessor`, `0x005a1fb0`) decoding for `sub 0x28` (`BaseInfo` numeric fields including `txtTongCash` and `txtLiveness`), `sub 0x05` (`95`-byte member roster pages across ranks `1..=6`), `sub 0x06` (guild rule text), `sub 0x07` (guild notice/post text), `sub 0x08` (two-step `S3Relay` list ready -> automatic `C2S 0x48 sub 0x06` pull), `sub 0x32` (`MemberLiveness`), and `sub 0x34` (`20 x 260`-byte bulk event log via `C2S 0x48 sub 0x1d`), paired with `C2S 0x48` read queries (`0x03`, `0x04`, `0x05`, `0x06`, `0x1d`).
   - Wire `KUiTongManageMain` (`0xf428b83a`) + `KUiTongMemberListPad` (`0xc568dd1f`) tabs: Member Roster list with column sorting (`BtnName`, `BtnLevel`, `BtnTitle`, `BtnFaction` / Contribution), online-only filter (`BtnOnLine`), 60-second `BtnRefresh` guard, click-to-whisper, read/edit Rule & Notice boards, and 20-entry Event History tab.

4. **World Stall Banner Hit-Testing & Player Target Social Menu:**
   - Expose projected screen bounds for `StallBanner` in `jx2-world/src/nameplate.rs` (`KNpcRes::PaintStall`, `0x004f98d0`) so `LeftClick` on a stalling player or their golden overhead stall sign in the world canvas dispatches `ScreenHost::inspect_stalling_entity` (`C2S 0x44`, `0x006767a0..0x00676890 -> 0x0040bc57`) and opens `KUiStall`.
   - Provide a `Ctrl + RightClick` player social context menu (`KUiInteractiveBar` / `KUiInteractiveBox`, `0x00674c40`) on AOI players with `Whisper`, `Invite Party` / `Apply Party`, `Invite Trade`, and `Inspect Stall` (enabled when `stall_state != 0`).

---

## 2. Architecture & Single-Source-of-Truth Invariants

1. **Zero Duplicate Entity State:**
   - Local and remote guild identity (`tong_name`, `tong_title`, `tong_name_id`, `tong_figure`, `tong_flag`) and stall state/banner (`stall_state`, `secondary_name` via `entity_stall_banner`) live exclusively on `WorldEntity` in `crates/jx2-world`.
   - Party membership, leader ID, loot mode, `(map_id, pos_x, pos_y)`, and `(blood_step, mana_step)` live exclusively on `WorldState.local_team` (`LocalTeamState` / `TeamSlot`), projected read-only into `PartyPanelView`.
2. **Server-Authoritative Economy & Social Mutations:**
   - Outbound chat, party, guild, trade, and stall actions never optimistically mutate delivered chat history, roster membership, guild boards, inventory rooms, or `SilverLedger` balances before the corresponding `S2C` frame arrives.
   - Server-confirmed NO-OP guild stubs (`C2S 0x48` subs `0x11` dismiss, `0x16`/`0x17` city resource transfer) remain disabled (`GuildActionError::Unsupported`) and emit zero packets.
3. **Crate Layering:**
   - `jx2-protocol`: pure wire codecs (`EncodePacket` / `DecodePacket`) and TCVN3 <-> UTF-8 string conversion.
   - `jx2-world`: `TeamSlot` vitals, `WorldEntity` transient `ChatBubbleState`, and `OverheadOverlayDescriptor` (`ChatBubbleDescriptor` + `StallBanner` hit rect).
   - `jx2-social`: pure state stores (`ChatStore`, `PartySocialState`, `GuildStore`), prefix parser, tab filters, per-channel rate limits, and roster sorting/filtering.
   - `jx2-app`: `GameSession` packet orchestration (`StringResourceTable`, `NewsMarqueeState`, two-step guild relay pull, nearby bubble trigger).
   - `jx2-screens`: `ScreenHost` input routing, legacy/synthetic widget rendering, item-link preview tooltip, news marquee overlay, overhead bubble draw, stall banner hit-test, and player social popup.
