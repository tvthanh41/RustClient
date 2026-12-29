# FEAT-17 Task Index — Chat Channels, Parties, Guilds & World Trading/Stall Interactions

[Master index](../MASTER_TASK_INDEX.md) · [Feature specification](../../features/FEAT-17-CHAT-AND-SOCIAL.md)

| Total | Completed | In Progress | Planned |
| ---: | ---: | ---: | ---: |
| 24 | 24 | 0 | 0 |

| Task | Title | Complexity / Target Model | Status | Depends on |
| --- | --- | --- | --- | --- |
| [TASK-17-01](Task-17-01.md) | Implement chat prefix grammar, channel cooldowns, and tab filters | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-17-02](Task-17-02.md) | Wire `string_resource.txt` system messages and `S2C 0x28` news marquee | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-17-01](Task-17-01.md) |
| [TASK-17-03](Task-17-03.md) | Wire chat tabs, whisper UX, item links, and news marquee UI | `[Complexity: High]` (`Hydrogen - High`) | `[x]` Completed | [TASK-17-01](Task-17-01.md), [TASK-17-02](Task-17-02.md) |
| [TASK-17-04](Task-17-04.md) | Implement Nearby overhead chat bubbles | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-17-01](Task-17-01.md), [TASK-17-03](Task-17-03.md) |
| [TASK-17-05](Task-17-05.md) | Decode and project party vitals and level in `S2C 0x39` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-17-06](Task-17-06.md) | Render `KUiTeamOverview` vitals bars, tooltips, and HUD clicks | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-17-03](Task-17-03.md), [TASK-17-04](Task-17-04.md), [TASK-17-05](Task-17-05.md) |
| [TASK-17-07](Task-17-07.md) | Add guild roster, rule/notice board, and bulk event codecs | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | — |
| [TASK-17-08](Task-17-08.md) | Wire `GuildStore` roster, rule/notice boards, and two-step relay pull | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-17-01](Task-17-01.md), [TASK-17-07](Task-17-07.md) |
| [TASK-17-09](Task-17-09.md) | Wire `KUiTongManageMain` member list, rule/notice boards, and event tabs | `[Complexity: High]` (`Hydrogen - High`) | `[x]` Completed | [TASK-17-03](Task-17-03.md), [TASK-17-06](Task-17-06.md), [TASK-17-08](Task-17-08.md) |
| [TASK-17-10](Task-17-10.md) | Wire world stall-banner hit-testing and player social menu | `[Complexity: High]` (`Hydrogen - High`) | `[x]` Completed | [TASK-17-03](Task-17-03.md), [TASK-17-04](Task-17-04.md), [TASK-17-06](Task-17-06.md), [TASK-17-09](Task-17-09.md) |
| [TASK-17-01-01](Task-17-01-01.md) | Support multi-word `&Alias` channel names and aliases in `parse_chat_input` | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-17-01](Task-17-01.md) |
| [TASK-17-03-01](Task-17-03-01.md) | Wire `ChatPanelView::recent_whispers` into `SwitchChannel` cycling | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-17-03](Task-17-03.md) |
| [TASK-17-10-01](Task-17-10-01.md) | Inspect stalling players on world `LeftClick` character-body hits | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-17-03-01](Task-17-03-01.md) |
| [TASK-17-06-01](Task-17-06-01.md) | Render Party HUD tooltip topmost and align player body picking with reconciler offset | `[Complexity: Medium]` (`Hydrogen - Medium`) | `[x]` Completed | [TASK-17-10-01](Task-17-10-01.md) |
| [TASK-17-11-01](Task-17-11-01.md) | Wire Trade Yinpiao Extra-Currency Pipeline & `KUiTrade` (`0x69104ac6`) `BtnHelp` (`Origin: R-08B`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | [x] Completed | [TASK-14-11-02](../FEAT-14/Task-14-11-02.md), [TASK-15-34-03](../FEAT-15/Task-15-34-03.md) |
| [TASK-17-11-02](Task-17-11-02.md) | Enable `KUiStallManage` (`BtnViewMessage`/`BtnHelp`) & `KUiStall` (`BtnLeftMessage`/`BtnHelp`) Controls (`Origin: R-08B`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | [x] Completed | [TASK-17-11-01](Task-17-11-01.md) |
| [TASK-17-12-01](Task-17-12-01.md) | Unify `GameSession` `FriendListStore`, Expand Blacklist Filtering & Persist Blacklist INI (`Origin: R-12A`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | [x] Completed | [TASK-05-19-03](../FEAT-05/Task-05-19-03.md) |
| [TASK-17-12-02](Task-17-12-02.md) | Wire `GameSession` `MailStore` (`S2C 0xa6`), Chat Filter/Cost/Interval/Ban Policies & Vitals Gate (`Origin: R-12A`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | [x] Completed | [TASK-05-18-03](../FEAT-05/Task-05-18-03.md), [TASK-17-12-01](Task-17-12-01.md) |
| [TASK-17-12-03](Task-17-12-03.md) | Parse Emote & Gesture PAK Tables (`EmoteCatalog`) & Wire into `GameSession` (`Origin: R-12A`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | [x] Completed | [TASK-17-12-02](Task-17-12-02.md) |
| [TASK-17-13-01](Task-17-13-01.md) | Wire Guild Totem Catalog, `S2C 0x78` `TongBaseRefresh` & `C2S 0x48` Guild Action Alignment (`Origin: R-12B`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | [x] Completed | [TASK-05-17-04](../FEAT-05/Task-05-17-04.md), [TASK-05-20-02](../FEAT-05/Task-05-20-02.md), [TASK-05-20-03](../FEAT-05/Task-05-20-03.md) |
| [TASK-17-13-02](Task-17-13-02.md) | Wire `ROOM_GUILD_BOX = 19` into `GameSession` Storage & Item Move Flow (`Origin: R-12B`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | [x] Completed | [TASK-17-13-01](Task-17-13-01.md) |
| [TASK-17-14-01](Task-17-14-01.md) | Type `S2C 0x52..0x54` & `0x7d` Interactive Action Decoders in `jx2-protocol` (`Origin: R-12B`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | [x] Completed | [TASK-05-18-02](../FEAT-05/Task-05-18-02.md) |
| [TASK-17-14-02](Task-17-14-02.md) | Wire Party `MemberAttrSync`/Overrides, Prompt TTL Expiry, and Master-Prentice `S2C 0x7f` Control & `C2S 0x57` Emitters (`Origin: R-12B`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | [x] Completed | [TASK-05-20-01](../FEAT-05/Task-05-20-01.md), [TASK-05-20-03](../FEAT-05/Task-05-20-03.md), [TASK-17-12-01](Task-17-12-01.md) |
| [TASK-17-14-03](Task-17-14-03.md) | Wire Interactive Player Action Handshake (`S2C 0x52..0x54`/`0x7d`, `C2S 0x3d..0x3f`) & `ParityS2cEvent`s in `GameSession` (`Origin: R-12B`) | `[Complexity: Medium]` (`Hydrogen - Medium`) | [x] Completed | [TASK-17-14-01](Task-17-14-01.md), [TASK-17-14-02](Task-17-14-02.md) |
