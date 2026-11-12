# Task-11-05 — Third Review of the World-Sync Implementation (commit `ed452e1`)

- **Scope:** `crates/jx2-world/src/sync.rs` and related files (`crates/jx2-protocol/src/player.rs`,
  `crates/jx2-world/src/entity.rs`, `crates/jx2-world/src/fsm.rs`) against the original Kingsoft client.
- **Reference binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  (`19,681,280` bytes, `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`),
  re-verified before this review.
- **Method:** `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=<VA> --stop-address=<VA> z_unpacked.exe`
  plus a full-text disassembly scan (`objdump -d -M intel` over the whole image) for cross-references.
- **Rounds 1–2** are logged in `docs/tasks/FEAT-11/RE-FINDINGS.md` §3.8 and §3.9.
- This review **lists issues only; no project files were modified** by the review itself. A
  validation/triage section was appended on `2026-11-11` (see §6); the original findings are unchanged.

---

## 1. Verification of the Round-2 Fixes (all confirmed)

| Round-2 finding | Verdict | Binary evidence |
| --- | --- | --- |
| HIGH-1 `0x25` `flag_bit30` ordering (set before gate, same-packet snap) | **Fixed** | Prime `VA 0x004e4c18..0x004e4c24` (`and ecx,1; je; push 1; push 0x10; call 0x49bc70`), gate read `VA 0x004e4c7a..0x004e4c86` (`push 0x10; call 0x422620; test eax,eax; jne snap`), consumed by the snap path (`VA 0x004e4d1b` non-local, `VA 0x004e4e91` local: `push 0; push 0x10; call 0x49bc70`). |
| MEDIUM-1 `0x6d` `flag2 & 1` → full 2-bit value | **Fixed** | `VA 0x004e4390` `push 0x200000` before `FUN_0049bc70`; `FUN_0049bc70` is boolean (`value != 0` → set). |
| MEDIUM-2 cmd 2 doing contradiction | **Fixed (documented deviation)** | `FUN_004a2650` net `SetDoing(1)`; movement via the separate path controller. The Rust `0x26` cmd-2 handler maps to `Walk` with an explicit `Deviation:` comment; the `0x25` move-to window matches the client (`abs(Δ) > 50 && doing == 0`, `VA 0x004e4d29..0x004e4d91`: `cmp ecx,0x32/jg`, `cmp edx,0xffffffce/jl`, `push 0; call 0x422660; test; je skip`, `SendCommand(2, x, y, …)` via `0x49ebd0`). |
| MEDIUM-3 cmd 8 doing-restore claim | **Fixed (dead code confirmed)** | `FUN_004a2a60`: the only inbound edges are `0x4a2a88` (`jmp 0x4a2ef5`) and `0x4a2ebc→0x4a2ec1→0x4a2ef5`; the block at `0x4a2ec3` (`SetDoing([ebp-4])`, clear 0x80) has **no incoming branch** — unreachable. Live path returns `1` (`0x4a2ebc: mov eax,1`). |
| MEDIUM-4 `extra_slots` applied for non-Player kinds | **Fixed** | `0x24` extra-slot loop `VA 0x4e34c7..0x4e352d` runs after the `m_Kind == 5` paperdoll block (`0x4e32d0`) and the `m_Kind == 13` flag latch (`0x4e34a6..0x4e34c2`), unguarded by kind. |
| LOW-2 `0x23` life handling | **Superseded** | See LOW-3 below (new counter-evidence for the `+0x1f` denominator). |
| LOW-3 cmd 10 frames | **Fixed** | `FUN_004a3ff0`: `VA 0x4a400b..0x4a4011` copies the full dword `[npc+0x33a8]` → `[npc+0x38f4]` (no narrowing), `0x4a401a` `cur_frame = 0`, `0x4a4029` `SetDoing(9)`. `NpcCommand::Hurt { frames: u32 }` matches. |

---

## 2. New Findings (third review)

### HIGH-1 — `0x23` header bytes `+0x07/+0x08/+0x09` are mis-mapped: they are **sex / body-figure / level**, not packed `sex|series` / level / raw

The dev layout packs `(sex & 0x0F) | (series << 4)` at `+0x07`, `level` at `+0x08`, and an opaque
`raw_09` at `+0x09`. The client (`FUN_004e2a90`) reads something entirely different:

