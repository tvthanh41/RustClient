# Evidence: Yinpiao Balance Writer Chain (Little / Big Yinpiao)

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (canonical unpacked copy; image base `0x400000`, `.text` `0x401000`, `.rdata` `0x85f000`, `.data` `0x149a000`)
- **Date:** 2027-01-01
- **Confidence:** observed for VAs, writers, and gates (objdump + byte scans); inferred for the S2C entry point (not observed); Rust anchors observed by source read.
- **Reproduce:** `objdump -d -M intel --start-address=0x495aa0 --stop-address=0x495b70 <z_unpacked.exe>`; `objdump -d -M intel --start-address=0x48ae80 --stop-address=0x48af60 <z_unpacked.exe>`; xref scans: rel32 `E8` over `.text` mapped by section VA, absolute dword scan of `0x495aa0` over all sections, `push imm32 0x68` scan.
- **Used by:** [R-19](../tasks/RESEARCH/R-19.md), [R-19B](../tasks/RESEARCH/R-19B.md)

## 1. Findings (observed)

| # | Item | VA / Location | Detail |
| :-- | :--- | :--- | :--- |
| 1 | Balance fields on `KPlayer` | `+0x6684` (Little Yinpiao), `+0x6688` (Big Yinpiao) | Both are `int`-sized player fields. |
| 2 | Clamped adder | `0x48AE80` | Args: object, signed delta, kind flag. Gate: `cmp [ebp+0x10], 0x6ABF52B1`. kind 0 → `+0x6684`, kind 1 → `+0x6688`. Clamps to `[0, 0x7530]` (`0x7530` = 30000). Returns 1 on success. |
| 3 | Getter | `0x48AF30` | Same magic gate; returns `+0x6684` / `+0x6688`. 8 static callers: `0x41167E`, `0x411696`, `0x485FA6`, `0x485FCD`, `0x48654A`, `0x48656C`, `0x552B50`, `0x552BD0`. |
| 4 | Delta applier | fn start `0x495AA0` (prologue `55 8B EC 83 EC 10`) | Four calls to `0x48AE80` at `0x495ACF`, `0x495AFB`, `0x495B48`, `0x495B63`. Applies `+delta` or `-delta` to both balances; result codes 0/1/2. |
| 5 | Zero resets | `0x488CA8` / `0x488CB5`, `0x4897D1` / `0x4897DE` | `mov [reg+0x6684],0` / `mov [reg+0x6688],0`. |
| 6 | Intermediate switch | `0x4956F8` jump table (table at `0x495A90`) | 4-entry table with targets `0x4956FF`, `0x495723`, `0x495747`, `0x49576B`. It is **not** a function-pointer table to `0x495AA0`. |
| 7 | Sole direct caller of `0x495660` | `0x4E2B15` | Inside the `0x4E2A90` path (region `0x4E2B01..0x4E2B30`, reads `[eax+0xf4]`, byte from packet `+8`). |
| 8 | Candidate dispatch owner | `0x4E2A90` | Stored as `[ecx+0x8c]` in table-setup function `0x4E1821`, alongside `0x4E2980` (`[+0x84]`), `0x4E2830` (`[+0x88]`), `0x4E47B0` (`[+0x94]`). Calls `0x4EF720`, then `0x496F80` and `0x4061B0` on success. |

### Correction to earlier assumptions

- `0x495AA0` has **zero static callers**: rel32 `E8` scan (0 hits), absolute dword scan over all sections (0 hits), `push 0x68` scan (0 hits). The earlier premise "0 S2C writers to `+0x6684`/`+0x6688`" is therefore **refuted** as stated: writers exist (`0x48AE80`, `0x495AA0`, resets), but they are reached only through an indirect or table-driven path.

## 2. Rust seams (observed)

