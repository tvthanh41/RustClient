# Evidence: Item Right-Click Admission and `KUiMsgSel` Say-Dialog Layout

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; server `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin`; `settings.pak`/`update_c.pak` in `D:\Games\Volam\Client-2021-Offline\data`; server tables `D:\Games\Volam\Dev2021\GameServer2021\settings\item\*.txt`, `script\`
- **Date:** 2026-12-09
- **Confidence:** observed (disassembly, table scans); derived (Rust mapping at `HEAD b98ae60`)
- **Reproduce:** `objdump -d -M intel --start-address=0x004ff550 --stop-address=0x004ffad5 z_unpacked.exe`; `objdump -d -M intel --start-address=0x0070c07d --stop-address=0x0070c114 z_unpacked.exe`; scan column 23 (0-based) of `settings\item\*.txt`.
- **Used by:** TASK-22-38, TASK-22-39

## 1. Item right-click (Issue #7)

| Item | Table | (Genre,Detail,Particular) | `col[23]` script |
| :-- | :-- | :-- | :-- |
| Thần hành bảo điển | `cloth.txt` | `(0,200,40)` | `\script\item\shenxingbaodian.lua` |
| Thần hành bí phổ | `cloth.txt` | `(0,200,39)` | `\script\item\shenxingbaodian.lua` |
| Thẻ Trải Nghiệm | `other.txt` | `(2,1,50001)` | `\script\ksgvn\item\item_test_card.lua` |

- Scripted rows (column 23 non-empty): **8,636 `Genre=0`** (`ring` 3,113; `weapon` 1,701; `cloth` 1,204; `cap` 1,064; `shoe` 984; `ornament` 707; `cixiu` 471; `horse` 344; `badge`/`cape`/`foot` 16 each), **85 `Genre=1`** in `usable.txt` (`detail 0`:73, `1`:3, `6`:1, `7`:8) plus **90 `Genre=1,Detail=5`** town-portal/teleport scrolls.
- Legacy client path: `WM_RBUTTONUP` → `KUiItem::OnUseItem 0x006c0360` → `OperationRequest(0x16,&obj,5)` → `KItemList::UseItem(room=2,x,y)` `0x004ff550..0x004ffad5` → 6-byte `C2S 0x26/0x02 [0x26,0x02,room,x,y,0x7f]` (`0x0050a870`).
  - Medicine (`IsMedicine 0x004b9900`: `genre==1 && detail<=7`): `detail==5` queues local NPC command `0x14(particular)` (`0x004ff87a..0x004ff8a3`); other `detail<=7` send `0x26/0x02`.
  - Non-medicine (`0x004ff92b..0x004ff98a`): send `0x26/0x02` if `CanEquip(item) != 0` (`0x004fe960`) **or** `[item+0xba4] != 0` **or** `genre == 2` (`0x004ff953`). `[item+0xba4] = g_FileName2Id(col[23])` (`0x004cff10..0x004cff34`) — non-zero whenever a script path exists.
  - Post-send (`0x004ff9d1..0x004ffa10`): `(0,200,39)`/`(0,200,40)` return immediately; horses `(0,105,*)` queue mount command `0x1a`.
- Server `KItemList::UseItem` (`0x00764e3e..0x00765d55`): `[item+0x574] != 0` or `genre==2` → Lua `OnUse` (`0x00d6d774` genre 2; `0x004b170c` scripted non-genre-2); `CanEquip != 0` → mount (`detail==0x69`) or auto-equip `0x00768d7a` (`0x00765bd5..0x00765d38`); unusable items are ignored silently.
- Rust defect: `crates/jx2-app/src/game_session.rs` `GameSession::request_use_bag_item` (~3839): `usable = (genre==1 && detail<=7 && detail!=5) || genre==2` → every `genre==0` item returns `false` with 0 bytes sent. `crates/jx2-item/src/catalog.rs` `ItemTemplate`/`parse_table_into` never read column 23. `crates/jx2-ui/src/item_screen.rs` ~1314-1327 right-click is gated on `loc.room == ROOM_BAG`.
- Wire codec `C2sUseItem` (`crates/jx2-protocol/src/item.rs`) already encodes the exact 6 bytes.

## 2. `KUiMsgSel` dialog (Issue #6)

- Wire is correct: `S2C 0x28 msg_type==1` (`0x00e369b7..0x00e36a14`; `color`=`dialog_param`, `flag2`=option count, `msg`=`question|opt0|opt1|…`) and `C2S 0x55/0x01 [0x55,0x01,select_index:u32,dialog_param:u32]` (client `0x004bf259`, server `0x00664141 → 0x0073de40 → 0x00a70024..0x00a704ae`).
- Layout file `\ui\第三版\滚动选择界面.ini` (`update_c.pak` hash `0xd7a95ff2`, 1,414 B): `[Main]` `Left=134 Top=341 Width=561 Height=194`; `[InfoText_Big]` `Left=15 Top=15 Width=525 Height=170 Font=12 MultiLine=1 RowSpacing=3`; `[Select_List]` `Left=26 Top=10 Width=510 Height=180 Font=12 MsgColor=255,200,0 Selable=1 HighLight=1 HighLightColor=0,255,0 RowSpacing=3` (stray typo line `lect_List_Big]=`); `[Select]` `DummyWnd=1`; `[Select_Scroll]` `Left=518 Top=19 Width=10 Height=90` + up/down buttons. Background sprite `NPC对话框_超大.spr` is absent from all PAKs.
- Legacy `KUiMsgSel::Show` (`0x0070c07d..0x0070c114`): `InfoText_Big.SetText` (`0x00689ff0`) → `n_lines=[ebp+0x880]`; `Spliter` and `Select` moved to `y = n_lines*15 + 14`; `Select_List` height = `Main.Height - n_lines*15 - 27`. Row height is `lines*(Font+RowSpacing)` (`KWndMessageListBox::AddOneMessage 0x00753f20..0x00754058`, `TGetEncodedTextLineCount 0x0075404b`, paint `0x00754190`); wheel, scrollbar, and edge-hover auto-scroll (`WndProc 0x0070c290`, `Breathe 0x0070c200`); hover `0x695 → SetCurSel 0x00754680`; click `0x692 → OnClickMsg 0x0070beb0`.
- Server option text starts with a literal `\n` (`item_test_card.lua:12-55`, `lib_npc.lua:58`), e.g. `"\n+ Nhận trang bị"`; Thẻ Trải Nghiệm has 12 options.

Rust root causes (observed):

| # | Symptom | Cause |
| :-- | :-- | :-- |
| a | Prompt overlaps options | `prepare_legacy_msg_sel_layout` (`crates/jx2-screens/src/npc_dialog_panel.rs` ~203-219) flattens `InfoText_Big` and `Select_List` under `Main`; `sync_npc_dialog_widgets` (~386-418) never measures prompt height or moves/resizes `Select_List` (starts 5 px above `InfoText_Big`). |
| b | Option rows sliced to ~6 px | `draw_msg_sel_overlay` (~559-604) uses fixed `row_h = max(18)` with `scissor=row_rect`, `multiline=false`; `jx2_text::layout` (`crates/jx2-text/src/layout.rs` ~228-237) breaks on `'\n'` even when `word_wrap=false` → 2 lines (24 px) in an 18 px scissor, text starts at `+12` (`dy = max((18-24)/2,0)=0`, `renderer.rs` ~459). `list_spec()` (`crates/jx2-ui/src/widgets/list.rs` ~72,98) reads `Color`/`RowSpace`, ignores `MsgColor`/`RowSpacing`. |
| c | Highlight over title | `NpcDialogState::open_say_standard` (`crates/jx2-app/src/npc_dialog.rs` ~160) `selected_index=0`; list not shifted so row 0 highlight overlays prompt line 1; `host.rs` `MouseMove` (~7069-7140) has no hover tracking. |
| d | Clicks fail | `hit_msg_sel_row` (~480-494) uses the same fixed 18 px rows (visual sliver vs hit box mismatch); no scroll offset (`MouseWheel` `host.rs` ~4979-5052 ignores `KUiMsgSel`, scroll widgets never wired), so rows past the viewport are unreachable. Confirm path `host.rs` ~6734-6754 → `npc_dialog_confirm_option` → `tick()` ~9485-9491 already sends the correct 10 bytes; `npc_dialog_screen_tests.rs` ~366 only covered the synthetic fallback layout without `\n` options. |

## 3. Unknowns

- **U-22-38-1** Whether `genre==1 && detail==5` scrolls should queue local NPC command `0x14` (legacy `0x004ff87a`) or send `C2S 0x26/0x02` is not verified against the server; owner TASK-22-38 step 1 (read `0x004ff87a..0x004ff8a3` and the server `UseItem` branch, record an addendum). Until then the task keeps them excluded.
- **U-22-39-1** `item_screen.rs` right-click on `ROOM_EQUIP` items is not observed in legacy; excluded from TASK-22-38.