```asm
; packet+0x08 -> npc+0xa8, packet+0x07 -> npc+0xa9, packet+0x09 -> npc+0xae (level), packet+0x0a -> npc+0xaa (camp)
4e2bcf: mov  dl, BYTE PTR [ecx+0x8]        ; packet+0x08
4e2bd2: mov  BYTE PTR [eax+0xa8], dl       ; npc+0xa8  = body figure id
4e2bde: mov  dl, BYTE PTR [ecx+0x7]        ; packet+0x07
4e2be1: mov  BYTE PTR [eax+0xa9], dl       ; npc+0xa9  = sex
4e2bea: movsx cx, BYTE PTR [eax+0x9]       ; packet+0x09 (signed byte)
4e2bf2: mov  WORD PTR [edx+0xae], cx       ; npc+0xae  = level (word)
4e2bff: mov  dl, BYTE PTR [ecx+0xa]        ; packet+0x0a
4e2c02: mov  BYTE PTR [eax+0xaa], dl       ; npc+0xaa  = camp
```

`packet+0x08` is a **body-figure selector**, not a level and not a series:

```asm
; FUN_004e2a90 fresh-player branch: packet+0x08 picks one of 4 body templates
4e2b01: movzx eax, BYTE PTR [edx+0x8]
4e2b15: call 0x495660                      ; template factory, arg = figure id
; FUN_00495660: 4-way switch (cmp [arg],3 / ja default at 0x4956eb)
495713: mov  DWORD PTR [ebp-0x8],0x0       ; case 0: figure 0, sex 1
49571a: mov  DWORD PTR [ebp-0x4],0x1
495737: mov  DWORD PTR [ebp-0x8],0x1       ; case 1: figure 1, sex 1
49575b: mov  DWORD PTR [ebp-0x8],0x2       ; case 2: figure 2, sex 2
495762: mov  DWORD PTR [ebp-0x4],0x2
; ...then the creator stamps both onto the npc:
49588e: mov  BYTE PTR [eax+0xa9], cl       ; npc+0xa9 = sex (1 = male, 2 = female)
49589a: mov  BYTE PTR [edx+0xa8], al       ; npc+0xa8 = figure index
```

The four template strings behind the switch are the body types (`STR_G_MAN_STD`,
`STR_G_MAN_STRONG`, `STR_G_WOMAN_SEXY`, `STR_G_WOMAN_AMORETTO` at `0x9072a8/0x9073a8/0x9074a8/0x9075a8`).

`npc+0xa9` consumers prove the **1 = male / 2 = female** convention (not a bitfield):

```asm
; appearance setter writes literal 1 / 2
50ada7: mov  BYTE PTR [edx+0xa9],0x1       ; flag bit set  -> 1
50adb3: mov  BYTE PTR [eax+0xa9],0x2       ; flag bit clear -> 2
; name builder: male path only when npc+0xa9 == 1
49aab3: movsx ecx, BYTE PTR [eax+0xa9]
49aaba: cmp  ecx,0x1
49aabd: sete dl                            ; is_male = (sex == 1)
```

`npc+0xae` consumers prove it is the **level** (a table index into per-level stat data):

```asm
; FUN_004aa1d0: base stat = table[camp * 200 + level * 2] (u16 table, 100 rows per camp)
4aa1e8: movsx edx, BYTE PTR [ecx+0xac]
4aa1ef: imul edx, edx, 0xc8                ; camp * 200
4aa1ff: movsx edx, WORD PTR [ecx+0xae]     ; level
4aa20d: mov  DWORD PTR [ecx+0x38a8], eax   ; base stat from table
; 0x23 also hands the level to the player-stat container:
4e2e29: movsx eax, WORD PTR [edx+0xae]
4e2e3a: call 0x48e320                      ; apply(level) on player+0x200
```

Finally, **no five-element series is read anywhere in `FUN_004e2a90`**. The complete set of packet
offsets dereferenced by the handler is:
`0x03, 0x07, 0x08, 0x09, 0x0a, 0x0c, 0x0d, 0x11, 0x15, 0x17, 0x19, 0x1b, 0x1d, 0x1f, 0x23, 0x27,
0x2b, 0x2f, 0x31, 0x33, 0x35, 0x39, 0x3d, 0x3f, 0x43, 0x47, 0x67, 0x87, 0x8b, 0x8c, 0xac, 0xcc,
0xec, 0xee, 0xf0, 0xf1, 0xf5, 0xf9, 0xfd, 0x101, 0x105, 0x109, 0x10d`.

**Correction to `RE-FINDINGS.md` §6.2 required.** The existing table row records
`+0xa8` as `m_Series` (five-elements `0..4`). That label conflicts with the player-path evidence
above: the client stamps a 0..3 body-figure id and a 1/2 sex byte into `+0xa8`/`+0xa9`, and the
observed readers use it as a *model index* (`0x4f0904` appearance-record stride `0x50`;
`0x51e0c2` stores `figure + 1` into a resource-path lookup). Whether the `0x24` NPC byte `+0x18`
really carries a five-elements series is unresolved (U-4); the §6.2 row should be re-labelled
(e.g. `m_Figure`/`m_ModelIdx`) or split by kind once U-4 is settled.

