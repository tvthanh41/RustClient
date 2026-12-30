# Evidence: F4 Inventory (`KUiItem`) Coin & Currency Display

- **Client Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Server Binary:** `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`
- **PAK Archives:** `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,update_c,ui,uimage}.pak` (`0x4b7593bb` `\ui\第三版\主界面-物品栏.ini`, `0xf2342c39` `\UImage\第三版\b背包\b背包面版_底图.spr`)
- **Date:** 2026-12-30
- **Confidence:** **Observed** for all client/server VAs, PAK hashes/INI sections/sprite layout, and Rust source anchors; `U-F4-COIN-1` records the deferred out-of-scope shop button triggers.
- **Reproduce:** `objdump -D -M intel -b binary -m i386 --adjust-vma=0x400000 --start-address=0x6bffb0 --stop-address=0x6c0351 z_unpacked.exe`; `--start-address=0x6c09c0 --stop-address=0x6c0a70`; `--start-address=0x6c17e0 --stop-address=0x6c2029`; `--start-address=0x415971 --stop-address=0x415a00`; `--start-address=0x509c72 --stop-address=0x509dc0`; `--start-address=0x68a8c0 --stop-address=0x68ac60`
- **Used by:** [TASK-22-101](../tasks/FEAT-22/Task-22-101.md)

---

## 1. Shipped PAK INI (`0x4b7593bb`) & Background Sprite (`0xf2342c39`) Geometry

### 1.1 Archive Resolution & Root Section
- **Virtual path:** `\ui\第三版\主界面-物品栏.ini` (`g_FileNameHash = 0x4b7593bb`).
- **PAK hits across all 15 archives:**
  - `shiina.pak`: idx `399`, off `0x122bc23`, uncompressed `5,770 B`, SHA-256 `bdf93fbb1c9f55d28c6bcbc3b838a5cb1ba2fec20cf3021eb2569190481db190` — **wins under `EopiVip.ini` (slot `0`)**.
  - `update_c.pak`: idx `4777`, off `0x4530f067`, uncompressed `5,807 B`, SHA-256 `b3f3078fe90846e8aed43681ef6f429eaa123c8395339cbf199fee7f2e377043` — **wins under `package.ini` (slot `2`)**. Identical to `shiina.pak` except it appends `[MainHead_03] Left=1270 Top=250`.
  - `ui.pak`: idx `136`, off `0x5d71b`, uncompressed `5,770 B`, byte-identical to `shiina.pak`.
- **Root:** `[MainHead]` (`Left=571, Top=160, Width=228, Height=400, AutoAglin=1, XAglinType=1, YAglinType=1`, `Image=\UImage\第三版\b背包\b背包面版_底图.spr`). There is no `[Main]` section.

### 1.2 Background Sprite Visual Bars (`0xf2342c39`)
- `\UImage\第三版\b背包\b背包面版_底图.spr` (`0xf2342c39` in `shiina.pak` off `0x241a6b0` & `uimage.pak` off `0xa7a1fe`, `118,576 B` uncompressed): **`228×407`**, 1 frame.
- Decoded lower band (`y=312..406`) contains **4 horizontal dark boxes**:
  1. `y=316..334`: 4 baked-in icons — Weight scale (`x≈15..27`), Gold ingot (`x≈90..108`), Silver ingot (`x≈144..162`), Copper coin (`x≈180..192`).
  2. `y=336..354`: blank dark bar (`x=12..216`), **no baked icon** — holds `txtLowYinPiao`.
  3. `y=356..374`: blank dark bar (`x=12..216`), **no baked icon** — holds `txtJinJuan` + `btnJinJuan`.
  4. `y=376..394`: blank dark bar (`x=12..216`), **no baked icon** — holds `txtYinJuan` + `btnYinJuan`.

### 1.3 Exact Currency & Weight INI Sections (`._Parent=MainHead`)

