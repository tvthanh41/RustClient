# Evidence: Mounted Combat Reaction Missing `.ani` Visual Eviction

- **Binary / Artifacts:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 repack)
  - `D:\Games\Volam\Client-2021-Offline-Original\settings\npcres\有坐骑行为关联表.txt` — `71,162` bytes — SHA-256 `bc90b7d0d8a3731704568e0405e73f831080bea8717669e263c3771e1f3426c7`
  - `D:\Games\Volam\Client-2021-Offline-Original\settings\npcres\无坐骑行为关联表.txt` — `65,994` bytes — SHA-256 `751d5815b0977f48e8876d6276f0c11bcebde261d0de9da2feea7b03371ba717`
  - `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log` — `46,375` bytes — SHA-256 `441b996175d082138e2ce171383b1c6938442986cc1ec1786c7039d2ddb4c8c3`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`124,422` unique PAK entry hashes)
- **Date:** 2026-12-14
- **Confidence:** `observed` (live client log + video correlation, `z_unpacked.exe` disassembly, full 4-body + `RD_HORSE` PAK census, Rust source inspection)
- **Reproduce:**
  ```powershell
  $exe = "$env:TEMP\z_unpacked.exe"
  objdump -d -M intel --start-address=0x004a1473 --stop-address=0x004a151b $exe
  objdump -d -M intel --start-address=0x005f2540 --stop-address=0x005f2989 $exe
  objdump -d -M intel --start-address=0x005f4290 --stop-address=0x005f4420 $exe
  ```
- **Used by:** [TASK-22-88](../tasks/FEAT-22/Task-22-88.md)

---

## 1. Live Incident & Log Correlation

During live play (`20261214-0422-18.5884028.mp4`, character `abtant`, `dw_id = 46761`, `娇小女主角` / `FM_EFF`, mounted and attacked by `Cung Liệp` archers), the player's entire paperdoll (rider + horse) vanished briefly whenever an attack triggered a mounted combat reaction (`Block` when an attack missed/was parried, or `Hurt` on hit), leaving only the overhead nameplate and HP bar until the timed reaction ended and returned to `Stand`.

`logs\jx2-client.log` (`2026-12-14T04:19:31Z..04:22:28Z`, lines `82..234`) logged repeated failures at the exact timestamps of the clip:
- `visual resource load failed entity_key=EntityKey(1v1) dw_id=46761 error=player body '娇小女主角': missing body at '\image\player\FM_EFF\骑马空手格档.ani': VFS error: Không tìm thấy tệp ảo: Mã băm: 0x30C8CB8B` (`Block`, `S2C 0x26 cmd 6`)
- `visual resource load failed entity_key=EntityKey(1v1) dw_id=46761 error=player body '娇小女主角': missing body at '\image\player\FM_EFF\骑马被击.ani': VFS error: Không tìm thấy tệp ảo: Mã băm: 0x4341D448` (`Hurt`, `S2C 0x26 cmd 5`)

---

## 2. Legacy Client Behavior (`z_unpacked.exe`)

1. **`KNpc::Paint` (`0x004a1473..0x004a1516`, `0x004a2369..0x004a23a8`):**
   - Maps `m_Doing == 2` (`Hurt`) to `action_id = 5` (`0x004a1497`), `m_Doing == 3` (`Block`) to `action_id = 6` (`0x004a14d9`), and `m_Doing == 4` (`Dodge`) to `action_id = 7` (`0x004a150c`), then calls `0x004fb330` -> `KNpcRes::SetAction` (`0x005f2540`).
2. **`KNpcRes::SetAction` (`0x005f2540..0x005f2986`) & `LoadPartAnimation` (`0x005f4290..0x005f441f`):**
   - For players (`[this+0x20] < 4`, `0x005f2571..0x005f25db`), resolves `(is_mounted = [this+0x608] != 0, weapon_type, action_id)` through the loaded `无坐骑行为关联表` / `有坐骑行为关联表` (`0x00aec568`) and action-name table (`0x00b0c5e8` -> `0x00aec4d8`).
   - Loops peer slots `slot = [this+0x618]..=[this+0x61c]` (`0 = head, 1 = body, 2 = leg, 3 = mount`, `0x005f25eb..0x005f2614`) and calls `0x005f4290(slot, action_name_ptr)` (`0x005f265b`).
   - `0x005f4290` invokes `IModel::LoadAnimation` (`vtable+0x14` at `0x005f43e9`), retrying once without the optional `[this+0xdb0]` subdir (`0x005f43f2..0x005f4404`). If the `.ani` is still missing, it returns `0` (`0x005f4400`).
   - **Critical parity contract (`0x005f2660..0x005f2668`):**
     ```asm
     005f265b: call 0x5f4290
     005f2660: test eax, eax
     005f2662: jne  0x5f2669
     005f2664: jmp  0x5f2979   ; early return — existing IModel parts stay intact
     ```
   - `KNpcRes::SetAction` **never destroys or hides** any player `IModel` part when an action `.ani` is absent:
     - If slot `0` (body `.ani`) is missing, `SetAction` returns immediately and all parts (`head`, `body`, `leg`, `mount`) keep playing their previous animation.
     - If slots `0..=2` (body `.ani`) exist and slot `3` (`RD_HORSE` mount `.ani`) is missing, slots `0..=2` play the new clip and `SetAction` returns early at slot `3`, leaving the mount in its previous animation.