**Impact.** With the current mapping the local player's `level` becomes the figure id (0..3), the
real level byte lands in the dropped `raw_09` field, `sex` is decoded with the wrong convention
(`(b & 0xF) == 1 → Female` while wire `1` = male), and `series` is fabricated from a byte the
client uses as sex. Every `npc+0xae`-derived stat table (`FUN_004aa1d0`, the `0x511xxx`/`0x512xxx`
formulas) receives wrong input for the local player, and the body template selection would collapse
to figure 0..3 for every level.

**Suggested fix.** In `S2cPlayerNormalSync`: `+0x07` → `sex: u8` (1 = male, 2 = female; replace
`encode_sex_and_series`/`decode_sex_and_series` usage), `+0x08` → `figure: u8` (0..3 body id),
`+0x09` → `level: u8`; remove `series` (or keep a raw byte documented as "not transmitted by 0x23")
and stop deriving `FiveElementSeries` in `sync.rs` (`on_player_normal_sync`, `apply_player_fields`).

---

### HIGH-2 — `money`/`save_money` are not at `+0x3f/+0x43`; the client reads **attributes** there and the real money block is `+0xf0..+0xf9`

```asm
; +0x3f / +0x43 are attribute writes on the player-template container (+0x200), NOT currency:
4e2e3f: mov  edx, DWORD PTR [ecx+0x3f]
4e2e46: push 0x2                           ; attr 2
4e2e51: call 0x500da0                      ; FUN_00500da0(player+0x200, 2, [packet+0x3f])
4e2e59: mov  ecx, DWORD PTR [eax+0x43]
4e2e5f: push 0x3                           ; attr 3
4e2e68: call 0x500da0                      ; FUN_00500da0(player+0x200, 3, [packet+0x43])

; the byte + dword + dword triple at +0xf0..+0xf9 is applied to the player+0x65f0
; container (candidate money block; semantics not individually confirmed):
4e2df9: movzx ecx, BYTE PTR [eax+0xf0]
4e2e06: mov  edx, DWORD PTR [ecx+0xf1]
4e2e0c: push edx
4e2e0d: ... push [packet+0xf5]
4e2e21: call 0x5a6d50                      ; FUN_005a6d50(player+0x65f0, b+0xf0, dw+0xf1, dw+0xf5)

; trailing stat dwords inside the current "extended_fields" blob:
4e2d04: [packet+0xf9]  -> [npc+0x38cc]
4e2d16: [packet+0xfd]  -> [npc+0x38d4]
4e2d28: [packet+0x101] -> [npc+0x38d4]     ; same target as +0xfd
4e2d3a: [packet+0x105] -> [npc+0x38d8]
4e2d4c: [packet+0x109] -> [npc+0x38d8]     ; same target as +0x105
4e2f00: [packet+0x10d] -> [npc+0x264]      ; tong_name_id (same npc field as 0x24's +0x7a)
```

The `+0xec` word is a **feature-flag word** latched into seven global booleans (bits 0, 1, 2, 4, 5,
6, 7 → `ds:0x9be5f9/0x9be5fa/0x9be5fb/0x9be5fd/0x9be60a/0x9be610/0x9be614`), and the `+0xee` word
is stored to `[player+0x6660]` (`0x4e2de9..0x4e2df3`).

**Impact.** `money`/`save_money` decode attribute values instead of currency; the actual
`+0xf0..+0xf9` block is buried in `extended_fields[37]` and never applied. Total size still sums
to 273 bytes, so this is a field remap, not a resize.

**Suggested fix.** Replace the tail of `S2cPlayerNormalSync` with named fields:
`+0x3f`/`+0x43` → attribute payload dwords (semantics unresolved — see §4 U-1), `+0xec` flags
word, `+0xee` word, `+0xf0` byte / `+0xf1` dword / `+0xf5` dword triple (candidate money block,
U-6), `+0xf9..+0x10d` stat dwords, `+0x10d` `tong_name_id` dword.

---

### MEDIUM-1 — `0x25` non-local path: the `0x200000`/`0x8000000`/`0x40000` flag trio and the attr-1 baseline are not applied

The client applies, **non-local only** (inside the branch guarded by `0x4e493d: cmp eax,1; je 0x4e4a29`):

```asm
4e4946: push 0x0 / push 0x64 / push 0x1    ; FUN_00514520(attr = 1, value = 100, 0)
4e4974: push 0x200000                      ; flags1 bit 6 -> entity flag 0x200000
4e4985: push 0x8000000                     ; flags1 bit 5 -> entity flag 0x8000000
4e4996: push 0x40000                       ; flags1 bit 7 -> entity flag 0x40000
        ; each followed by push <bit value>; push <mask>; call 0x49bc70
```

The same three flags *are* applied from `0x6d` (`0x4e4390/0x4e43a1/0x4e43b2`) and the Rust handler
does it there, but `on_npc_pos_min_sync` applies neither the trio nor the attr-1 baseline.

