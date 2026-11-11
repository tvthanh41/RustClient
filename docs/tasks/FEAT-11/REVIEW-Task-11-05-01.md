# Task-11-05-01 — Fix Review of the `0x23` Identity Header Remap

- **Scope:** commit `a0237b1` (`fix(FEAT-11): remap 0x23 identity header to sex/figure/level
  (Task-11-05-01)`), i.e. `crates/jx2-protocol/src/{player.rs,lib.rs}`,
  `crates/jx2-world/src/{entity.rs,sync.rs,world.rs}`, and the `jx2-protocol` / `jx2-world` tests.
- **Reviewed specification:** [`Task-11-05-01.md`](Task-11-05-01.md); source review
  [`REVIEW-Task-11-05.md`](REVIEW-Task-11-05.md) §2 **HIGH-1**.
- **Reference binaries (re-verified before this review):**
  - Client: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`, `19,681,280` bytes,
    `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
  - Server: `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin`, `25,399,296` bytes,
    `SHA-256 = ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`.
- **Method:** `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=… --stop-address=…`
  for the PE client, and
  `objdump -D -b binary -m i386:x86-64 --adjust-vma=0x400000 --start-address=… --stop-address=…`
  for the ELF64 server (GNU binutils 2.43.1), plus the mandatory cargo test/clippy/fmt gates.
- **Verdict:** the fix is **accepted**; its binary premise is correct on both binaries and every
  AC is met. Four Low findings and one already-tracked inherited item are recorded below. No code
  was modified by this review; remediation is allocated to
  [`Task-11-05-08`](Task-11-05-08.md) and the existing [`Task-11-05-04`](Task-11-05-04.md).

---

## 1. Acceptance-Criteria Verification

| AC | Verdict | Evidence |
| :--- | :---: | :--- |
| **AC-1** — `sex` at `+0x07`, `figure` at `+0x08`, `level` at `+0x09`; offset test named `player_normal_sync_identity_offsets` | **Met** | `crates/jx2-protocol/src/player.rs:142-148,208-215` writes/reads the three bytes in order; `crates/jx2-protocol/tests/player_tests.rs:58-127` asserts `bytes[0x07]=1, bytes[0x08]=3, bytes[0x09]=87, bytes[0x0a]=5`, total `273`, and a dispatcher decode→re-encode byte equality. `cargo test -p jx2-protocol --test player_tests` → 7 passed. |
| **AC-2** — round trip preserves `sex/figure/level/camp/raw_0b/raw_0c`; no `series` field | **Met** | `player_tests.rs:129-230` (`player_normal_sync_roundtrip_identity`) asserts the wire bytes at `+0x07..+0x0c` and every decoded field. `series` / `raw_09` fields no longer exist (only the now-orphaned `FiveElementsSeries` type and its doc text remain — finding F2). |
| **AC-3** — stored on the local entity, no `series` fabrication | **Met** | `crates/jx2-world/src/sync.rs:244-302` (fresh spawn) and `:1068-1091` (`apply_player_fields`) set `sex`/`figure`/`level` and never touch `series`; `sync.rs:252-254` sets `FiveElementSeries::Unknown`. `network_sync_tests.rs:256-300` and `:304-338` pass. |
| **AC-4** — `RoleSex` wire `1 = Male`, `2 = Female`; `from_wire(0/3+) = None` | **Met** | `player.rs:12-34,36-41`; `player_tests.rs:11-21` asserts `u8::from` and all 253 non-wire bytes. |
| **AC-5** — obsolete helpers and exports gone; no dead-code warning | **Met** | Repo-wide `rg "encode_sex_and_series\|decode_sex_and_series"` → 0 matches; `crates/jx2-protocol/src/lib.rs:56-58` no longer exports them. `cargo clippy --workspace --all-targets -- -D warnings` → clean. |
| **AC-6** — `RE-FINDINGS.md` §3.7/§6.2 relabelled and cites U-4 | **Met** (landed in `7062f2a`) | `RE-FINDINGS.md:280` lists `+0x08` as `figure`; `:466` lists `+0xa8` as `m_FigureOrSeries` with the **U-4** caveat. |
| **AC-7** — workspace tests, clippy, fmt clean | **Met** | `cargo test --workspace` → exit `0`; `cargo clippy --workspace --all-targets -- -D warnings` → exit `0`; `cargo fmt -p jx2-protocol -p jx2-world -- --check` → exit `0`. |

