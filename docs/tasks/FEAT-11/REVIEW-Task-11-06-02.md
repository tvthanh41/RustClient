# Task-11-06-02 Implementation Review — 2026-11-12

Reviewed commit: `7a39d0cd2be5c5a4be15820b74d92f248f1f298a`.
**Verdict: Changes required.** Two Medium findings remain open. No behavior fixes
were made during this review; documentation/comment corrections were fixed in-review.

## Findings

### M1 — Reject unresolved required parts before returning a successful build

`player_visual.rs:313-343` treats every resolved character part and mount as
optional. The default resolver returns `None` when a referenced equipment table
has no candidates; it does not necessarily return an error. Consequently a
mounted request can return `Ok` with no head, body, leg or mount, and the report
looks unmounted. The bridge cannot distinguish that result from a usable model.

**Observed reproduction:** load the real registry, replace StandardMale's
`head_table`, `body_table`, `leg_table`, and `mount_table` with distinct nonexistent
table names, then call `build_player_visual` for figure 0, sex 1, mounted true,
NormalStand. Result: `Ok`, all four parts absent. The five original tests remain green.
Missing an individual required part produces the same silent omission. Enforce
the declared default character-part contract and the requested mount state,
returning a contextual typed failure. Keep legitimately absent weapon sides optional.

### M2 — Validate finite player geometry before admitting models

`player_visual.rs:462-499` checks mesh counts and clip lookup, but does not check
renderer-consumed floats. `MeshFile::parse` permits NaN/Infinity, and the existing
normal-NPC boundary already supplies additional validation in `visual_resources.rs`.
This new player path bypasses that invariant for every part, including weapons.

**Observed reproduction:** read `\image\player\m2_bd_mod101.mesh` from the real
VFS. Read the little-endian position-array offset at file bytes `0x9c..0xa0` and
replace the first position float with `f32::NAN`. Serve that file through a
DiskFirst overlay with the original three packages. Building figure 0, sex 1,
unmounted, NormalStand returns `Ok`; the returned body's first vertex x is NaN.
The geometry can therefore reach scene/GPU consumers with invalid coordinates.
Reject non-finite geometry across all player parts with contextual typed errors;
scan positions, normals, UVs, weights and mesh matrices rather than patching just
the demonstrated coordinate. Audit socket/pose admission at the same boundary.

## Binary validation and scope

Re-verified the canonical executable SHA-256:
`83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
It is the private-server repack, not proof of official VNG gameplay rules.

```powershell
Get-FileHash C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe -Algorithm SHA256
& C:/msys64/ucrt64/bin/objdump.exe -d -M intel --start-address=0x00495660 --stop-address=0x004958a0 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe
```

Observed: cases 0..3 stamp figure/sex as 0/1, 1/1, 2/2, 3/2;
`0x49588e`/`0x49589a` store sex/figure. Invalid input keeps identity bytes 0/1,
but `0x4956d0` initializes the template index to -1, the out-of-range jump at
`0x4956ef` bypasses all template selections, and `0x49579b..0x4957a2` passes
that index to the creator. Therefore the Rust StandardMale visual fallback is
an explicit policy, not observed invalid-input resource parity. Corrected that
overstatement without changing the approved visual fallback behavior.

M1/M2 are Rust error-boundary findings and make no binary/gameplay claim.
Production composition remains the explicitly planned public-library handoff to
11-06-08; animation semantics belong to 03, item mapping to FEAT-14/16, and the
already documented default mount/seat limitation remains owned by 08. These are
not new findings. No official-client parity is established by the eight successful
builds (all four figures, mounted and unmounted).

## Verification

- Original player integration target: 5 passed.
- Independent probes: all eight identity/mount combinations build; missing-table
  and NaN-overlay defects reproduced. Temporary probe files and overlays removed.
- `cargo test --workspace`: exit 0.
- `cargo clippy -p jx2-world --all-targets -- -D warnings`: passed.
- `cargo fmt -p jx2-world -- --check`: passed before review edits; rechecked afterward.

## Triage and execution order

| ID | Severity / Verdict | Evidence | Disposition |
| :--- | :--- | :--- | :--- |
| M1 | Medium / Valid | Real registry with absent part tables returns successful incomplete build; optional branches at 313-343 | [Task-11-06-17](Task-11-06-17.md) |
| M2 | Medium / Valid | Real body mesh with first x=NaN returns Ok; count-only gate at 468-478 | [Task-11-06-18](Task-11-06-18.md) |
| D1 | Documentation / Valid | Builder comment promised unchanged mounted clips; implementation/test use mounted table; test comment claimed rider socket despite root fallback | Fixed in-review; comments corrected |
| D2 | Documentation / Valid | Factory invalid-input template index remains -1; identity defaults alone do not prove standard resource fallback | Fixed in-review; code/task claims bounded to observed identity bytes and explicit Rust fallback |

Execute **17 -> 18 -> re-review 02 -> 03**. Both tasks edit the player builder,
error variants and integration target; implement sequentially after approval.
02 is reopened; no AC or task is closed by allocating remediation.