**Impact.** Entity flags `0x200000`/`0x8000000`/`0x40000` go stale when their state change arrives
via `0x25` instead of `0x6d` (mixed streams diverge); the attr-1 = 100 baseline (the denominator
paired with attr 2 in `0x25`/`0x6d`, cf. `0x4e4364` in `0x6d`) has no representation.

**Suggested fix.** Add the three `set_flag(...)` calls (from `p.flags1` bits 5/6/7) to the
non-local block of `on_npc_pos_min_sync`; add a `TODO(FEAT-11-05D)` for the attr-1 baseline (or an
`attr_c1`-style field) since `WorldEntity` does not model attribute 1 yet.

---

### MEDIUM-2 — `0x23` string slots: `+0x8c` fills the **stall-name** buffer and `+0xcc` the **secondary-name** buffer; there is no separate title slot

```asm
; +0x8c -> npc+0x1ec (stall-name slot; the same buffer 0x24's +0xeb "stall_name" fills at 0x4e394f)
4e2eb9: add  edx,0x8c
4e2ec3: add  eax,0x1ec
4e2ec9: call 0x7aa2ea                      ; strcpy(npc+0x1ec, packet+0x8c)
4e2ee6: mov  DWORD PTR [edx+0x20c],eax     ; npc+0x20c = length
; +0xac -> npc+0x84 (the name buffer; the same buffer 0x24's +0x12b "name" fills)
4e2b8f: add  edx,0xac
4e2ba2: call 0x7aa2ea                      ; strcpy(npc+0x84, packet+0xac)
4e2bc3: mov  DWORD PTR [edx+0xa4],eax      ; npc+0xa4 = length
; +0xcc -> npc+0x2ac via FUN_004abc00 (secondary-name slot; 0x24's +0xcb slot)
4e2ef4: push eax                           ; packet+0xcc
4e2ef8: call 0x4abc00                      ; strncpy(npc+0x2ac, str, 32); npc+0x2cb = 0
```

`npc+0x214`/`npc+0x238` (filled from `+0x47`/`+0x67`) match `0x24`'s `m_szTongName`/`m_szTongTitle`
slots, so the dev's `tong_name`/`tong_title` naming is correct — but `title@+0x8c` is really the
stall name and `nick_name@+0xcc` is the secondary-name slot (the crate's own `0x24` struct already
calls that slot `secondary_name`).

**Impact.** The local player's `title` displays the stall name and the last slot is mislabelled;
`apply_player_fields` copies both into the wrong `WorldEntity` fields.

**Suggested fix.** Rename to `stall_name@+0x8c`, `name@+0xac`, `secondary_name@+0xcc`; remap
`apply_player_fields` accordingly (no title arrives in `0x23`).

---

### MEDIUM-3 — `0x23` **does** apply `map_x`/`map_y` to the local player; the Rust handler and its doc comment say it never does

```asm
4e2e70: cmp  DWORD PTR [edx+0x35],0x0      ; map_x >= 0 ?
4e2e74: jl   0x4e2eb6                      ; skip when negative
4e2e79: cmp  DWORD PTR [eax+0x39],0x0      ; map_y >= 0 ?
4e2e7d: jl   0x4e2eb6
4e2e9d: call 0x421d30                      ; subworld-set manager
4e2ea4: mov  eax, DWORD PTR [edx+0x20]     ; manager vtable+0x20 method
4e2eb1: call 0x50f6f0                      ; FUN_0050f6f0(npc, method, map_x, map_y, 0)
; inside FUN_0050f6f0:
50f7c8: cmp  edx, DWORD PTR [ecx+0x4c]     ; method == [npc+0x4c] ?
50f7de: call 0x50f2e0                      ; FUN_0050f2e0(npc, x, y, 1) — the same
                                           ; position applier the 0x25 snap path uses
                                           ; (0x4e4cee non-local, 0x4e4e04 local)
```

