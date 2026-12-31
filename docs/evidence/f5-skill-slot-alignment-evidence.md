# Evidence: F5 Tab 0 Skill Slot Alignment (`SkillBox_*` vs. `Main0` Painted Frames)

- **Artifacts:**
  - Route 11 pad `0xf2ac33c8` (`技能树_丐帮净衣.ini`): `D:\Games\Volam\Client-2021-Offline-Original\data\shiina.pak`, offset `37,871,958`, `6,985` bytes (uncompressed), SHA-256 `99ee730fb0f78b203004789a95869fb4e9bba16f38850a28fd326be5723cf24c`
  - Route 11 background sprite `0xa887089a` (`\UImage\第三版\j技能\w武功技能\g丐帮净衣\g丐帮净衣_大面版.spr`): `shiina.pak`, offset `28,838,324`, `111,389` bytes (uncompressed), SHA-256 `41811db7d4733a4e979115f02bb38a17100bb5f7b92f7f92da08753d4b71e619`
  - Right-column skill icon sprites (`uimage.pak`): `2328` (`0x2dec4337`, compressed), `2329` (`0xf9c3f8dc`, `36×36`, offset `(0, 0)`), `2330` (`0x5455ccea`, `36×36`, offset `(0, 0)`), `103` (`0xab6120cb`, `36×36`, offset `(0, 0)`)
- **Date:** 2026-12-31
- **Confidence:** `observed` (direct PAK extraction, SPR RLE pixel decoding, and Rust source inspection)
- **Reproduce:** Decode `0xf2ac33c8` and `0xa887089a` from `shiina.pak`; compare each `[SkillBox_*]` rect shifted by `-([Main0].Left, [Main0].Top)` against the bright `38×38` frame bounding box (`1 px` border around a `36×36` inner opening) in `Main0` frame 0.
- **Used by:** Pending user review before creating a remediation task (legacy data drift vs. client-side override).

---

## 1. Root Cause Summary

The visual misalignment shown in the screenshot (the three vertically stacked right-side skill slots on F5 Tab 0, with the white rounded-corner frame peeking above and to the right of each colored skill icon) is **baked into the legacy `shiina.pak` route INI coordinates**, not caused by a bug in `RustClient`'s layout, draw-list, or renderer code.

- `crates/jx2-screens/src/host/skill_screen/f5_layout.rs` loads `[Main0]` and `[SkillBox_*]` verbatim without shifting them.
- `crates/jx2-screens/src/host/skill_screen/f5_panel.rs` (`draw_f5_overlay`, lines 625–633) draws each skill icon at `sbox.rect` (`w.absolute`) with `stretch: true`.
- `crates/jx2-ui/src/render/draw_list/emit.rs` emits `Main0` with `stretch: false`, and `crates/jx2-ui/src/render/renderer.rs` (`quad_destination`, lines 1045–1050) applies `entry.offset_x`/`entry.offset_y`, which are both `(0, 0)` for `0xa887089a` (`320×331` canvas, `320×331` frame 0).
- Both `Main0` and `SkillBox_0..13` are children of `Main`, so `MainHead` / `normalize_legacy_f5_frame_width` (`TASK-22-100`) affects them identically and does not create any relative offset between them.

---

## 2. Route 11 (`0xf2ac33c8`) Pixel Measurement

In `0xf2ac33c8`, `[Main0]` is at `(-2, -6)` relative to `[Main]`. Each painted slot frame in `0xa887089a` is `38×38` px (`1 px` white/gray border surrounding a `36×36` inner opening).

