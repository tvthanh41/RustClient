# Evidence: Combat Skill Definitions and Level Resolution

- **Binary:** C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe, 19,681,280 bytes, SHA-256 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e. The companion Shiina.dll is from D:\Games\Volam\Client-2021-Offline-Original, 2,185,728 bytes, SHA-256 4ed822383bafc499f9daa996e7a16720d8702374e8665488179670d4e3365d92.
- **Date:** 2026-11-27
- **Confidence:** Binary calls, table contents, and script routines are observed. Level fixture values and archive selection are derived. The final runtime selection of a custom client profile was unobserved.
- **Reproduce:** Run PowerShell Get-FileHash on both binaries, then use objdump -d -M intel --start-address=<start> --stop-address=<end> <binary> on the ranges below. Run objdump -p on Shiina.dll to resolve export RVAs. For the archives, read the four little-endian u32 values at each entry offset, order hash/payload offset/size/packed size and flags. With flag 0x20000000, extract packed-size-and-flags & 0x07ffffff bytes and call decompress_jx2 from D:\Games\Volam\Jx2_2017_Research\scripts\extract_pak.py with the entry size. Verify SHA-256 on the resulting bytes. Count TSV records by splitting on LF, removing CR and empty lines, then counting rows after the header.
- **Used by:** [TASK-13-01](../tasks/FEAT-13/Task-13-01.md), [TASK-13-02](../tasks/FEAT-13/Task-13-02.md)

The binary describes the JX2-VIP-2022 repack. The table and script values below identify their own client roots and versions.

## Skill definition loading

| ID | Anchor | Finding |
| --- | --- | --- |
| S1 | z `0x0046c010..0x0046c096`, path VA `0x00866318` | The skill manager opens `\settings\skill\skills.txt` through IAT `0x0085f1b8` and keeps the table at manager `+0x98`. The initial open failure exits initialization. Two separately opened life-skill tables follow. |
| S2 | z `0x0046c2a7..0x0046c3a4`, `0x0046c974..0x0046c9b2` | Read case-sensitive columns `ID` with default −1 and `Type` with default −2. Signed remainder modulo 100 is stored as type. Accept `0 < ID < 65536` and `-2 < Type % 100 < 51`. Invalid rows log and continue. Successful rows retain their TSV row number. The ID-to-record map gets assigned for every successful row, so a later valid duplicate wins. |
| S3 | z `0x0046c426..0x0046c491`, `0x0046d118..0x0046d159` | Read `MaxLevel` with default 20 and `MaxExpandLevel` with the resulting `MaxLevel` as default. Ordinary skill lookup accepts a known ID and a level from 1 through `MaxExpandLevel` inclusive. `0x0046ceaf..0x0046ced2` has a separate level ceiling of 99 for the life-skill branch. |
| S4 | z `0x00462690..0x00462700`, path VA `0x00864a80` | The skill resource table loads separately through `g_OpenTabFile` from `\settings\skill\skill_res.txt`. Observed columns include animation clips grouped by mounted status, caster/target/persist visual and sound cues, icon, localized descriptions, and subskill owner IDs. |
| S5 | Rust `WorldSimulation::new` → `WorldState::from_vfs` → `SkillTable::from_vfs` | `crates/jx2-world/src/skill.rs` already owns one loaded ID table and exposes the public `SkillDef` fields `id`, `skill_type`, `max_level`, and `max_expand_level`. `WorldSyncHandler::on_npc_med_sync` consumes `is_valid_skill_level` for the kind-14 packet gate. Its synthetic fixtures construct `SkillDef` with a struct literal. The Rust type field currently retains the original table value and applies signed remainder only during row validation. |

## Asset profiles and observable fixtures

