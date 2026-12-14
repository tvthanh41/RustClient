# Evidence — Combat overhead feedback

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Date:** 2026-11-27
- **Confidence:** observed dispatch assignments, fields, table bytes and instructions. Derived display semantics from their consumers. Gameplay names and runtime capture coverage remain open.
- **Reproduce:** Set `$client = 'C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe'`. Run `Get-FileHash $client`. Use `objdump -d -M intel --start-address=0x4e1940 --stop-address=0x4e1990 $client` and `objdump -d -M intel --start-address=0x4eabe0 --stop-address=0x4ead20 $client`. Read framing with `objdump -s --start-address=0x8f7660 --stop-address=0x8f766c $client`.
- **Used by:** [TASK-13-12](../tasks/FEAT-13/Task-13-12.md), [TASK-13-13](../tasks/FEAT-13/Task-13-13.md), [TASK-22-94A](../tasks/FEAT-22/Task-22-94A.md), [TASK-22-94B](../tasks/FEAT-22/Task-22-94B.md)

The binary is the repository's canonical unpacked JX2-VIP-2022 repack. These results describe that build.

## Numeric feedback on the wire

The dispatch slots are indexed by `opcode * 4`. Each packet is ten bytes. All three handlers read the target network ID at `+1` (`u32`, little-endian), resolve it against the current NPC set (`0x004ef720`), read the amount at `+5` (`i32`, little-endian), and enqueue only with a resolved entity and strictly positive amount. The consumer is `0x004f7cb0` on the target's resource instance at `KNpc+0xe64`.

| Opcode | Constructor assignment | Handler | Byte `+9` and other behavior |
| --- | --- | --- | --- |
| `0x35` | `0x004e1966`, `[this+0xd4]` | `0x004eabe0` | Zero-extended display kind. After enqueue, `0x004eac44` calls `0x0049bc70` to set entity flag `0x10`. |
| `0x36` | `0x004e1973`, `[this+0xd8]` | `0x004eac50` | Zero-extended display kind. |
| `0x37` | `0x004e1980`, `[this+0xdc]` | `0x004eacc0` | Handler supplies kind `5` at `0x004ead00`. Preserve the opaque tenth byte for wire round trips. |

The handlers' stored effect is overhead feedback. HP remains governed by the existing attribute and entity sync paths. The existing `TradeItemSync`, `TradeMoneySync`, and `TradeDecisionSync` names at these slots in `crates/jx2-protocol/src/opcode.rs` conflict with the client binary, and the first and third declared sizes also differ. This collision concerns S2C. Sweep `rg -n 'TradeItemSync|TradeMoneySync|TradeDecisionSync|0x35|0x36|0x37' crates/jx2-protocol` when correcting the opcode vocabulary. Preserve the unrelated C2S messages.

## Overhead queue and rendering

| Observation | Anchor |
| --- | --- |
| Numeric enqueue accepts nonzero amounts from its internal callers. Markup enqueue accepts a non-null, nonempty string. Both advance the same circular slot modulo 20, write stride `0x9c` at resource `+0x548`, and clamp the occupied count to 20. | `0x004f7cb0..0x004f7dce`, `0x004f7df0..0x004f7e17` |
| Numeric construction stores the current loop tick and formats decimal digits using inline picture aliases resolved at `0x0040a930`. The first digit aliases are `(red0)`, `(white0)`, `(yellow0)`, `(green0)`, `(blue0)`, and `(exp0)`. Kind 5 also prefixes the `(exp)` picture. | `0x004f7e50..0x004f8432`, string VA `0x008755c0..0x008756db`, case table `0x004f8434` |
| Numeric kinds `0/1/2/3/4/5` select red/green/white/yellow/blue/experience respectively. The embedded lifetime table for these kinds reads `8/28/8/7/28/54` world ticks. The getter fallback for kind outside `0..=28` gives `54`. | `0x004f8089..0x004f80ed`, `0x004fcf40..0x004fcf6e`, table VA `0x00b7fc64`, file offset `0x77fc64` |
| The overhead caller invokes `0x004f8600` at `0x004f7a58`. In the normal display path, even and odd ring indices generate horizontal offsets `+15` and `-15` respectively. Draw builds a position and alpha from per-kind parameters and elapsed loop ticks. The countdown applies the difference between the current loop tick and the slot timestamp, then updates the timestamp. The usual expiry gate is remaining ticks `<= 0`. Kind `11` continues through remaining `-15`. | `0x004f86bd..0x004f86f1`, `0x004f89ae..0x004f919e` |
| Separate text-like outcomes use the cached aliases `(redmiss)`, `(whitemiss)`, `(reddy)`, `(whitedy)` with `<pic=%d>` markup. The four-way switch covers command values 6 through 9. | `0x0049de0b..0x0049e011`, dispatch table `0x0049ebc0`, strings VA `0x00873250..0x008732a8` |

Reproduce the data and consumers with `objdump -s --start-address=0xb7fc64 --stop-address=0xb7fc7c $client`, `objdump -s --start-address=0x8755c0 --stop-address=0x875608 $client`, and `objdump -d -M intel` over the listed ranges. `strings -t x -a $client` independently locates the aliases at raw offsets `0x4755c0..0x4755fc` and `0x473250..0x4732a0`.

## Coverage