**Impact.** The doc comment on `on_player_normal_sync` ("The handler never calls `SetMpsPos`, so
the entity stays at the default `MapCellCoord` until the first `0x25`") is factually wrong, and the
implementation reproduces the wrong behavior: the local player spawns at `(0,0)` until the first
`0x25` instead of at the login position.

**Suggested fix.** Apply `map_x`/`map_y` (both `>= 0`) to `spatial` in both `0x23` paths (fresh
spawn and `apply_player_fields`); note the `[npc+0x4c]` equality gate as an open condition (§4).

---

### MEDIUM-4 — cmd 8 (`FUN_004a2a60`): the death-cast side effects beyond doing/frames/flag `0x80`/attr `0xc1` are unmodeled; the buff purge is gameplay-visible

Live path (the restore block at `0x4a2ec3` is dead):

```asm
4a2be0: call 0x48ef80                      ; FUN_0048ef80(npc+0x2f4, 2, 1)  [npc+0xf0] |= 2
4a2beb: push 0x80 / push 1 / call 0x49bc70 ; entity flag 0x80            (modeled)
4a2c05: call 0x49d090(5)                   ; SetDoing(5)                 (modeled)
4a2c0a..4a2cc0: mov DWORD PTR [npc+0xbb4/0xbb8/0xbbc/0xbc0/0xbd8/0xc18/0xc1c/0xbd4/0xbdc/0xc20],0
                + memset(npc+0xc24, 0, 0x1c)
4a2ccf: call 0x53a9a0                      ; FUN_0053a9a0(npc+0x3380)
4a2cda: mov  DWORD PTR [npc+0x64],0
4a2ce1: attr 2  = 1                        ; (modeled as life_percent = 1)
4a2cfc: attr 0xc1 = 0                      ; (modeled)
4a2d16: attr 0xc2 = 0                      ; NOT modeled (no WorldEntity field;
                                           ;  recorded in RE-FINDINGS §3.9)
4a2d2c: call 0x4aa8a0                      ; unmodeled helper
4a2d3b: call 0x4aa660(npc, 4, -1)          ; unmodeled helper
4a2d51..4a2e72: LOCAL-ONLY buff purge — buff ids 0x96..0x9a and 0x9b..0xa3 with level > 0
                are removed via FUN_004ae5a0(id, 1, [timer])
4a2e77: [npc+0x38f4] = 0x36 / 4a2e87: [npc+0x38f8] = 0   (modeled)
4a2ea8: cmp [npc+0x108],4 ; je ; call 0x4ac030               (unmodeled kind-4 hook)
4a2ebc: mov eax,1 ; ret
```

Also note the entry gate: `0x4a2a75..0x4a2a88` — `[npc+0x58] < 0` (detached region) routes to
`FUN_004a25f0` and returns `0`; the Rust `send()` path checks `can_change_doing` but not detachment.

**Impact.** Buffs in the `0x96..0xa3` id range are not cleared on the death-cast; the misc state
clears and the two helper calls are skipped. The doing/frames/flag/attr core that *is* modeled is
correct.

**Suggested fix.** Track as `TODO(FEAT-11-05G)`; priority subset = the buff-purge id list and the
attr `0xc2` clear (needs an `attr_c2` field or an explicit deviation note).

---

### LOW-1 — `0x23` `+0x31` is applied as attribute `0x11`, and `+0x0c` feeds `npc+0x210` + `FUN_0053cdc0`

```asm
4e2d8f: movsx ecx, WORD PTR [eax+0x31]
4e2d97: push 0x11 / push ecx / push 0 / call 0x514520   ; SetAttr(0x11, +0x31, 0)
4e2dc4: movsx ecx, BYTE PTR [eax+0xc]
4e2dd2: call 0x53cdc0                      ; FUN_0053cdc0(player+0x5da0, +0x0c)
4e2de0: mov  BYTE PTR [edx+0x210],cl       ; npc+0x210 = +0x0c
```

The dev treats both as raw (`field_31`, `raw_0c`). `raw_0b` is genuinely unread by the client.
Record for the attribute/nameplate subsystems.

### LOW-2 — `exp` is two independent dwords, not an `i64`

```asm
4e2c5e: mov  edx, DWORD PTR [ecx+0xd]      ; -> [npc+0x38a0]
4e2c67: mov  ecx, DWORD PTR [ecx+0x11]     ; -> [npc+0x38a4]
```

Wire-compatible with the current `exp: i64` (same bytes), but semantically two `u32` fields.
Rename/split for clarity.

### LOW-3 — `player_life_percent` remains an inference, and `+0x1f`-as-max-life now has counter-evidence

`+0x1f` → `[npc+0x38a8]` (`0x4e2c79`), but `[npc+0x38a8]` is **recomputed** by `FUN_004aa1d0`
from a per-(camp, level) `u16` table and is consumed as a *base value* inside percentage scaling
elsewhere:

```asm
4aa1ff: movsx edx, WORD PTR [ecx+0xae]     ; level indexes the table
4aa20d: mov  DWORD PTR [ecx+0x38a8],eax    ; overwrites the +0x1f value
511c59: cmp  DWORD PTR [eax+0x38a8],0x2710 ; > 10000 ?
511cb3: imul ecx, DWORD PTR [eax+0x38a8]   ; percentage scaling of the base value
512756: mov  edx, DWORD PTR [ecx+0x38a8]   ; folded into a stat formula
```

Additionally the scale semantics disagree across handlers: `0x25`/`0x6d` write **attr 1 = 100**
alongside **attr 2 = life byte** (`0x4e4946`, `0x4e4364`), while `0x23` writes **attr 2 = full
dword `+0x23`** with no attr-1 write (`0x4e2d5b..0x4e2d6f`). The client never computes
`life / field_1f` in the `0x23` handler, so the conversion stays an inference — keep the existing
`// ...the percent conversion is inferred` comment and do not present it as verified.

### LOW-4 — Orphaned `WorldEntity` fields (written, never read outside tests)

A repo-wide scan (non-test sources) shows no reader for: `current_camp` (computed from the
`FUN_00495fc0` table but never consumed — **no TODO attached**), `min_flags`, and
`initial_command_id`/`initial_command_params` (these carry a `TODO(FEAT-11-05I)`), while
`stature_offset`/`map_z` are documented for Task-11-02/06. Per the quality-gate rule ("field set
but never read"), `current_camp` needs either a consumer or a tracked TODO; the others should keep
their TODO anchors visible in `entity.rs`.

### LOW-5 — `0x24` `series: i8` at `+0x18` lands in the **same** `npc+0xa8` slot `0x23` fills with the figure id (flagged, not concluded)

```asm
; 0x24 handler: packet+0x18 -> npc+0xa8
4e3270: mov  cl, BYTE PTR [eax+0x18]
4e3273: mov  BYTE PTR [edx+0xa8],cl
; a npc+0xa8 reader indexes an 80-byte-stride appearance-string table:
4f0904: movsx eax, BYTE PTR [edx+0xa8]
4f090b: imul eax, eax, 0x50
4f0911: movsx edx, BYTE PTR [ecx+eax*1+0x6c8]   ; figure -> res string record
```

`FUN_00495660` (player path) writes a 0..3 figure index into `npc+0xa8`, and the reader above uses
it to pick an appearance record. Whether NPC `+0x18` carries a figure id or a five-element series
is **unresolved** — the `0x24` field name `series` is suspect; verify against the server-side
packer or a render-path reader before renaming.

---

## 3. Suggested Fix Order

1. **HIGH-1** — `0x23` header remap (`sex`/`figure`/`level`), drop fabricated `series` (touches
   `player.rs` + `sync.rs` + tests).
2. **HIGH-2** — money/attr remap and the `+0xec..+0x111` tail split (same file as HIGH-1; do both
   in one pass to avoid a second struct migration).
3. **MEDIUM-2** — string-slot renaming in the same struct pass.
4. **MEDIUM-3** — apply `map_x`/`map_y` in `0x23` (small, fixes the wrong doc comment too).
5. **MEDIUM-1** — `0x25` non-local flag trio (+ attr-1 TODO).
6. **MEDIUM-4** — cmd-8 TODO items (buff purge list first).
7. **LOW-1..LOW-5** — batch as documentation/TODO hygiene.

---

## 4. Open Unknowns (evidence recorded, conclusion deferred)

| # | Question | Evidence so far | Next probe |
| --- | --- | --- | --- |
| U-1 | What are attributes 2/3 on the player-template `+0x200` container (`0x23` `+0x3f`/`+0x43`)? | `0x4e2e3f..0x4e2e68` writes; `0x48e320`/`0x500da0` container API | Dump `FUN_00500da0`/`FUN_0048e320` readers; compare with `SO2GameSvrD` packer |
| U-2 | Does the `[npc+0x4c] == method` gate in `FUN_0050f6f0` hold for a freshly created local player? | `0x50f7c8` compare; `0x495660`→`FUN_00494f90` constructor sets `+0x4c` | Dump `FUN_00494f90` `+0x4c` initialization |
| U-3 | Is attr 2 "current life" in absolute units (`0x23`) or percent (`0x25`/`0x6d` byte)? | `0x25`: attr 1 = 100 + attr 2 = byte; `0x23`: attr 2 = dword, no attr 1 | HP-bar getter that reads attr 2 / attr 1 |
| U-4 | `0x24` `+0x18`: figure id or series for NPCs? | Same `npc+0xa8` slot; `FUN_00495660` figure writer; `0x4f0904` appearance-table reader; `0x51e0c2` stores `figure+1` into a resource lookup | Server-side `0x24` packer or the full `npc+0xa8` reader set |
| U-5 | Semantics of `FUN_004aa8a0` / `FUN_004aa660(npc,4,-1)` (cmd 8) | Call sites only | Disassemble both helpers |
| U-6 | Is the `+0xf0` byte / `+0xf1` dword / `+0xf5` dword triple the money block? | Applied to `player+0x65f0` via `FUN_005a6d50` (`0x4e2df9..0x4e2e21`); no money-specific reader observed yet | Disassemble `FUN_005a6d50` and the `player+0x65f0` container; cross-check the `SO2GameSvrD` packer |

---

## 5. Explicitly Verified as Correct (no action)

- `0x23` `+0x0a` camp → `npc+0xaa`, `+0x87` dword → `npc+0x25c`, `+0x8b` byte → `npc+0x260`,
  five `u16` stats at `+0x15..+0x1f`, `+0x23` attr 2 / `+0x2b` attr 0xf, `+0x2f`/`+0x33` words,
  `+0x35`/`+0x39` dwords, `+0x3d` word → `FUN_0050ab70`, `+0x10d` dword → `npc+0x264`.
- `0x25` snap model: 200/400 thresholds (`0x4e4c40..0x4e4c6f`, `0x4e4da1`), region/flag-`0x10`/
  attr-`0xc1&8` gates, move-to window `|Δ| > 50 && doing == 0` (`0x4e4d29..0x4e4d91`),
  `mode_val` nibble `(flags2 >> 1) & 0xf` → `[npc+0xf8]` (`0x4e4918`) **[superseded `2026-11-12` by `Task-11-05-17`: raw-word wording corrected]**, attr `0xc1` bit `0x2` from `flags2` bit 0 and bit
  `0x4000` from `(flags2 >> 1) & 0xf` (`0x4e49a3..0x4e4a24`), camp `flags1 & 7` → attr `0x9b`
  (`0x4e4e9d..0x4e4eb8`), hint/val8 decode (`0x4e4886..0x4e48a3`), hint 2 → flag `0x8000` +
  `[npc+0x33dc]` (`0x4e4bc1..0x4e4bd4`).
- `0x6d` `flag2 != 0` → flag `0x200000` (`0x4e4390`).
- cmd 8 net behavior (doing 5, frames `0x36`, life attr 2 = 1, flag `0x80`, attr `0xc1` = 0) and
  the dead restore path.
- cmd 10 full-dword frames (`0x4a400b..0x4a4011`).
- `0x24` paperdoll gating (`kind == 5` block at `0x4e32d0`, unguarded extra-slot loop at
  `0x4e34c7..0x4e352d`, `kind == 13` flag latch at `0x4e34a6..0x4e34c2`).

---

## 6. Triage & Task Allocation (`2026-11-11`)

> The original review findings above are unchanged. This section records the independent validity
> check and the remediation task allocation required by the repository review policy
> ([`docs/02_TASK_EXECUTION_FRAMEWORK.md`](../../02_TASK_EXECUTION_FRAMEWORK.md) §6 and
> [`docs/ENGINEERING_QUALITY_GATE.md`](../../ENGINEERING_QUALITY_GATE.md) §11).

### 6.1 Validation method

- Re-read the current Rust code at the cited files/lines (`crates/jx2-protocol/src/player.rs`,
  `crates/jx2-world/src/{sync,entity}.rs`, `crates/jx2-world/src/fsm.rs`).
- Re-disassembled the claimed regions from the canonical
  `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  (`19,681,280` bytes, `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`)
  with `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=… --stop-address=…`.
- Reproduced the round-2 verification table in §1; no new task is needed for those items.

### 6.2 Verdicts

| Finding | Verdict | Re-checked evidence | Notes / caveat |
| :--- | :---: | :--- | :--- |
| **HIGH-1** (`0x23` `+0x07/+0x08/+0x09`) | **Valid** | `VA 0x004e2bcf..0x004e2c02` re-disassembled: `+0x08`→`+0xa8`, `+0x07`→`+0xa9`, `+0x09`→`+0xae`, `+0x0a`→`+0xaa` | No five-element series is read by `FUN_004e2a90`; `0x24` `+0x18` remains U-4 |
| **HIGH-2** (`money`/`save_money` at `+0x3f/+0x43`) | **Valid with caveat** | `VA 0x004e2e3f..0x004e2e68` attrs 2/3; `VA 0x004e2df9..0x004e2e21` `+0xf0/+0xf1/+0xf5` → `player+0x65f0`; `VA 0x004e2f00` `+0x10d` → `npc+0x264` | The `+0xf0..+0xf9` block is a **money candidate** only (U-6); do not rename it to authoritative currency |
| **MEDIUM-1** (`0x25` flag trio + attr 1) | **Valid** | `VA 0x004e493d..0x004e4955` attr 1 = 100; `VA 0x004e48a6..0x004e48da` bits 6/5/7; `VA 0x004e4970..0x004e4996` three `FUN_0049bc70` calls | Attr 1 stays implicit in the percent life model |
| **MEDIUM-2** (`0x23` string slots) | **Valid** | `VA 0x004e2eb9..0x004e2ee6` `+0x8c`→`npc+0x1ec`; `VA 0x004e2b8f..0x004e2bc3` `+0xac`→`npc+0x84`; `VA 0x004e2eec..0x004e2ef8` `+0xcc`→`0x4abc00` | No title slot in `0x23`; title remains `0x24` `+0x10b` |
| **MEDIUM-3** (`0x23` applies `map_x`/`map_y`) | **Valid with caveat** | `VA 0x004e2e70..0x004e2eb1`; `VA 0x0050f7c8..0x0050f7de` method gate → `FUN_0050f2e0`; `VA 0x00553846..0x0055386a` `>>9`/`>>10` grid conversion | `map_x`/`map_y` are **MPS pixel coordinates**; the `[npc+0x4c]` method gate is not modelled (U-2) |
| **MEDIUM-4** (cmd 8 side effects) | **Valid with caveat** | `VA 0x004a2a60..0x004a2ef2` entry gate, `+0xf0` bit, misc clears, attr `0xc2`, buff purge ranges, frames | No buff/aura model exists yet; purge ranges handed to FEAT-13 (`U-5` helpers remain open) |
| **LOW-1** (`+0x31` attr `0x11`, `+0x0c`) | **Valid** | `VA 0x004e2d8d..0x004e2d99`, `VA 0x004e2dc4..0x004e2de0` | Naming/doc only |
| **LOW-2** (`exp` two dwords) | **Valid** | `VA 0x004e2c5e..0x004e2c6a` | Wire-compatible split |
| **LOW-3** (life-percent inference) | **Valid** (inference caveat) | `VA 0x004aa1d0..0x004aa20d` recomputes `npc+0x38a8`; `0x511c59`/`0x511cb3` consume it | Keep the inference comment; U-3 |
| **LOW-4** (orphaned entity fields) | **Valid** | Repo-wide non-test scan: `current_camp`, `min_flags`, `initial_command_*` have no production reader | Add/lift TODO anchors; do not remove |
| **LOW-5** (`0x24` `series` shares `npc+0xa8`) | **Valid** (flagged, not concluded) | `VA 0x004e3270..0x004e3273`; `VA 0x004f0904..0x004f0911` | U-4: do not rename until the figure-vs-series question is settled |

**Result:** 11/11 findings are valid or valid-with-caveat; **0 rejected**. Round-2 fixes in §1 and
the "verified correct" list in §5 require no action.

### 6.3 Task allocation

Per the repository rule, every HIGH/MEDIUM finding gets its own task and all LOW findings are
consolidated into one task. IDs follow the recommended fix order from §3.

| Finding | Task | Priority | Status |
| :--- | :--- | :---: | :---: |
| HIGH-1 | [`Task-11-05-01`](Task-11-05-01.md) — `0x23` identity header remap | `P0` | `[x] Completed` (fix review: [`REVIEW-Task-11-05-01.md`](REVIEW-Task-11-05-01.md); Low batch [`Task-11-05-08`](Task-11-05-08.md)) |
| HIGH-2 | [`Task-11-05-02`](Task-11-05-02.md) — `0x23` tail remap | `P0` | `[x] Completed` (fix commit `39ef10e`; fix review `2026-11-11` — Low batch [`Task-11-05-09`](Task-11-05-09.md)) |
| MEDIUM-2 | [`Task-11-05-03`](Task-11-05-03.md) — `0x23` string slots | `P1` | `[x] Completed` (fix implemented 2026-11-11; offsets/round-trip asserted in `player_normal_sync_string_*`, entity tests in `network_sync_tests`) |
| MEDIUM-3 | [`Task-11-05-04`](Task-11-05-04.md) — `0x23` login position | `P1` | `[x] Completed` (fix review `2026-11-11` accepted the position; new field-map defect and doc debt opened as [`Task-11-05-13`](Task-11-05-13.md) / [`Task-11-05-14`](Task-11-05-14.md)) |
| MEDIUM-1 | [`Task-11-05-05`](Task-11-05-05.md) — `0x25` non-local flag trio | `P1` | `[x] Completed` (fix commit `2f04e33`; two fix reviews `2026-11-11` — follow-ups [`Task-11-05-15`](Task-11-05-15.md) / [`Task-11-05-16`](Task-11-05-16.md) / [`Task-11-05-17`](Task-11-05-17.md)) |
| MEDIUM-4 | [`Task-11-05-06`](Task-11-05-06.md) — cmd 8 side effects | `P1` | `[x] Completed` (fix commit `ebdce06`, `2026-11-11`) |
| LOW-1..LOW-5 | [`Task-11-05-07`](Task-11-05-07.md) — consolidated LOW batch | `P2` | `[x] Completed` (fix commit `aae1a46`; fix review `2026-11-11` — the two Low evidence-hygiene findings it produced are **Fixed in-review** per framework §6.1: the §1.1 snippet label and the `player_tests.rs:140` comment) |

**Recommended execution order:** `01 → 02 → 03 → 04 → 05 → 06 → 07`. Tasks `01`–`03` share the
`S2cPlayerNormalSync` struct migration and should land consecutively; `04`–`07` are independent.

Open unknowns U-1..U-6 remain probe work inside the relevant tasks; they are not separate task
files because the client evidence does not yet support a conclusion.