| Profile | Artifact identity and source location | Observation |
| --- | --- | --- |
| Repack with default archive priority | `Client-2021-Offline-Original/data/update_c.pak` entry `0x5650c424`, payload `0x558cd0e4`, path hash `0x0de8e5e0` | This slot-2 `skills.txt` yields 768,832 bytes after PAK decompression, SHA-256 `3e19c24d9d68d523c689d0754bc001d4927f09e45332cb304a12d0715b4e9844`. The resulting bytes are a single ASCII-hex record. The corresponding `skill_res.txt` at entry `0x56543894`, payload `0x55a25f28`, path hash `0xe3181eca`, also yields an ASCII-hex record, 1,292,928 bytes, SHA-256 `75e71af3395527cf3c38dba29daffca27351fad02edb8c9d69fa6d39415f451e`. |
| Repack plaintext archive fixture | `Client-2021-Offline-Original/data/settings.pak` entry `0x25fc26`, payload `0x2067ee`, path hash `0x0de8e5e0` | `skills.txt`, 420,046 bytes, SHA-256 `324adfe01d59b4425161104c54489d5a477942161349e6aee2d9c1d432326a92`, 2,418 nonempty data rows, 61 header cells, 2,403 accepted IDs under S2. This is the archive selected by the current FEAT-11 world fixture, which mounts `settings_c.pak` then `settings.pak` explicitly. |
| Modified 2021 loose override | `Client-2021-Offline/settings/skill/skills.txt` | 422,663 bytes, SHA-256 `98cc0401064e1656155fd0fd36ad8b7a3aaf622719aca294ba9a0416e1acd483`, 2,418 accepted IDs, 62 header cells including an empty trailing cell. |
| Eopi loose fixture | `ClientJX2Eopi/settings/skill/skills.txt` and `skill_res.txt` | Skills, 341,838 bytes, SHA-256 `fc7a4b75432206e174c8a7f2557c8c24aeb162f4f32d7302b64246fefe298a26`, 1,984 accepted IDs and 61 columns. Resources, 571,684 bytes, SHA-256 `8c1761d025d16a9d41b389c89dd74555dc34f76e751da0ff46422d005c7acc2e`, 1,575 data rows and 44 columns. |

The artifact hash and header shape determine the fixture counts. Both loose skill tables have ID 1 with type −1, max level 1, blank max-expand, cast range 96, burst time 17, missile ID 74, and the first default pair `skill_interrupt_rate=10`. The 2021 loose table has ID 27 with type 1, max level 7, range 300, burst time 18, missile ID 49, and the first default pair `skill_cast_interval=54`. A blank max-expand for ID 1 yields 1 via S3.

### Tab transformation before parsing

The selected repack update includes `\settings\xx_config.ini`, hash `0x4509d547`, entry `0x56519c04`, payload `0x1cafb82b`, 1,675 bytes, SHA-256 `6a8543535d5f1f241802e0c20215d72f8854a72e97f5bdf3864e3f7104c2e77b`. Its `[Main]` enables `Switch=1`, and `[FilePath_X]` lists `skill_res.txt` at `X_22` and `skills.txt` at `X_23`, with their full virtual paths. The lower `settings_c.pak` and `settings.pak` copies have `Switch=0`.

- The captured `z_unpacked.exe` thunk at `0x0085f1b8` resolves to `0x100c8e50`, `Shiina.dll!g_OpenTabFile`. `0x100c8e82..0x100c8ea8` checks the selected input path against the configured list before calling the table parser. `0x100be360..0x100be539` reads the config keys, and `0x10100004` contains the config path.
- The `0x100c8b00` parser's enabled branch calls `0x100c1cf0` at `0x100c8d5a`, installs the transformed buffer, and indexes the result at `0x100c8dc9`. The current Rust VFS path yields the pre-transform asset bytes. The original-clone VFS integration test observes the 768,832-byte result. The world skill test chooses the lower plaintext fixture explicitly.

## Per-level resolver

