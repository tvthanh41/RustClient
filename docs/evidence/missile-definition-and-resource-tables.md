# Evidence: Missile Definition and Resource Tables

- **Binary:** C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe, 19,681,280 bytes, SHA-256 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e. D:\Games\Volam\Client-2021-Offline-Original\Shiina.dll, 2,185,728 bytes, SHA-256 4ed822383bafc499f9daa996e7a16720d8702374e8665488179670d4e3365d92.
- **Date:** 2026-11-27
- **Confidence:** Table loading, lookup instructions, and source rows are observed. Duplicate disposition and histogram counts are derived. Runtime movement behavior is a separate subject.
- **Reproduce:** Use objdump -d -M intel --start-address=<start> --stop-address=<end> <binary> on the ranges below. Reproduce the exact byte and row census using the PAK entry procedure in [skill-data-and-level-resolution.md](skill-data-and-level-resolution.md), or use Get-FileHash on the loose counterparts.
- **Used by:** [TASK-13-08](../tasks/FEAT-13/Task-13-08.md)

## Loaders and ID contracts

| ID | Anchor | Finding |
| --- | --- | --- |
| M1 | z `0x0046ad30..0x0046b242`, path VA `0x008660d8` | Open `\settings\skill\missles.txt` using `Shiina.dll!g_OpenTabFile`. Traverse all data rows after the header. The ID default is −1, valid IDs are 1 through 65535, and an invalid ID aborts the loader. The map keyed by ID is assigned the current definition index on each row at `0x0046af1e..0x0046af39`, so the last definition row for the same ID wins. |
| M2 | z `0x0046af53..0x0046b221`, string VAs `0x00866138..0x008661e4` | Read `Name` and named numeric columns `Type`, `LifeTime`, `Height`, `Speed`, `ZSpeed`, `ZAcceleration`, `CollidRangeW`, `CollidRangeH`, `DamageRangeW`, `DamageRangeH`, `Param1`, `Param2`, `AutoExplode`, `MoveKind`, and `DamageNumLimit`. The integer reads pass 0 as the default, except for `DamageNumLimit`, which passes −1 at `0x0046b1ff`. The resource index is separate from these fields. |
| M3 | z `0x0045caf0..0x0045cb34`, `0x0045cbd0..0x0045cf00`, path VA `0x00864750` | `\settings\skill\missle_res.txt` is a separate lazy resource table. An ID lookup checks its cache and validates the same positive-u16 range. On a cache miss it converts the requested ID to decimal text and calls table vtable slot `+0x08` at `0x0045cc97`. It memoizes a missing row and continues without resource data for that ID. |
| M4 | Shiina `0x100c8e50..0x100c8ead` → `0x100c8af0` → `0x100c8a70` → constructor `0x100c8210` → vtable `0x10100d54+0x08` → `0x100c7f60..0x100c7fff` | The table row lookup scans the first column from the top and returns on the first exact text match. `missle_res.txt` therefore selects the first occurrence when resource rows repeat. |
| M5 | z `0x0045cd01..0x0045ceff`, strings at `0x008647d4..0x00864844` | Resource columns consist of fly/collision/vanish SFX and sounds, blur count/interval, and light radius/color. Content includes GBK names and comma-delimited effect references. Preserve path bytes while using the render and audio resource readers. |

## Fixture provenance and samples

| Profile | Artifact | Source and observed counts |
| --- | --- | --- |
| Repack selected update | `missles.txt` | `Client-2021-Offline-Original/data/update_c.pak` entry `0x5654a7c4`, payload `0x4b08d7a9`, path hash `0xfb65dfbf`, 25,361 bytes, SHA-256 `000a9ecfcfe76e1e7ac9d00674ecace3d94398c3f63b3f19bf34212cd3723628`. Plaintext TSV with 480 data rows, 478 IDs, and 17 columns. Duplicates are 434 and 437. |
| Repack selected update | `missle_res.txt` | Same archive entry `0x565374e4`, payload `0x054acfd1`, path hash `0xb74d2409`, 28,381 bytes, SHA-256 `36912c2b43005ffd283ee7721596a56af009b1d0a4ae45ac24dee2c3c571a5cd`. Plaintext TSV with 474 data rows, 470 IDs, and 11 columns. Duplicates are 433, 434, 437, and 544. |
| Repack lower plaintext fixture | `missles.txt` and `missle_res.txt` | `Client-2021-Offline-Original/data/settings_c.pak` entries `0xad40c7` and `0xad3347`, payloads `0xa3878b` and `0xa3ac89`, respectively. Definitions, 30,019 bytes, SHA-256 `d912352cbd1f7809c43e5fb468f1ea4a8c87acf5023d8a5fd6033b8b58bf23ab`, 578 rows and 575 IDs. Resources, 31,958 bytes, SHA-256 `b7926af9c5af51d40e2c27cfcbb0f346fb5e6d00e609e89647bc22588ea9a46b`, 563 rows and 559 IDs. `settings.pak` has identical copies. |
| Eopi loose fixture | `missles.txt` and `missle_res.txt` | `ClientJX2Eopi/settings/skill`. Definitions, 23,679 bytes, SHA-256 `c1c97142ec64af43f93738c1893da257ca4ffd500694d68ad9a835ab96c589d9`, 445 rows and 442 IDs. Resources, 26,755 bytes, SHA-256 `4fec2dd3be4b2af7ea3e67c752ea526ec0f4edbaa4fa204e46b46f1430278998`, 431 rows and 428 IDs. |

- Selected update and Eopi loose examples agree on missile 1 (`LifeTime=2`, `Height=1`, `Speed=0`, `MoveKind=0`), missile 2 (15, 60, 50, 1), and missile 74 (2, 1, 0, 0). Each of these rows has a blank damage limit, yielding −1 via M2.
- In the selected update there are 300 explicit move-kind 0 rows, 167 kind 1, 11 kind 3, and 2 blank. The Eopi loose counts are 278, 155, 10, and 2. Raw `Type` values span 0 through 4 in both fixtures. These are separate columns.
- In the selected update, 20 unique definition IDs lack a resource row, including 162, and 12 unique resource IDs have no definition row, including 490. The ID-join test can exercise both cases. The duplicate definition rows for 434 and 437 agree on their numeric parameters, so a conflicting synthetic pair is necessary to prove first-versus-last behavior.

## Unknowns

| ID | Owner | Verification condition |
| --- | --- | --- |
| U-1 | TASK-13-08 | The units and interpretation of each `Type`/`MoveKind` combination belong to the runtime consumers. Keep raw numeric values until the corresponding spawn/tick branch has been traced. |
| U-2 | TASK-13-08 | Full visual and audio cue decoding requires real entries from the resource resolver and representative model/audio assets. A missing resource row is an observable supported case. |
