# Evidence: Item Template Catalog and Archive Profiles

- **Binary:** `C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`, 19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`. This is the JX2-VIP-2022 repack.
- **Date:** 2026-11-28
- **Confidence:** Observed loader, archive entries, and decoded table bytes. Row counts and key interpretation are derived. Asset profiles are identified individually.
- **Reproduce:** Run `objdump -d -M intel --start-address=0x004c5db0 --stop-address=0x004c6154 <binary>` and use the PACK extraction recipe in [skill-data-and-level-resolution.md](skill-data-and-level-resolution.md). Read archives under `D:/Games/Volam/Client-2021-Offline-Original/data`. For configured ASCII-hex entries, use the existing `jx2_data::load_tab_bytes_from_vfs` or independently hex-decode and run OpenSSL AES-256-CBC with the profile values in `crates/jx2-data/src/aes_tab.rs`. Count nonblank LF-delimited lines after the header. To obtain the strict numeric fixture count, require decimal digits throughout columns 2–4.
- **Used by:** [TASK-14-01](../tasks/FEAT-14/Task-14-01.md)

## Loader and identity

| ID | Anchor | Observation |
| --- | --- | --- |
| T1 | `0x004c5db0..0x004c5f40`, paths `0x0087427c..0x0087459c` | The initializer visits `book`, `cloth`, `cap`, `weapon`, `shoe`, `horse`, `usable`, `other`, `stone`, `ring`, `fu`, `quest`, `jue`, `gu_matrix`, `gu_insect`, `pet_book`, `cixiu`, `pet`, `cape`, `foot`, `badge`, `gem`, `surface`, `skill_app`, `gang_tokens`, `ornament`, `armory`, `plate_item`, `activity_item`, and `left_pearl` under `\settings\item\`, each with `.txt`. `surface.txt` uses the separate loader at `0x004c7930`. |
| T2 | `0x004c5f94..0x004c6153`, `0x004c78bd..0x004c78fb` | The common loader opens a table through `Shiina.dll!g_OpenTabFile`, starts after the header, and reads column 1 as display text and columns 2–4 as two byte-sized categories and a 16-bit detail number. It passes this composite key and the row payload into insertion at `0x004c8250`. REA pseudocode record `ev_f1f65b095e0802d0988059d59a97cc87e6383ce3f3e1ca2c2156a801ec463b31` corroborates the positional reads. |
| T3 | `package.ini` lines 7–8, `update_c.pak` entry `0x56519c04`, payload `0x1cafb82b` | The update archive precedes `settings_c.pak`. Its selected `xx_config.ini` has `Switch=1` and lists `weapon.txt`, `cloth.txt`, `cap.txt`, `shoe.txt`, `other.txt`, `ring.txt`, and other item paths. The lower `settings_c.pak` copy at entry `0xad1cf7` has `Switch=0`. The existing `jx2-data` loader in `src/loader.rs` applies the config to the bytes selected by the VFS. |

## Fixture values

`update_c.pak` is 1,448,394,196 bytes, SHA-256 `436da66229483b34ef0f70e0499a3bcc37e993883de42b56446e71f3206e25f9`. `settings.pak` is 2,494,662 bytes, SHA-256 `8ec328874c16c1c8bb1f9aa32e5f2e70e23cbe96e637a4087437e7adff249154`. `settings_c.pak` is 11,354,567 bytes, SHA-256 `883907ad39fb1133243a46839918ecd45fc488a8a5f0bac619b0e94b5fa61d23`.

| File and profile | Path hash, entry, payload | Rows and bytes |
| --- | --- | --- |
| Update `weapon.txt` | `0x8012e082`, `0x56528534`, `0x4bee9963` | 2,784 nonblank data rows and 2,764 with strict numeric keys. Decoded size 853,220, SHA-256 `d8c94b48af8a29a3c068a4720c449709b6655453d823c2f94853f491e2cedfff`. |
| Lower `settings.pak` `weapon.txt` | `0x8012e082`, `0x2605c6`, `0x16f01c` | 2,674 nonblank data rows and 2,654 with strict numeric keys. Plaintext size 814,816, SHA-256 `c1b14954bb157830c1cac69d1298f8e1571645837a72dedeb25e42af51f58c1f`. |
| Update `cloth.txt` | `0x470023f5`, `0x5651a3d4`, `0x52d092a5` | 3,112 nonblank rows with distinct numeric keys. Decoded size 832,780, SHA-256 `25bd7809026550c00a1eb8a991e246c08cfc866d7c9ecfa76dcbb3691b51e3b5`. |
| Update `usable.txt` | `0x6c24f7da`, `0x565234e4`, `0x49df6ae6` | 342 nonblank rows with distinct numeric keys. Plaintext size 89,270, SHA-256 `6d29491e01f8f797a67c1b16eff27c3d7e451bfee1a2c27c92a6060bc912a1db`. |
| Update `ring.txt` | `0xca521f07`, `0x5653cab4`, `0x4c43b4c4` | The archive entry carries packed field `0x1018fc80`, and its payload starts `02 00 00 00 68 fc 18 00`. The TSV count for this selected entry is pending container verification. The lower `settings.pak` entry `0x260bf6` yields a plaintext fixture with 3,242 rows. |

The weapon `(0, 0, 1)` appears on line 23 of both weapon profiles. Its weight is 35, price 1, durability 40, and required level 1. The update cloth `(0, 100, 1)` has weight 10, price 1, and durability 80. Update consumable `(1, 2, 1)` has price 2 and stack cap 999. Consumable `(1, 0, 125)` has cap 9,999. Column 7 of the update consumable table contains caps 10 (8 rows), 99 (3), 100 (1), 999 (315), and 9,999 (15). These values are catalog data.

## Unknowns

| ID | Owner | Verification condition |
| --- | --- | --- |
| U-1 | TASK-14-01 | Trace `Shiina.dll` integer-cell conversion and `0x004c8250` insertion with an explanatory row and duplicate key. The counts above use strict numeric cells as a reproducible file metric. |
| U-2 | TASK-14-01 | Verify the selected ring entry's `0x10000000` container through the existing VFS decoder. Compare decoded bytes and profile configuration before adding ring rows to a catalog count. |

## Addendum (2026-11-28)

U-2 is resolved. The selected ring payload contains two 12-byte fragment descriptors at payload offset `0x18fc68`. They point to `0x8` and `0x160b62` with NRV2B output sizes 2,097,152 and 279,712 bytes. Concatenate the two outputs, then apply the configured ASCII-hex transformation. The decoded ring table is 1,188,424 bytes, SHA-256 `00b47623c5dcab00c24be69c74746d209e3f79337e943149629d1849f04dab79`, with 3,554 distinct numeric keys beginning with `(0, 102, 1)`.

An independent probe through `Vfs::new(root, FindFileMode::PakFirst)`, `Vfs::load_package` for `update_c.pak` then `settings_c.pak`, and `jx2_data::load_tab_from_vfs` parsed `weapon.txt` (2,788 rows, 34 columns), `cloth.txt` (3,115, 34), `ring.txt` (3,554, 34), and `usable.txt` (342, 29). These parser counts are distinct from the nonblank and strict numeric line counts above. Reproduce the row counts by querying `TabDocument::row_count` and `col_count` for the four virtual paths.