| ID | Anchor | Finding |
| --- | --- | --- |
| L1 | z `0x0046d159..0x0046d244`, `0x00593488`, vtable `0x00885134+0x10` | The combat skill lookup passes the original TSV table and row and the requested level to `0x0059ce20`. Its per-level cache at `object + level * 0x164 + 0x8c` guards `0x0059b140`, called once per level within the cached skill instance. |
| L2 | z `0x0059b140..0x0059b74f` | `0x0059b140` initializes scalar TSV attributes, then checks `DefaultAttrib1` through `DefaultAttrib20` with corresponding `DefaultValueN`. It matches known attribute keys through the base, cost, and missile registries before applying the paired integer value. The script is processed afterward, so a recognized script write takes precedence over a scalar fallback for the same field. |
| L3 | z `0x0059b770..0x0059ba6f`, group names at `0x00884290` in `0x20`-byte slots | An empty `LvlSetScript` leaves the static/default attributes. Otherwise the script is resolved and queried as `GetSkillLevelData(group_name, index, level)` with one result and index starting at 1 for each of six groups. Numeric −1 ends that group. Callback call failure logs and advances to the next group. String results are routed to `0x0059ba80` for base, cost, and missile attributes or `0x0059bc20` for damage, persistent state, and immediate magic attributes. An unexpected value type logs and exits the level evaluator. |
| L4 | Shiina exports at `0x100e5020`, `0x100e5130`, `0x100e5150`, `0x100e5540`, and `0x100e5560` | These resolve the callback result-type and value conversions and the stack-protection calls as `KLua::GetElemType`, `ValueToNumber`, `ValueToString`, `SafeCallBegin`, and `SafeCallEnd`. |
| L5 | `skillfunctions.lua` lines 95–160, 169–170, 187–239 | The standard script exports `GetSkillLevelData`. For base, cost, and missile it returns a comma-delimited attribute name and `floor(Link(level, points))`, or −1 for an exhausted group. Magic groups return a comma-delimited magic name and factor values, with per-factor defaults. `Link` uses the enclosing pair and the right endpoint's curve, defaulting to `Line`. Below/above the sampled interval it uses the first/last pair and corresponding outer endpoint curve. `Conic` uses a quadratic in the level. Fewer than two input points yield −1 from `Link`; a result such as `missle_damage_interval,-1` remains a string field value. |
| L6 | `skills.txt` ID 1 `LvlSetScript`, Rust `jx2-vfs::hash_bytes` and `VirtualFileSystem::read_file_by_hash` | Keep or reconstruct the legacy path bytes across data decoding. The GBK bytes for `\script\skill\普通攻击\普通攻击.lua` hash to `0x06e2458a`; hashing its UTF-8 bytes does not address that entry. Resource names and Vietnamese display text can occupy different encodings in the same row. Hash-only VFS reads address archives and omit loose files; a mixed-profile loader needs both a decoded disk path and the legacy archive hash under the existing find mode. |

### Script fixtures

All archive locations below are under `Client-2021-Offline-Original/data`.

| Virtual path or skill | Path hash, archive offset, length and SHA-256 | Observable fixture |
| --- | --- | --- |
| `\script\skill\skillfunctions.lua` | `0x1fda0695`, `update_c.pak` payload `0x4b1abb8f`, 7,046 bytes, `f0d4e6184a5d791db8c53533afc1c8cf6d60bfaafdc6ae22e56c9693dd1dbe67` | Source of L5. The lower `script.pak` copy differs, so archive precedence changes the selected source. |
| ID 1, `普通攻击.lua` | `0x06e2458a`, `script.pak` payload `0xf40f8`, 982 bytes, `b2d12b8bdea5ef17bc9b9c5c4e4746e1d5c414d47fce24c56e59ebcd7a258df1` | Level 1 preserves `skill_interrupt_rate=10` from TSV defaults, yields `missle_damage_interval=-1`, and has an empty cost group. |
| ID 26, `金钟罩.lua` | `0x3f99b945`, `update_c.pak` payload `0x4a77ff60`, 1,495 bytes, `c4d8834058ab9f6efebc3b10b2a26b3b5fd76c43b829bc4bf1fd7738be98cca4` | Mana cost at levels 1/6/10 is 5/6/8. Subskill 1 probability at levels 4/5/7/10 is 0/8/10/15. Effect and display persist times are 180 at all ten levels in this override. Data was read from the script and evaluated using the L5 formula, with no client execution. |

## Unknowns

| ID | Owner | Verification condition |
| --- | --- | --- |
| U-1 | TASK-13-01 | The Rust equivalent of the selected-profile tab transformation is unverified. Use the explicit plaintext fixture for definition tests. To claim default repack profile support, verify the original selected protected payloads against a decoded table fixture and keep selected-archive provenance visible on the VFS-to-world path. |
| U-2 | TASK-13-02 | Coverage beyond the standard declarative callback and selected scripts is open. Establish a corpus of alternate callbacks, dependencies, and return values before treating every `LvlSetScript` as resolved. |
| U-3 | TASK-13-02 | The exact layered influence of equipment, server adjustment opcodes, and `\settings\skill\skill_adjust.txt` is outside static TSV-plus-script resolution. Validate at the runtime consumer before deriving final live costs, cooldowns, or damage. |

## Addendum (2026-11-27)

U-1's asset-decoding contract is resolved for the two pinned Original-profile fixtures. The missing production Rust adapter remains owned by TASK-13-01 and its data-loader prerequisite.