| Anchor | Current state |
| :--- | :--- |
| `crates/jx2-app/src/shop.rs:1093-1096` | Yinpiao fields with `TODO(U-IB-1)`; defaults `0` at `1110-1111`; gate at `1448-1456`. |
| `crates/jx2-screens/src/host/ib_shop.rs:1984-1985` | Hardcoded `0`, label `Yinpiao: {little}/{big}`, rendered to `KUiSilverPad` `0x8a8b42ee` (`LEGACY_IB_SILVER_HASH` at `ib_shop.rs:33`). |
| `crates/jx2-app/src/game_session/network_dispatch.rs:778-784` | `PlayerAttrSync` attr `0x1e` → `trade.on_partner_high_yinpiao_changed`, attr `0x1f` → `on_partner_low_yinpiao_changed`. **Partner-side only**; no self-balance path into `shop.rs`. |
| `crates/jx2-screens/src/host/trade.rs:279-294`, `395` | `sync_yinpiao_row` wired (partner row). |
| `crates/jx2-screens/src/host/trade.rs:1144` | `TODO(FEAT-17-11-01)`: `set_extra_currency_balances(None, None, None)`. |

Note: the earlier reference to `network_dispatch.rs:650` was wrong; the actual handlers are at `778-784`.

## 3. Unknowns

- **U-IB-1 (OPEN):** The S2C opcode that feeds `0x495AA0` and its payload layout are not observed.
  - Hypothesis: a player-currency / attribute-delta S2C handled by `0x4E2A90`, with the delta applied via `0x495660` → `0x495AA0`.
  - Verification plan (owned by [R-19B](../tasks/RESEARCH/R-19B.md)):
    1. Recover the `[ecx+0x8c]` table index set up in `0x4E1821` to map the handler to an opcode id.
    2. Live capture on the test VM with a non-zero Yinpiao balance (credentials in `.vm-credentials.local`, never copied here); match payload bytes to the observed delta.
    3. Frida hook on `0x495AA0` (`instrument_with_frida`) to observe the indirect call directly.

## Addendum (2027-01-01)

- None yet.

## Addendum (2027-01-02 — R-19B Validation & Double-Negation Closure)

- **Comparison binary:** `D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin` — `25,399,296` bytes — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`.
- **Confidence:** **observed** for all VAs, xref scans, and server callers; **derived** for the 2021 currency replacement note.
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x4E17F7 --stop-address=0x4E1845 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x4E2A90 --stop-address=0x4E2B65 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x495660 --stop-address=0x4957A5 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x702040 --stop-address=0x7020D8 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x758520 --stop-address=0x758560 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x4CB5EA --stop-address=0x4CB6DA D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin`
  - `objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x4E2A44 --stop-address=0x4E2C14 D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin`

### 1. Refutation of the `0x4E2A90 -> 0x495660 -> 0x495AA0` S2C Hypothesis

1. **`0x4E2A90` (`[ecx+0x8c]` in `0x4E1821`) is `S2C 0x23` (`SyncPlayer`), not a Yinpiao handler:** `0x4E17FA..0x4E1835` populates `KProtocolProcess` at `opcode * 4`: `[+0x80] = 0x4E28E0` (`S2C 0x20`), `[+0x84] = 0x4E2980` (`S2C 0x21` SyncEnd), `[+0x88] = 0x4E2830` (`S2C 0x22` SyncWorld), `[+0x8c] = 0x4E2A90` (`S2C 0x23` SyncPlayer). Disassembly of `0x4E2B85..0x4E3043` confirms `S2C 0x23` writes only NPC/player identity, route, appearance, and flags — never `+0x6684`/`+0x6688`.
2. **`0x495660` is `KPlayerSet::Add(body_type)`, not a dispatcher to `0x495AA0`:** `0x4956F8` switches on body type `0..=3` (`0x9072a8..0x9075a8`) and calls `KNpcSet::Add` (`0x494F90`). `0x495AA0` is merely the adjacent function in `.text`.
3. **`0x495AA0` is `KPlayerSet::TransferYinpiao(kind, src_player, dst_player, amount)` with 0 client callers:** Matches server `SO2GameSvrD 0x004CB5EA` instruction-for-instruction (subtracts `amount` from `src_player`, adds to `dst_player`, rolls back on failure). Confirmed unreachable in `z_unpacked.exe` by 3 independent methods:
   - `.text` `E8` rel32 scan: `0x495AA0` = **0 hits**; `0x48AE80` (`KPlayer::AddYinPiao`) = **4 hits**, all inside `0x495AA0` (`0x495ACF`, `0x495AFB`, `0x495B48`, `0x495B63`).
   - All-section (`19,681,280` B) absolute dword scan for `0x495AA0` and `0x48AE80`: **0 hits**.
   - `.text` displacement scan across `0x6670..0x668F`: `0x6680` = **0 hits** (no struct-base indirection); `0x6684` (7 hits) and `0x6688` (7 hits) appear only in zero-resets (`0x488CAA/0x488CB7`, `0x4897D3/0x4897E0`), `0x48AE80`, and getter `0x48AF30`.