| Section | Left | Top | Width | Height | Font | HAlign | VAlign | Color | BorderColor | `$PrefixText` / `$Label` |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :--- | :--- | :--- |
| `TxtWeight` | 30 | 320 | 70 | 14 | 14 | 0 | *(omitted → 0)* | `190,190,190` | `0,0,0` | — (`$Text=1212`) |
| `TxtGold` | 110 | 320 | 34 | 14 | 14 | 2 | *(omitted → 0)* | `255,188,0` | `0,0,0` | — (`$Text=12`) |
| `TxtSilver` | 164 | 320 | 20 | 14 | 14 | 2 | *(omitted → 0)* | `255,255,255` | `0,0,0` | — (`$Text=99`) |
| `TxtCopper` | 190 | 320 | 24 | 14 | 14 | 2 | *(omitted → 0)* | `167,203,140` | `0,0,0` | — (`$Text=99`) |
| `txtLowYinPiao` | 23 | 340 | 100 | 12 | 12 | 0 | 1 | `40,245,230` | `40,55,60` | `$PrefixText=Tiền Xu:` |
| `txtJinJuan` | 23 | 360 | 200 | 12 | 12 | 0 | 1 | `40,245,230` | `40,55,60` | `$PrefixText=Kim Phiếu` |
| `txtYinJuan` | 23 | 380 | 200 | 12 | 12 | 0 | 1 | `40,245,230` | `40,55,60` | `$PrefixText=Ngân Phiếu` |
| `btnJinJuan` | 130 | 360 | 100 | 12 | 12 | — | — | `255,255,255` | `0,0,0` | `$Label=[Tiệm Kim Phiếu]` |
| `btnYinJuan` | 130 | 380 | 100 | 12 | 12 | — | — | `255,255,255` | `0,0,0` | `$Label=[Tiệm Ngân Phiếu]` |

---

## 2. `z_unpacked.exe` `KUiItem` (`VT 0x00892744`) Data Sources & Formatting

- **`KUiItem::LoadScheme` (`0x006bffb0..0x006c0351`)** binds:
  - `KWndText32`: `TxtCopper` (`+0x1a0`, bind `0x006c001b`), `TxtSilver` (`+0x338`, `0x006c0032`), `TxtGold` (`+0x4d0`, `0x006c0049`), `TxtWeight` (`+0x668`, `0x006c00a7`).
  - `KWndTextPrefix` (`VT 0x0088f92c`): `txtLowYinPiao` (`+0x800`, `0x006c0060`), `txtJinJuan` (`+0x1510`, `0x006c018d`), `txtYinJuan` (`+0x1b98`, `0x006c01a4`).
  - `KWndLabeledButton`: `btnJinJuan` (`+0x2220`, `0x006c01bb`), `btnYinJuan` (`+0x2494`, `0x006c01d2`).
  - `KUiItem` **never** calls `SetPosition`, `Move`, `SetSize`, or `Hide` on any currency widget. Only `KUiExItem::LoadScheme` (`0x006c2182..0x006c2315`) hides them on the extension bag. `PaintWindow` (`0x00691370`) performs no custom currency drawing.
- **`OnUpdateMoney` (`0x006c17e0..0x006c1834`):**
  - Calls `CoreShell::GetGameData2(0x04, &buf, 0)` (`0x00415971..0x004159fb`):
    - `buf[0]` (`+0x00`) = `KItemList::GetMoney(2)` (`0x004227a0`), split in `KUiItem::UpdateMoney` (`0x006c09c0..0x006c0a2d`) into `TxtGold = n / 10000`, `TxtSilver = (n % 10000) / 100`, `TxtCopper = n % 100` (unpadded `"%d"`).
    - **`buf[2]` (`+0x08`) = `[KPlayer + 0x65e4]` (Account Gold Coin / IB Xu)** → `txtLowYinPiao.SetIntText(buf[2], 0)` (`0x006c181a..0x006c1824`).
- **Live `S2C 0x34` coin path:**
  - Server `[KPlayer + 0x6828]` (`SO2GameSvrD 0x0053107e..0x00531116`) syncs via `S2C 0x34` tags `0x59` (lo16, `0x00509c72`) and `0x5a` (hi16, `0x00509cd2`) into client `[KPlayer + 0x65e4]` and emits `CDC(0x07, { uGenre = 0x0e (14, CGOG_COIN), uId = [KPlayer + 0x65e4], eContainer = 5 }, 1)`.
  - `KUiItem::UpdateItem` (`0x006c1f4f..0x006c1f6b`) checks `if (pObj->uGenre == 0x0e)` and calls `txtLowYinPiao.SetIntText(pObj->uId, 0)` (`0x0068ac30`).
  - Neither `CollectionCoin` (`0x5b`/`0x5c`, `[KPlayer + 0x65e8]`) nor bag item `(2, 1, 198)` (`coin.txt`) is displayed in `txtLowYinPiao`.
