# Evidence: Overhead Health Bar Style Parity (`KNpcRes::PaintLife`)

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Binary:** `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` — 1,379,840 bytes — SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`
- **Date:** 2026-12-14
- **Confidence:** observed (`z_unpacked.exe` `KNpcRes::PaintLife` disassembly + `represent3.dll` `KRepresentShell3::DrawPrimitives` case `8` disassembly + paired video frame comparison + Rust `world_overlays.rs` inspection)
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x004f9650 --stop-address=0x004f98c0 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x10027280 --stop-address=0x10027360 D:/Games/Volam/Client-2021-Offline-Original/represent3.dll`
- **Used by:** TASK-22-95

## 1. Legacy `KNpcRes::PaintLife` Geometry & Primitive Submission (`z_unpacked.exe 0x004f9650..0x004f98be`)

`KNpcRes::PaintLife` computes the bar dimensions from the boss flag (`entity_flags & 0x4000`) and submits **1 or 2 borderless `KRUShadow` (`RU_T_SHADOW = 8`) quads** directly to `iRepresentShell::DrawPrimitives`:

| Property | Normal NPC / Player | Boss (`entity_flags & 0x4000`) | Anchor |
| :--- | :---: | :---: | :--- |
| Width (`w`) | `50` px (`0x32`) | `60` px (`0x3c`) | `0x004f9668..0x004f9694` |
| Height (`h`) | `3` px | `7` px | `0x004f9670..0x004f969c` |
| Z advance | `15` (`0x0f`) | `20` (`0x14`) | `0x004f9678..0x004f96a4` |
| Border / outline | **None (0 px)** | **None (0 px)** | Only `KRUShadow` fill quads emitted; no `KRURect` or expanded frame |
| Filled color | `0x0000FF00` / `0x00FFFF00` / `0x00FF0000` (player overrides `0x00EE0000`, `0x00FF00FF`) | Same | `0x004f9730..0x004f9820` |
| Empty remainder color | `0x00A0A0A0` (drawn only when `fill_w < w`) | Same | `0x004f987b` |

### 1.1 `represent3.dll` `RU_T_SHADOW` (`type == 8`) Rendering (`0x10026f10` -> `0x10027288`)

1. `KRepresentShell3::DrawPrimitives` dispatches `nType == 8` (`RU_T_SHADOW`) to `0x10027288`, reading `0x1c`-byte `KRUShadow` records (start `(x, y, z)`, end `(x2, y2, z2)`, `Color`).
2. `KNpcRes::PaintLife` emits:
   - Quad 1 (when `fill_w > 0`): `[x0, y0] .. [x0 + fill_w, y0 + h]` with the HP fill color.
   - Quad 2 (when `fill_w < w`): `[x0 + fill_w, y0] .. [x0 + w, y0 + h]` with `0x00A0A0A0` (rendered via `KRUShadow` alpha blending, never drawn underneath Quad 1).
3. Paired video frames (`original client.mp4` vs `rust client.mp4`) confirm the original client displays a clean, crisp, **borderless** `50×3` bright green bar above both the player and monsters, with a soft semi-transparent gray right-hand remainder when damaged.

## 2. Current Rust Defect (`crates/jx2-screens/src/world_overlays.rs:282-314`)

In `emit_entity_overlay`:

```rust
let bg_rect = RectI::new(cx - w / 2 - 1, cy - h - 1, w + 2, h + 2);
append_solid_box(
    &mut chrome_dl,
    bg_rect,
    unpack_rgba(hp.colors.empty_argb),
    [16, 16, 20, 220],
    z_bg,
);
```

This introduces three visual mismatches against `KNpcRes::PaintLife`:
1. **Unrequested 1px dark outline (`[16, 16, 20, 220]`)** expanding the normal bar from `50×3` to `52×5` (`+67%` vertical thickness) and giving it a heavy dark frame not present in the original client.
2. **Full-width opaque gray background** drawn behind the filled bar (`unpack_rgba(0x00A0A0A0)` sets alpha to `255` via `0xFF`), even at 100% HP, instead of emitting only the contiguous empty remainder `[x0 + fill_w, y0, w - fill_w, h]` with semi-transparent alpha when `fill_w < w`.
3. **Unnecessary overdraw**: `append_solid_box` emits 5 quads (1 fill + 4 border edges) for the track plus 1 quad for the fill (6 quads per entity) instead of 1 quad at full/zero HP or 2 non-overlapping quads at partial HP.

## 3. Target Parity Contract

- Draw **no border** around the HP bar (`bg_rect` is not expanded by `±1px`).
- Compute `x0 = cx - w / 2`, `y0 = cy - h`, and `fill_w = (hp.fill_width as i32).clamp(0, w)` (where `HealthBarDescriptor::fill_width` is computed as `(u32::from(clamped_life) * width) / 100` in `crates/jx2-world/src/nameplate.rs:94-101, 265`).
- If `fill_w > 0`: emit 1 borderless solid quad `RectI::new(x0, y0, fill_w, h)` with `unpack_rgba(hp.colors.fill_argb)`.
- If `fill_w < w`: emit 1 borderless solid quad `RectI::new(x0 + fill_w, y0, w - fill_w, h)` with the empty remainder RGB (`hp.colors.empty_argb`, `0xA0A0A0`) and semi-transparent alpha (`160` / ~63% opacity, matching `KRUShadow` alpha overlay in the original video).