- **U-13-12.1, TASK-13-12.** Treat `0x37` byte `+9` as opaque. Producer names, the complete gameplay meaning of display kinds, and packet-capture confirmation remain open. Verify with a same-build server writer or a controlled replay before assigning combat outcome names.
- **U-13-13.1, TASK-13-13.** The image aliases and consumer are anchored. Follow `0x0040a930` to the alias registration and validate the exact VFS resources, sizes, and alpha with a paired runtime frame before claiming visual parity. Cover mixed positive numeric events, expiry on loop ticks, ring wrap, and repeated frame collection in the Rust seam test.
- **U-13-13.2, TASK-13-13.** Trace upstream callers for the four textual outcomes and the visible purpose of entity flag `0x10` before binding them to a Rust hit/miss or HP presentation rule.


## Addendum (2026-11-27) — Entity flag `0x10` field identity

Disassembly of `0x0049bc70` shows that it sets or clears bit masks on `KNpc+0x3598`. `S2C 0x25` (`S2cNpcPosMinSync`) calls `0x0049bc70` with mask `0x10` at `0x004e4c24`, `0x004e4d22`, and `0x004e4e98`, which maps directly to `WorldEntity::entity_flags` in `crates/jx2-world/src/entity.rs`. Therefore `0x35` (`0x004eac44`) setting `entity.entity_flags |= 0x10` writes the verified legacy bitfield.

## Addendum (2026-12-14) — `S2C 0x27` (`S2cNpcSecondarySync`) `cmd_state == 0x0c` Dodge / Miss / Dy Text Routing (`U-13-13.2` Resolved)

Reproduce:
- `objdump -d -M intel --start-address=0x004e5270 --stop-address=0x004e52f0 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
- `objdump -d -M intel --start-address=0x0049de0b --stop-address=0x0049e015 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
- `objdump -d -M intel --start-address=0x004f7d40 --stop-address=0x004f7da0 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
- `objdump -s --start-address=0x00b7fc64 --stop-address=0x00b7fc98 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
- `objdump -s --start-address=0x00b7fcd8 --stop-address=0x00b7fd0c C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`

### 1. Upstream Caller & `S2C 0x27` Wire Dispatch

`S2C 0x27` (`S2cNpcSecondarySync`, handler `0x004e5270`) skips the local player only when `p.flag == 0` (`0x004e52b1..0x004e52bf`), then calls `KNpc::DoSecondaryCommand` / `KNpc::SendClientCommand` (`0x0049d170`) with `(p.cmd_state, p.param1, p.param2, p.param3, p.flag, 0)`. `0x0049d290` subtracts `1` from `cmd_state`, so `cmd_state == 12 (0x0c)` dispatches through jump table `0x0049eb70` index `11` (`0x0049eb9c`) to `0x0049de0b..0x0049e011`, which switches on `p.param1` (`[ebp+0xc]`, table `0x0049ebc0`) for kinds `6..=9`:

| `param1` (kind) | String VA | Alias | Meaning (paired video) | Lifetime (`0x00b7fc64`) | Z-offset (`0x00b7fcd8`) |
| :---: | :--- | :--- | :--- | :---: | :---: |
| `6` | `0x00873250` | `(redmiss)` | Dodge/evade on local/enemy (`"Né"`, red) | `8` ticks | `+10` |
| `7` | `0x00873268` | `(whitemiss)` | Dodge/evade (`"Né"`, white) | `8` ticks | `+10` |
| `8` | `0x00873280` | `(reddy)` | Deflect/absorb/dy (red) | `7` ticks | `+10` |
| `9` | `0x00873294` | `(whitedy)` | Deflect/absorb/dy (white) | `7` ticks | `+10` |

Each branch resolves the alias via `0x0040a930`, formats `sprintf(buf, "<pic=%d>", idx)`, and calls `KNpcRes::AddOverheadMarkup(buf, param1)` (`0x004f7d40` -> `0x004f84b0`, `this = KNpc+0xe64`) into the same 20-slot ring (`+0x548`, stride `0x9c`). When `p.param1` is outside `6..=9`, the buffer remains `""` and `KNpcRes::AddOverheadMarkup` (`0x004f7d40..0x004f7d57`) returns early without enqueueing. Full verified tables for kinds `0..=12`:
- Lifetimes (`0x00b7fc64`, file offset `0x77fc64`, getter `0x004fcf40`): `[8, 28, 8, 7, 28, 54, 8, 8, 7, 7, 27, 54, 12]` ticks.
- Z-offsets (`0x00b7fcd8`, file offset `0x77fcd8`, getter `0x004fcf70`): `[10, 10, 10, 10, 10, 0, 10, 10, 10, 10, -50, 0, 0]`.

### 2. Rust Gaps Causing Missing `"Né"` Floating Text

1. `crates/jx2-world/src/sync.rs:1624-1700` (`SyncHandler::on_npc_secondary_sync`, `S2C 0x27`): `p.cmd_state == 0x0c` currently falls into `_ => self.stats.unhandled_subcommands += 1` (listed in `TODO(FEAT-11-05H)`), and `apply_packet` (`sync.rs:301`) does not pass `current_tick` to `on_npc_secondary_sync`. Note that `S2C 0x26` (`on_npc_command_sync`) maps `0x0c` to `NpcCommand::None` (`world_npc_doing_sync_tests.rs:457`) and must not be changed.
2. `crates/jx2-combat/src/feedback.rs`: `OVERHEAD_KIND_LIFETIMES` only has 6 entries (`0..=5`), and `OverheadFeedbackQueue::push` returns early on `amount <= 0` (`if amount <= 0 { return; }`), preventing non-numeric textual kinds `6..=9` from being enqueued.
3. `crates/jx2-screens/src/world_overlays.rs:530-552`: `feedback_lifetime_ticks` and `format_combat_feedback` only map kinds `0..=5` and have no rendering cases for kinds `6..=9` (`"Né"` red/white for `6`/`7`, `"Đỡ"` or equivalent dy red/white for `8`/`9`).