- **`txtJinJuan` & `txtYinJuan` (`KUiItem::UpdateData` `0x006c1ed2..0x006c1f15`):**
  - `txtJinJuan` ← `KPlayerTask(3138)` (`0x0c42`).
  - `txtYinJuan` ← `KPlayerTask(3139)` (`0x0c43`).
- **`KWndTextPrefix` formatting (`0x0068a8c0..0x0068ac30`):**
  - `BuildPrefix` copies `$PrefixText` and appends a single ASCII space `0x20` (`0x0068aa69`); `SetIntText(n, 0)` appends `"%d"` directly after it (no extra padding when `HAlign == 0`).
  - Rendered strings: **`"Tiền Xu: <N>"`**, **`"Kim Phiếu <N>"`**, **`"Ngân Phiếu <N>"`**.

---

## 3. RustClient Root-Cause Audit (Observed)

### 3.1 Verified Clean Upstream
- `S2cNpcTagValueSync` (`crates/jx2-protocol/src/npc.rs:1154-1179`) decodes `0x34` `(u16, u16)` pairs cleanly.
- `crates/jx2-world/src/sync/tags.rs:102-119` merges tags `0x59`/`0x5a` via unsigned `u16` into `entity.ib_gold_coin` (and `0x5b`/`0x5c` into `entity.collection_coin`).
- `GameSession::local_ib_gold_coin()` (`crates/jx2-app/src/game_session/economy.rs:70-77`) exposes `u32` directly; `SilverLedger::bag_denomination()` matches `0x006c09c0`.
- `crates/jx2-ui/src/render/draw_list/mod.rs:355-372` and `crates/jx2-text/src/layout.rs:406-426` align `HAlign` (`0/1/2`) correctly.

### 3.2 Defects in `crates/jx2-ui/src/item_screen/`

| # | Severity | Location | Observed Defect |
| :---: | :---: | :--- | :--- |
| **1** | **CRITICAL** | `controller.rs:676` | `txtLowYinPiao` reads `session.quest_store().task_value(14)` (misread of `uGenre == 0x0e = 14`) instead of `session.local_ib_gold_coin()`. |
| **2** | **CRITICAL** | `controller.rs:686-691`, `binding.rs:650` | `txtLowYinPiao` omits `$PrefixText` (`"Tiền Xu:"`), hardcodes `h_align: 2` (Right) instead of INI `HAlign=0` (Left), and hardcodes white `[255, 255, 255]` + black border instead of INI cyan `[40, 245, 230]` + border `[40, 55, 60]`. A bare white number floats ~93 px right in the iconless bar. |
| **3** | **HIGH** | `binding.rs:651-654`, `controller.rs:669-720` | `txtJinJuan` (`KPlayerTask 3138`) and `txtYinJuan` (`KPlayerTask 3139`) are hidden and never drawn. |
| **4** | **MEDIUM** | `controller.rs:708-719` | Hardcodes `font: 12`, `border: Some([0, 0, 0])`, `v_align: 1` for all 5 emitted fields instead of reading INI `Font` (`14` on Row 1), `Color`, `BorderColor`, `HAlign`, `VAlign`. |

### 3.3 Bug-Locking Test
- `crates/jx2-screens/tests/character_progression_parity_tests.rs:768-824` (`f4_weight_and_low_yinpiao_render_on_primary_bag_only`) seeds `S2cSyncTaskValue { task_id: 14, value: 77 }` and asserts bare `"77"` draws once.

---

## 4. Explicit Out-of-Scope Unknown / Deferred Item

- **`U-F4-COIN-1` (`btnJinJuan` / `btnYinJuan` shop triggers):** `KUiItem::WndProc` (`0x006c36b3..0x006c3715`) closes F4 and sends `OperationRequest(0x96, 0x2b, 0)` / `OperationRequest(0x96, 0x2c, 0)` when clicking `btnJinJuan` / `btnYinJuan`. Non-blocking for F4 coin/currency text display; both buttons remain hidden/unwired in `TASK-22-101`.


## 2026-12-30 — TASK-22-101 Test Anchor Correction

The existing F4 regression test was declared as `f4_carry_weight_and_low_yinpiao_draw_only_on_primary_bag` at line 710 of `crates/jx2-screens/tests/character_progression_parity_tests.rs`. TASK-22-101 renames that test to `f4_weight_and_low_yinpiao_render_on_primary_bag_only` so the task's verification filter selects it.