---

## 3. Full 4-Body + `RD_HORSE` `.ani` Corpus Census

Checking every non-empty action entry in `有坐骑行为关联表.txt` and `无坐骑行为关联表.txt` against all 4 player body directories (`MA_STD`, `MA_SUP`, `FM_SEX`, `FM_EFF`) and `RD_HORSE` across `data\*.pak` + loose files:

### 3.1 Mounted (`有坐骑行为关联表.txt`)

| Action column | Fully present | Missing `.ani` entries (`Y` = exists, `N` = missing) |
| :--- | :---: | :--- |
| `战斗站立` | `3/9` | `双持匕首骑马战斗站立`, `骑马单手类战斗站立`, `骑马双手类战斗站立`, `骑马琴战斗站立`, `骑马空手战斗站立` (`4/4 bodies=N`, `RD_HORSE=Y`); `骑马双手类法师站立` (`FM_SEX/FM_EFF=N`) |
| `警戒站立` / `普通站立` / `行走` / `奔跑` | `7/9` each | `骑马双手类法师{站立,行走,奔跑}` (`FM_SEX/FM_EFF=N`); `骑马琴{站立,行走,奔跑}` (`MA_STD/MA_SUP=N`) |
| `被击` (`Hurt`) | `2/3` | `骑马被击` (`MA_STD=N`, `MA_SUP=N`, `FM_SEX=N`, `FM_EFF=N`, `RD_HORSE=Y`) |
| `格档` (`Block`) | `0/7` | `双持匕首骑马格档`, `骑马单手类格档`, `骑马双手类格档`, `骑马琴格档`, `骑马空手格档` (`4/4 bodies=N`, `RD_HORSE=N`); `骑马弓格档`, `骑马枪格档` (`4/4 bodies=Y`, `RD_HORSE=N`) |
| `闪避` (`Dodge`) | — | All rows empty (falls back to `骑马空手站立`, which is `Y` for all 4 bodies + `RD_HORSE`) |
| `击退` (`Knockback`) | `0/2` | `骑马弓击退`, `骑马枪击退` (`4/4 bodies=Y`, `RD_HORSE=N`) |
| `击倒` (`Knockdown`) | `0/2` | `骑马弓击倒`, `骑马枪击倒` (`4/4 bodies=Y`, `RD_HORSE=N`) |
| `死亡` (`Death`) | `1/1` | None |
| `攻击1` / `攻击2` | `2/5` each | `骑马单手类攻击00/01`, `骑马双手类攻击00/01`, `骑马琴攻击00/01` (`4/4 bodies=N`, `RD_HORSE=N`) |

### 3.2 Unmounted (`无坐骑行为关联表.txt`)

- `格档` (`4/9` present): `双持匕首格档` & `爪格档` (`4/4=N`), `空手格档` (`FM_SEX=N`), `弓格档` (`MA_STD=N`), `琴格档` (`MA_STD/MA_SUP=N`).
- `击退` (`0/1` present): `击退` (`4/4=N`).
- Gender-exclusive weapon stances (`双手类法师*`, `灵剑*`, `琴*`) are absent on the opposite-sex body dirs.
- Unarmed `NormalStand` (`骑马空手站立.ani` when mounted, `空手普通站立.ani` when unmounted) exists for all 4 player body dirs (and `RD_HORSE` for mounted).

---

## 4. RustClient Root Cause

1. **`switch_player_visual_action_inner` (`crates/jx2-world/src/player_visual.rs`):**
   - Calls `load_animation` for `action_res.body_ani_path` and (when mounted) `action_res.mount_ani_path`, propagating `PlayerVisualError::Missing` as `Err`.
2. **`WorldRenderBridge::reconcile_active_entities_slice` & `finish_visual_load` (`crates/jx2-world/src/render_bridge.rs`):**
   - On `PendingVisualKind::PlayerClipSwitch`, when `switch_player_visual_action` returns `Err`, `reconcile_active_entities_slice` falls through to `load_player_visual_full`.
   - `build_player_visual_cached` also fails with `PlayerVisualError::Missing`, and `finish_visual_load` executes `self.visuals.remove(&key)`, deleting the player's cached `PaperdollCharacter` for the entire reaction duration (`8..17` ticks) until `entity.doing` returns to `Stand` and triggers a full reload.
3. **Initial full build (`build_player_visual_inner`, `crates/jx2-world/src/player_visual.rs`):**
   - If a player has no cached visual yet (spawns directly into `Hurt`/`Block`/`Knockback`/`FightStand`, or changes equipment/mount mid-reaction), `build_player_visual_inner` also fails with `PlayerVisualError::Missing` instead of falling back to `NormalStand` (weapon-specific, then unarmed).