- `objdump -p Shiina.dll` resolves `0x100c1cf0` to `KAes::CBC_AESDecryptStr`, `0x100be360` to `KAes::Init`, and `0x100be5a0` to `KAes::CheckNeedBeDecoded`.
- `0x100c8b9f..0x100c8cb9` assembles two 16-byte, NUL-terminated asset constants. At entry to this range the key string is at `[esp+0xa4]` and the IV string is at `[esp+0x90]`. There is one four-byte push before the final stores. `0x100c8d15..0x100c8d5e` copies the two strings into the CBC call.
- `0x100c1d50..0x100c1e4f` prepares the key with ASCII `0` padding to 32 bytes and the 16-byte IV. It opens an AES-256-CBC transform. The stream consumes ASCII hex. Independent decoding with Node's `crypto.createDecipheriv` verifies PKCS#7 padding for both files. With automatic padding disabled, the final bytes are twelve `0x0c` bytes and fourteen `0x0e` bytes, respectively.
- Apply this transform at the tab-data opening boundary for the enabled, listed virtual paths after the VFS selects and decompresses the payload. `missles.txt` and `missle_res.txt` already yield TSV from the same update package. The format for a custom profile follows its own selected contents and configuration.

| Original update asset | Decoded bytes | Decoded SHA-256 | Data rows × header cells |
| --- | ---: | --- | --- |
| `skills.txt` | 384,404 | `f8474edd0694e97f1446285442c9c8eadb2176d750f852133e1d6e19e091a1fb` | 2,234 × 61. All 2,234 rows pass S2 with distinct IDs, and 2,196 have `LvlSetScript`. |
| `skill_res.txt` | 646,450 | `9e470e3a119f7c66b6b5cff04be51538b7bfc7a6421276b68f2d035a3af00a5c` | 1,774 × 44. |

The decoded `skills.txt` preserves the ID 1 and ID 27 sample values above. Decoded ID 26 has type 2, max level 10, blank max-expand, range 1,800, burst time 37, no missile ID, and `skill_interrupt_rate=10`. The modified 2021 loose fixture instead gives ID 26 range 9,999.

Run the following Python probe from the RustClient workspace using the MSYS2 Python and Node available on the host. It prints only artifact hashes and table dimensions.

```python
from pathlib import Path
import hashlib
import json
import mmap
import re
import struct
import subprocess
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, "../Jx2_2017_Research/scripts")
from extract_pak import decompress_jx2

root = Path("../Client-2021-Offline-Original")
assembly = subprocess.check_output([
    "objdump", "-d", "-M", "intel", "--start-address=0x100c8b9f",
    "--stop-address=0x100c8cba", str(root / "Shiina.dll"),
], text=True)
sp, registers, stack = 0, {}, {}
for line in assembly.splitlines():
    op = line.rsplit("\t", 1)[-1].strip()
    if op.startswith("push "):
        sp -= 4
    match = re.fullmatch(r"mov\s+([abcd]l),(0x[0-9a-f]+)", op)
    if match:
        registers[match[1]] = int(match[2], 16)
    match = re.fullmatch(r"mov\s+BYTE PTR \[esp\+(0x[0-9a-f]+)\],(0x[0-9a-f]+|[abcd]l)", op)
    if match:
        value = registers[match[2]] if match[2] in registers else int(match[2], 16)
        stack[sp + int(match[1], 16)] = value

def c_string(offset):
    data = bytearray()
    while stack[offset]:
        data.append(stack[offset])
        offset += 1
    return bytes(data)

decrypt = """
const fs = require('node:fs');
const crypto = require('node:crypto');
const {key, iv, data} = JSON.parse(fs.readFileSync(0, 'utf8'));
const cipher = crypto.createDecipheriv('aes-256-cbc', Buffer.from(key, 'hex'), Buffer.from(iv, 'hex'));
process.stdout.write(Buffer.concat([cipher.update(data, 'hex'), cipher.final()]));
"""
with (root / "data/update_c.pak").open("rb") as file:
    with mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as archive:
        for entry in (0x5650c424, 0x56543894):
            path_hash, offset, size, packed = struct.unpack_from("<4I", archive, entry)
            data = decompress_jx2(archive[offset:offset + (packed & 0x07ffffff)], size)
            assert re.fullmatch(rb"[0-9A-F]+", data)
            cipher_input = json.dumps({
                "key": c_string(0xa4).ljust(32, b"0").hex(),
                "iv": c_string(0x90).hex(),
                "data": data.decode("ascii"),
            }).encode("ascii")
            decoded = subprocess.check_output(["node", "-e", decrypt], input=cipher_input)
            rows = [line.rstrip(b"\r").split(b"\t") for line in decoded.split(b"\n") if line.rstrip(b"\r")]
            print(hex(path_hash), len(decoded), hashlib.sha256(decoded).hexdigest(), len(rows)-1, len(rows[0]))
```