Targeted suites re-run by this review: `player_tests` **7 passed**, `dispatcher_integration_tests`
**6 passed**, `network_sync_tests` **12 passed** — matching the task log.

---

## 2. Independent Binary Re-derivation

The fix rests on one claim: `0x23` carries three distinct identity bytes and **no** five-elements
series. Both binaries were re-disassembled from the canonical files.

### 2.1 Client `z_unpacked.exe` — `FUN_004e2a90`

```
4e2bcf: mov  dl,BYTE PTR [ecx+0x8]      ; packet+0x08
4e2bd2: mov  BYTE PTR [eax+0xa8],dl     ; KNpc+0xa8 = body figure
4e2bde: mov  dl,BYTE PTR [ecx+0x7]      ; packet+0x07
4e2be1: mov  BYTE PTR [eax+0xa9],dl     ; KNpc+0xa9 = sex
4e2bea: movsx cx,BYTE PTR [eax+0x9]     ; packet+0x09
4e2bf2: mov  WORD PTR [edx+0xae],cx     ; KNpc+0xae = level (word)
4e2bff: mov  dl,BYTE PTR [ecx+0xa]      ; packet+0x0a
4e2c02: mov  BYTE PTR [eax+0xaa],dl     ; KNpc+0xaa = camp
```

Additional confirmation obtained in this pass:

- `VA 0x004e2afe..0x004e2b15`: `movzx eax,BYTE PTR [edx+0x8]; push eax; call 0x495660` — the
  **figure** byte is the template-factory selector.
- `VA 0x00495660`: prologue initialises `[ebp-0x8]=0` (figure) and `[ebp-0x4]=1` (sex) at
  `0x004956de/0x004956d7`; the four cases set figure `0..3` and sex `1/1/2/2`; out-of-range input
  takes `ja 0x49578d` and keeps figure `0`. The creator stamps `npc+0xa9 = sex` (`0x0049588e`) and
  `npc+0xa8 = figure` (`0x0049589a`). Template strings verified at `0x009072a8`
  (`STR_G_MAN_STD`) and `0x009074a8` (`STR_G_WOMAN_SEXY`).
- `VA 0x0049aab3..0x0049aabd`: `movsx ecx,BYTE PTR [eax+0xa9]; cmp ecx,0x1; sete dl` — the name
  builder treats `1` as male, so the byte is a plain `1/2` value, not a packed nibble.
- `VA 0x004aa1e8..0x004aa20d`: `movsx edx,BYTE PTR [ecx+0xac]; imul edx,edx,0xc8; …;
  movsx edx,WORD PTR [ecx+0xae]; movsx eax,WORD PTR [eax+edx*2]; mov [ecx+0x38a8],eax` — a
  200-byte (100 × `u16`) per-camp row indexed by `npc+0xae`, confirming the **level** role.

### 2.2 Server `SO2GameSvrD_unpacked.bin` — `0x23` packer (`VA 0x00648bae`)

The packer copies raw bytes into its packet buffer (`-0x160(%rbp)`), with **no** shift/or packing:

```
648e12: movzbl 0xd0(%rax),%eax      ; player+0xd0
648e19: mov    %al,-0x158(%rbp)     ; packet+0x08 = figure
648e9d: movzbl 0xd1(%rax),%eax      ; player+0xd1
648ea4: mov    %al,-0x159(%rbp)     ; packet+0x07 = sex
648f42: movzwl 0xd6(%rax),%eax      ; player+0xd6 (u16)
648f49: mov    %al,-0x157(%rbp)     ; packet+0x09 = level low byte
648f53: movzbl 0xd2(%rax),%eax      ; player+0xd2
648f5a: mov    %al,-0x156(%rbp)     ; packet+0x0a = camp
```

This independently refutes the historical `(Sex & 0x0F) | (Series << 4)` claim: if the server
packed a high nibble, the client's `cmp ecx,1` male test would fail for every byte `>= 0x10`.
There is no high-nibble series on the `0x23` wire.

---

## 3. Code Verification Highlights

