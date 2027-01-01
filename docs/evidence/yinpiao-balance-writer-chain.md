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