| Widget | Skill ID | INI `(Left, Top)` | Sprite-space `(x, y)` | Painted `38×38` border bbox | Inner `36×36` opening | Needed fix `(dx, dy)` |
| :--- | ---: | :--- | :--- | :--- | :--- | :--- |
| `SkillBox_0` | 103 | `(91, 26)` | `(93, 32)` | `(92, 32)..(129, 69)` | `(93, 33)` | `(0, +1)` *(outer border flush)* |
| `SkillBox_1` | 104 | `(41, 78)` | `(43, 84)` | `(42, 83)..(79, 120)` | `(43, 84)` | `(0, 0)` |
| `SkillBox_2` | 105 | `(91, 79)` | `(93, 85)` | `(92, 83)..(129, 120)` | `(93, 84)` | `(0, -1)` |
| `SkillBox_3` | 109 | `(141, 78)` | `(143, 84)` | `(142, 83)..(179, 120)` | `(143, 84)` | `(0, 0)` |
| `SkillBox_4` | 107 | `(31, 134)` | `(33, 140)` | `(32, 139)..(69, 176)` | `(33, 140)` | `(0, 0)` |
| `SkillBox_5` | 108 | `(91, 129)` | `(93, 135)` | `(92, 134)..(129, 171)` | `(93, 135)` | `(0, 0)` |
| `SkillBox_6` | 106 | `(151, 134)` | `(153, 140)` | `(152, 139)..(189, 176)` | `(153, 140)` | `(0, 0)` |
| `SkillBox_7` | 110 | `(41, 200)` | `(43, 206)` | `(42, 205)..(79, 242)` | `(43, 206)` | `(0, 0)` |
| `SkillBox_8` | 112 | `(91, 200)` | `(93, 206)` | `(92, 205)..(129, 242)` | `(93, 206)` | `(0, 0)` |
| `SkillBox_9` | 111 | `(141, 200)` | `(143, 206)` | `(142, 205)..(179, 242)` | `(143, 206)` | `(0, 0)` |
| `SkillBox_10` | 113 | `(91, 263)` | `(93, 269)` | `(92, 268)..(129, 305)` | `(93, 269)` | `(0, 0)` |
| **`SkillBox_11`** | **2328** | **`(251, 50)`** | **`(253, 56)`** | **`(253, 53)..(290, 90)`** | **`(254, 54)`** | **`(+1, -2)`** |
| **`SkillBox_12`** | **2329** | **`(251, 141)`** | **`(253, 147)`** | **`(253, 144)..(290, 181)`** | **`(254, 145)`** | **`(+1, -2)`** |
| **`SkillBox_13`** | **2330** | **`(251, 231)`** | **`(253, 237)`** | **`(253, 234)..(290, 271)`** | **`(254, 235)`** | **`(+1, -2)`** |

In the screenshot, `SkillBox_11..13` cover the left border (`x=253`) and bottom border (`y=90/181/271`) while leaving `2 px` of the top white frame (`y=53..55`) and `2 px` of the right white frame (`x=289..290`) exposed — matching `fix = (+1, -2)` to the pixel.

---

## 3. Cross-Route Audit (`shiina.pak` Right-Column Slots, `Left >= 240`)

All 12 uncompressed route INIs in `shiina.pak` that include a right-side column (`Left >= 240`) were checked against their respective `320×331` `Main0` `_大面版.spr` files:

| Route INI Hash | `[Main0]` `(Left, Top)` | Right-Column Slots (sprite-space → inner hole, fix `(dx, dy)`) |
| :--- | :--- | :--- |
| `0xf2ac33c8` | `(-2, -6)` | `SkillBox_11`: `(253,56)→(254,54) (+1,-2)`; `SkillBox_12`: `(253,147)→(254,145) (+1,-2)`; `SkillBox_13`: `(253,237)→(254,235) (+1,-2)` |
| `0x46eea6d8` | `(0, -7)` | `SkillBox_12`: `(253,55)→(254,54) (+1,-1)`; `SkillBox_13`: `(253,146)→(254,145) (+1,-1)`; `SkillBox_14`: `(253,236)→(254,235) (+1,-1)` |
| `0xa0ac6f7d` | `(0, -4)` | `SkillBox_11`: `(254,54)→(254,54) (0,0)`; `SkillBox_12`: `(254,146)→(254,145) (0,-1)`; `SkillBox_13`: `(254,236)→(254,235) (0,-1)` |
| `0xfe3e39f6` | `(-3, -3)` | `SkillBox_12`: `(253,53)→(254,54) (+1,+1)`; `SkillBox_13`: `(253,145)→(254,145) (+1,0)`; `SkillBox_14`: `(253,235)→(254,235) (+1,0)` |
| `0x2d4c9c27` | `(0, -8)` | `SkillBox_13`: `(253,56)→(254,54) (+1,-2)`; `SkillBox_14`: `(253,146)→(254,145) (+1,-1)`; `SkillBox_15`: `(253,236)→(254,235) (+1,-1)` |
| `0x43742c90` | `(1, -1)` | `SkillBox_12`: `(253,53)→(254,54) (+1,+1)`; `SkillBox_13`: `(253,145)→(254,145) (+1,0)`; `SkillBox_14`: `(253,235)→(254,235) (+1,0)` |
| `0x30f24cc2` | `(-1, -3)` | `SkillBox_13`: `(253,53)→(254,54) (+1,+1)`; `SkillBox_14`: `(253,145)→(254,145) (+1,0)`; `SkillBox_15`: `(253,235)→(254,235) (+1,0)` |
| `0xa23ce166` | `(0, -7)` | `SkillBox_13`: `(254,55)→(254,54) (0,-1)`; `SkillBox_14`: `(254,147)→(254,145) (0,-2)`; `SkillBox_15`: `(254,237)→(254,235) (0,-2)` |
| `0xbceb6c6e` | `(-1, -1)` | `SkillBox_13`: `(253,53)→(254,54) (+1,+1)`; `SkillBox_14`: `(253,146)→(254,145) (+1,-1)`; `SkillBox_15`: `(253,234)→(254,235) (+1,+1)` |
| `0xe5b72c74` | `(0, -7)` | `SkillBox_13`: `(253,55)→(253,54) (0,-1)`; `SkillBox_14`: `(253,147)→(253,145) (0,-2)`; `SkillBox_15`: `(253,237)→(253,235) (0,-2)` |
| `0xfac5f5d4` | `(1, -1)` | `SkillBox_13`: `(253,53)→(254,54) (+1,+1)`; `SkillBox_14`: `(253,144)→(254,145) (+1,+1)`; `SkillBox_15`: `(253,234)→(254,235) (+1,+1)` |
| `0x72ae08b6` | `(1, -1)` | `SkillBox_13`: `(253,53)→(254,54) (+1,+1)`; `SkillBox_14`: `(253,144)→(254,145) (+1,+1)`; `SkillBox_15`: `(253,234)→(254,235) (+1,+1)` |

11 of 12 routes share the exact same painted slot opening coordinates in their `Main0` sprite: `(254, 54)`, `(254, 145)`, and `(254, 235)` (`0xe5b72c74` is shifted 1 px left at `x=253`).

---

## 4. Remediation Options (No Code Changed Yet)

No code was modified because `RustClient` faithfully renders the legacy `shiina.pak` coordinates, and changing them introduces an intentional deviation from the original PAK files:

1. **Keep strict legacy parity (no code change):** Accept the 1–2 px drift baked into `shiina.pak`.
2. **Minimal client-side snap in `compose_legacy_f5_layout_with_tabs`:** Snap right-column `SkillBox_*` (`Left >= 240`, `Main0` width 320) to the painted `Main0` slot openings (e.g., `spr_x = 254`, `spr_y ∈ {54, 145, 235}` — or detect the 1 px border offset dynamically from the sprite). For `0xf2ac33c8`, that shifts `SkillBox_11..13` by `(+1, -2)` so they sit centered inside their `38×38` borders.
   - Note: `crates/jx2-screens/tests/skill_screen_tests.rs:1442–1454` derives the expected `UseLevelLabelBtn` rect dynamically from `rect_of("SkillBox_11")`, so shifting the widget keeps level labels and hit-testing aligned automatically.

---

## 5. Unknowns

- **`U-F5-ALIGN-1`:** The 10 route INIs without a right column (`Left < 240`) were not pixel-audited for `SkillBox_0..10` drift (beyond Route 11 `0xf2ac33c8`, where `SkillBox_2` is 1 px too low and `SkillBox_0` is 1 px too high relative to the inner opening).