- `S2cPlayerNormalSync` is now offset-exact: `+0x07 sex`, `+0x08 figure`, `+0x09 level`,
  `+0x0a camp`, `+0x0b raw_0b`, `+0x0c raw_0c`, `+0x0d exp`; the struct still totals `273` bytes
  (`wLength = 272`), and `player_normal_sync_identity_offsets` proves the bytes at fixed offsets.
- `RoleSex` is a pure interpretation helper (`from_wire`), not the packet field type; anomalous
  bytes are stored raw (requirement 4) instead of rejecting the spawn.
- Fresh `0x23` spawn → `series = FiveElementSeries::Unknown`; a later `0x23` leaves a series set by
  `0x24` untouched (both paths asserted in `player_normal_sync_does_not_fabricate_series`).
- All five `WorldEntity` literals (production `world.rs` / `sync.rs`, tests) initialize `sex`,
  `figure`; no constructor defaults hide the new fields.
- The `deliver()` helper in `network_sync_tests` performs encode → `ProtocolDispatcher::decode_s2c`
  → `handle_packet`, so the AC-3 tests cross the real assembly seam (no direct handler calls).

---

## 4. Findings

### F1 — Low — anomalous-sex telemetry is skipped on the first (spawn) `0x23`

Requirement 7 of `Task-11-05-01` asks for a `tracing::debug!` when `RoleSex::from_wire` returns
`None` for a non-zero value. The check exists only in `apply_player_fields`
(`crates/jx2-world/src/sync.rs:1084-1090`), but the **fresh-spawn branch never calls that function**:
it builds the `WorldEntity` literal directly and returns after `spawn_entity`
(`sync.rs:244-302`). A server anomaly on the very first identity packet — the case the telemetry is
meant to expose — therefore produces no log.

The same split is a small two-sources-of-truth risk: the identity mapping is written in both the
spawn literal (`sync.rs:248-250`) and `apply_player_fields` (`:1071-1072`).

**Impact:** observability only; stored state is correct and `player_normal_sync_keeps_anomalous_sex_raw`
still passes. **Fix direction:** call one shared `log_anomalous_sex(p)` from `on_player_normal_sync`
before the branch split (it covers spawn + update), or route the spawn path through
`apply_player_fields`.

### F2 — Low — `jx2_protocol::FiveElementsSeries` is now orphaned and duplicates `jx2_world::FiveElementSeries`

`S2cPlayerNormalSync` no longer carries a series, so `FiveElementsSeries`
(`crates/jx2-protocol/src/player.rs:43-60`) and its re-export
(`crates/jx2-protocol/src/lib.rs:57`) have **no consumer anywhere in the workspace** (repo-wide
`rg FiveElementsSeries` → definition + re-export only). It also duplicates
`jx2_world::entity::FiveElementSeries` with a **divergent sentinel** (`None = 5` here vs
`Unknown = 0xFF` there), while `0x24` actually decodes `series` as a raw `i8`.

**Impact:** dead public API and a future trap if a consumer picks the wrong enum; no runtime effect
today. **Fix direction:** delete the protocol enum and re-export (the `0x24` raw `i8` is sufficient),
or, if a shared interpretation type is needed, reuse the `jx2-world` one with a single sentinel.

### F3 — Low — the refuted packed layout survives in `docs/tasks/FEAT-05/Task-05-03.md`

The completed FEAT-05 protocol spec still states:

- `docs/tasks/FEAT-05/Task-05-03.md:34` — `+0x07: u8 bRoleSexAndSeries ((Sex & 0x0F) | (Series << 4))`
- `:35` — `+0x08: u8 btLevel (Npc.m_Level)`
- `:64` — design bullet "split the `bRoleSexAndSeries` bitfield into `RoleSex` + `FiveElementsSeries`"

Both binaries contradict all three lines (§2). AC-6 fixed only `RE-FINDINGS.md`; the repository
anti-recurrence rule ("fix a key/identifier error ⇒ `rg` the whole repo and fix all instances") was
not applied to this file. This is the exact vector by which the old packing could be reintroduced.

**Impact:** documentation/spec drift only. **Fix direction:** append a dated correction note to
`Task-05-03.md` (do not delete the historical text) citing this review and the two VAs; do not
rewrite FEAT-05's historical record.