4. **Client UI getters confirmed (`GetGameData 0x4B / 0x4C`):** `GetGameData` (`0x40EB70`, jump table `0x4146F4`, indexed by `id - 1`) maps `0x4B` (`0x41481C -> 0x411673`) to `KPlayer::GetYinPiao(0)` (`+0x6684`) and `0x4C` (`0x414820 -> 0x41168B`) to `KPlayer::GetYinPiao(1)` (`+0x6688`). Both are read by `KUiTrade` (`0x702054`/`0x7020A4`) and `KUiSilverPad` (`0x758553`/`0x75853A`). `S2C 0x34` (`0x4EAB50 -> 0x5087B0`) tags `0x1e` (`0x509151 -> 0x50AB70`) and `0x1f` (`0x509170`, attr `0x2d`) do not touch `+0x6684`/`+0x6688`.

### 2. Server Double-Confirmation (`SO2GameSvrD_unpacked.bin`)

- `KPlayer::AddYinPiao` (`0x004E2A44`, magic `0x6ABF52B1`) modifies server `KPlayer+0x871E8` (kind `0`, Little), `+0x871F0` (kind `1`, Big), `+0x871EC` (kind `2`), `+0x871F4` (kind `3`) and emits **no S2C packet**.
- Exhaustive scan of all `33` callers of `KPlayer::GetYinPiao` (`0x004E2BBA`), all `9` callers of `KPlayerSet::TransferYinpiao` (`0x004CB5EA`), all `4` callers of `0x004E2A44`, and all `.text` displacements `0x871E8` (`18`), `0x871F0` (`16`), `0x871EC` (`12`), `0x871F4` (`14`) accounts for 100% of server usages: DB load/save (`0x5205C0`, `0x521BB0`, `0x5251A0`), Trade offer/commit validation (`0x542100`, `0x543260`), IBShop check/deduct (`0x4E4FC2`, `0x9797B0`, `0x979CC0`), and Lua `GetYinPiao`/`AddYinPiao`/`DecYinPiao` (`0xE5D750..0xE5EE30`). **Zero S2C packets** in `SO2GameSvrD_unpacked.bin` transmit self Yinpiao balances to the client.

### 3. Status of `U-IB-1`

- **U-IB-1 (NOT OBSERVED IN 2021 BINARY PAIR — NO IMPLEMENTATION TASK GENERATED):** Self Little/Big Yinpiao S2C sync does not exist statically in either `z_unpacked.exe` or `SO2GameSvrD_unpacked.bin` (derived hypothesis: deprecated in the 2021 build where Account Gold Coin `S2C 0x34 0x59..0x5c` and `JinJuan`/`YinJuan` tasks `3138`/`3139` carry live balances). Verification plan if ever revisited: trigger server Lua `AddYinPiao(0, 100)` on the live VM and capture S2C traffic to confirm zero packets are sent; until observed, `shop.rs:1093-1096` and `trade.rs:1144` must not invent a synthetic S2C opcode.