### Packaged level-script coverage

The selected Original skill table contains 2,196 rows with a nonempty level-script path. These map to 1,832 distinct hashes when calculated with the legacy signed-byte filename hash. For the census, read each row's raw `LvlSetScript` cell, strip outer ASCII whitespace, normalize slash and ASCII case, and apply `jx2-vfs` `hash_bytes`. Traverse the readable archive indexes in numeric `package.ini` slot order and select the first entry for each hash. Decompress and look for the exact ASCII text `skillfunctions.lua`. This measures local artifact availability and source resemblance.

| Archive selection | Distinct script hashes resolved | Skill rows represented |
| --- | ---: | ---: |
| Present archives declared in Original `package.ini` | 399, including 397 in `update_c.pak` and 2 in `settings_c.pak` | 510 |
| Original declared archives plus explicit base `script.pak` | 1,815 | 2,179 |

Original `package.ini` (254 bytes, SHA-256 98f4fe4aa56e55a601529c5ded3d18b6259567150192d3d4a0dca5f5e780ad04) names `script_c.pak` in slot 11. The observed Original data directory supplies `script.pak` (1,397,176 bytes, SHA-256 a69f1c650baaa1923b1ef92fe727b75cbd28aad200b8b5155fda7f9c253d98da). The modified `Client-2021-Offline` `package.ini` (250 bytes, SHA-256 c27d31e99fbe7c3a794c3e091b900fdfed837a0b6aabb10b4a8ff512dfac3acf) names `script.pak` in slot 11. ID 1's script fixture is available through the explicit base archive. ID 26's fixture is in the selected update archive.

The 1,815 resolved payloads all contain the `skillfunctions.lua` text. The 17 archive-unobserved references correspond to IDs 713, 904, 906, 907, 908, 1639, 1640, 1662, 1664, 1665, 1666, 1667, 1703, 1751, 30134, 30184, and 30189. Under U-2, verify lookups in the intended runtime profile and evaluate representative scripts before treating this census as coverage of callback execution.

## Addendum (2026-11-27) — Archive profile ownership

[TASK-13-18](../tasks/FEAT-13/Task-13-18.md) owns the original-profile portion of U-1. TASK-13-01 uses the explicit plaintext fixture and retains archive precedence. TASK-13-18 verifies the selected-profile wrapper on the VFS-to-parser path before any default-profile parity claim.


## Addendum (2026-11-27) — Declarative script corpus audit

An exhaustive scan of `Client-2021-Offline-Original/data/script.pak` across all entries containing `skillfunctions.lua` confirmed that **2,066 / 2,066** scripts define the declarative `SKILL = { ... }` table and **0** define a custom `function GetSkillLevelData` override. This bounds `U-2`: a pure-Rust declarative parser and `Line`/`Conic`/`Link` evaluator in `jx2-combat` handles the entire observed corpus deterministically, returning an explicit `UnsupportedSkillScript` error if any future or custom script deviates from the declarative subset.


## Addendum (2026-11-27) — Signed remainder count in `settings.pak`

Correction to the `settings.pak` row above: `z_unpacked.exe` (`0x0046c30b..0x0046c332`) computes `Type % 100` using x86 signed `cdq; idiv ecx` (`-1 % 100 == -1`, which satisfies `-2 < -1 < 51`). Consequently, the 15 rows with `Type == -1` (including ID 1) are accepted, yielding **2,418** accepted IDs in `Client-2021-Offline-Original/data/settings.pak` rather than `2,403` (which resulted from Python's Euclidean `% 100`).

## Addendum (2026-12-01) — Repack startup profile

The `update_c.pak` row above measures an explicit archive fixture. The executable's [startup package order](kui-legacy-skin-widget-bindings.md#package-order-and-theme) establishes the actual first match for this install. The [skill icon lookup](kui-legacy-skin-widget-bindings.md#slot-bindings-and-skill-icons) identifies the selected resource table and its native path prefix. For `Shiina.dll`, use the measured digest linked in the KUi audit's artifact header. The digest in this file's original header transposes two characters.