### F4 — Low (valid with caveat) — `level` is a sign-extended byte in the client, unsigned in Rust

The task's requirement 5 says "`levels 0..255` are positive". The client actually does
`movsx cx, BYTE PTR [eax+0x9]` then `mov WORD PTR [edx+0xae], cx`
(`z_unpacked.exe VA 0x004e2bea/0x004e2bf2`), then reads it back with
`movsx edx, WORD PTR [ecx+0xae]` (`VA 0x004aa1ff`) as an index into a 200-byte (100 × `u16`)
per-camp row (`VA 0x004aa1ef`). For a byte `128..255` the client's value is negative; the Rust
`u16::from(p.level)` keeps it positive. The network test asserts `level = 240 → 240`
("wire byte stored without sign-extension", `network_sync_tests.rs:277`), which is a deliberate
unsigned deviation for a byte that is already outside the client's valid table range.

**Impact:** none for valid levels (`0..=99`, at most `0..=127`); the divergence exists only for
out-of-range bytes. **Fix direction:** correct the doc/test wording to "the client sign-extends into
a signed word; the supported range is `0..=99` and the Rust store is deliberately unsigned" and let
the Task-11-06 consumer clamp/reject out-of-range level values.

### F5 — Already tracked — `on_player_normal_sync` still claims "the handler never calls `SetMpsPos`"

The new doc text was appended directly under the sentence the third review proved wrong
(`crates/jx2-world/src/sync.rs:214-217`; `REVIEW-Task-11-05.md` MEDIUM-3, U-2). This is **not** a
defect of Task-11-05-01 (position is out of scope) and is already owned by
[`Task-11-05-04`](Task-11-05-04.md); no new task is created.

---

## 5. Triage & Task Allocation

| Finding | Verdict | Severity | Evidence | Task |
| :--- | :---: | :---: | :--- | :--- |
| **F1** telemetry bypassed on spawn | Valid | Low | `sync.rs:244-302` vs `:1084-1090`; requirement 7 | [`Task-11-05-08`](Task-11-05-08.md) |
| **F2** orphaned/duplicated series enum | Valid | Low | repo-wide `rg FiveElementsSeries`; `player.rs:43-60`; `lib.rs:57` | [`Task-11-05-08`](Task-11-05-08.md) |
| **F3** stale FEAT-05 packed-layout spec | Valid | Low | `Task-05-03.md:34-35,64` vs `z_unpacked.exe 0x4e2bcf` + `SO2GameSvrD 0x648e12` | [`Task-11-05-08`](Task-11-05-08.md) |
| **F4** level sign-extension wording | Valid with caveat | Low | `z_unpacked.exe 0x4e2bea/0x4e2bf2/0x4aa1ef/0x4aa1ff` | [`Task-11-05-08`](Task-11-05-08.md) |
| **F5** stale `SetMpsPos` doc | Valid (duplicate) | — | `sync.rs:214-217` | [`Task-11-05-04`](Task-11-05-04.md) (existing) |

Per [`docs/02_TASK_EXECUTION_FRAMEWORK.md`](../../02_TASK_EXECUTION_FRAMEWORK.md) §6.1, the four Low
findings are consolidated into the single batch task `Task-11-05-08`; F5 is a documented duplicate
owned by the already-open `Task-11-05-04`. No finding was rejected.

**Recommended order:** `Task-11-05-08` is independent and can land at any time (it touches docs and
two small code spots); `Task-11-05-04` remains in the `01 → 02 → 03 → 04` sequence. Do not start
`Task-11-05-08`'s F1 change and `Task-11-05-02`/`03` in the same commit — both edit
`S2cPlayerNormalSync` / `on_player_normal_sync`.

---

## 6. Corrections Applied During This Review

- `REVIEW-Task-11-05.md` §6.3: `Task-11-05-01` status updated from `[ ] Planned` to `[x] Completed`
  to match the committed fix (branch `feat/FEAT-11-05-01-identity-remap`, commit `a0237b1`).
- `Task-11-05-01.md` status line now names the open fix-review batch (`Task-11-05-08`), per
  framework §6.4.
- Feature `INDEX.md` and `MASTER_TASK_INDEX.md` updated with the new batch task and counts.
