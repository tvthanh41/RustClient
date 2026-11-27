# FEAT-13: Combat, Martial Arts Skills & Missile Trajectory
## Martial Arts Skill Trees, Projectile Trajectory Engine & Combat Visual Feedback

The [FEAT-13 task index](../tasks/FEAT-13/INDEX.md) links the implementation plan, verified evidence, and acceptance checks.

> **Metadata:**
> - **Feature ID:** `FEAT-13`
> - **Priority:** `P1 (Core Gameplay)`
> - **Complexity:** `9/10`
> - **Estimated Duration:** `7 sessions (~35 hours)`
> - **Legacy Kingsoft Modules:** `z.exe` (`KSkill`, `KMissle`, `settings/skill/skills.txt`, `settings/skill/missles.txt`)
> - **Target Rust Crate:** `crates/jx2-combat`

> [!NOTE]
> Reverse-engineering verification has since recorded exact `z_unpacked.exe`, `Shiina.dll`, and `SO2GameSvrD` binary findings in [skill-data-and-level-resolution.md](../evidence/skill-data-and-level-resolution.md), [combat-learned-skill-sync.md](../evidence/combat-learned-skill-sync.md), [combat-cast-command-and-timing.md](../evidence/combat-cast-command-and-timing.md), [missile-definition-and-resource-tables.md](../evidence/missile-definition-and-resource-tables.md), [missile-s2c-sync-and-remove.md](../evidence/missile-s2c-sync-and-remove.md), [missile-spawn-tick-and-presentation.md](../evidence/missile-spawn-tick-and-presentation.md), [combat-overhead-feedback.md](../evidence/combat-overhead-feedback.md), [combat-status-sync-and-death.md](../evidence/combat-status-sync-and-death.md), and [combat-quickbar-and-shortcuts.md](../evidence/combat-quickbar-and-shortcuts.md).
> The authoritative executable task breakdown lives in [`docs/tasks/FEAT-13/INDEX.md`](../tasks/FEAT-13/INDEX.md) (`TASK-13-01`..`TASK-13-19`, including split atomic sub-tasks), which supersedes the original Section 4 outline below. Key RE corrections over the original outline include:
> - **Data paths & mutexes:** `\settings\skill\skills.txt`, `\settings\skill\skill_res.txt`, `\settings\skill\missles.txt`, `\settings\skill\missle_res.txt`, and `\settings\skill\skill_mutex.ini` (`[SkillCDShare]`), with AES-256-CBC hex-wrapped tables controlled by `\settings\xx_config.ini` in the Original profile.
> - **Wire opcodes:** Queued attack uses `C2S 0x23` / `S2C 0x26` (command `3` / `0x19`); learned-skill levels arrive via `S2C 0x32` subtype `3` with supplemental modifiers in `S2C 0x6e` (`0x3b`/`0x44` are item records); missiles use `S2C 0x2b` and `0x75`; overhead numeric feedback uses `S2C 0x35`, `0x36`, and `0x37`; local status sync uses `S2C 0x4d`, `0x81`, and `0x82`.
> - **Input & QuickBar bindings:** In the sampled `UiConfig.ini` profile, `Q/W/E/A/S/D/Z/X/C` trigger `ShortcutSkill(0..8)` (selecting a skill onto the cursor/active slot), `1–8` trigger `ShortcutUseItem(0..7)`, `F1–F8` toggle UI screens, `LButton` runs `Mouse_Action()` (movement fallback), and `RButton` runs `Mouse_Force1()` (target/ground cast).

---

## 1. High-Level Overview

Martial arts combat is the core soul of *Võ Lâm Truyền Kỳ 2* (Swordsman Online 2). The skill and combat subsystem integrates a tightly coordinated chain of mechanics:

1. **Sect Skill Trees & Martial Arts Data (`\settings\skill\skills.txt`):**
   - Ten major sects with distinct martial arts routes: *Thiếu Lâm* (Fist, Staff, Sabre), *Võ Đang* (Taoist, Lay), *Nga Mi* (Buddhist, Lay), *Đường Môn*, *Cái Bang*, etc.
   - Each skill defines: skill level (`1..20+`), weapon requirements, Mana (*Nội lực*) and Stamina cost, cooldown duration, cast range, and target type (Self, Ally, Enemy, Ground coordinate).
2. **Skill Casting Pipeline:**
   - **Wind-up / Charge Stage (Doing `7`):** The character enters a channeling or stance animation with an underfoot aura ring. Knockback or hitstun can interrupt the skill before release.
   - **Cast Execution Stage (Doing `8`):** Triggers the sword-swing or palm-strike animation, plays cast audio, emits the `C2S 0x23` command `3` attack packet to the server, and starts the cooldown timer.
   - **Recovery / Backswing Stage:** Completion frames before returning to `Stand` (`1`) and accepting the next action.
3. **Projectile & Spell-Ray System (`KMissle`):**
   - Most ranged techniques (such as *Đường Môn* throwing knives, *Võ Đang* sword qi, and *Cái Bang* dragon palms) spawn a `KMissle` projectile entity:
     - **Trajectory:** Stationary AoE traps (`MoveKind 0`), straight flight (`MoveKind 1`), rotated launch (`MoveKind 2`), and target-homing (`MoveKind 3`), plus independent vertical arc motion (`z_speed`, `z_acceleration`).
     - **Collision Detection:** Projectiles step across the subworld grid (`10` MPS sub-steps) and check terrain barriers and region NPC occupancy.
     - **Lifecycle:** Upon colliding with a target/barrier or exceeding lifetime/bounds, the projectile enters collision/vanish presentation phases and returns its slot to the pool.
4. **Floating Combat Text & Five-Elements Status Effects:**
   - Overhead numeric feedback above targets: normal damage, critical hits, dodges, and experience gain rendered with sprite aliases and per-kind tick lifetimes.
   - Status effects (poison, frost/slow, stun, burn, and protective buffs) synchronized by the server (`S2C 0x4d`/`0x81`/`0x82`) with death preservation for eligible buff IDs (`0x96..=0xa3`).
5. **Skill Shortcuts & QuickBar:**
   - Assigning skills and items to left/right mouse slots, skill shortcut keys (`Q/W/E/A/S/D/Z/X/C` in the sampled profile), and paged item QuickBar slots (`1–8`, `Shift+1–8`, `Ctrl+1–8`).

---

## 2. Priority Assessment & Cross-Platform Strategy

- **Priority: P1 (Core Gameplay).** Without the combat subsystem, players can only walk across maps without fighting monsters, leveling up, or participating in *Tống Kim* battlefields.
- **Rust Modernization Strategy:**
  - Kingsoft's legacy `KMissle` manager relies on a fixed `1,024`-slot pool and single-threaded loops that degrade frame times when hundreds of projectiles are active simultaneously.
  - The `jx2-combat` crate uses a cache-friendly generational `SlotMap` projectile store (`MissileEngine`) and deterministic fixed-tick (`18` TPS) simulation:
    - Handles `2,000` concurrent active projectiles in release builds within `< 1 ms` CPU budget per tick.
    - Drives responsive client-side cast and projectile prediction while treating server HP, damage feedback, and status updates as authoritative.

---

## 3. Sub-Features Breakdown

1. **SUB-13.1: Skill & Missile Data Loaders (`SkillTable` & `MissileTable`)**
   - Load and parse `\settings\skill\skills.txt`, `\settings\skill\missles.txt`, `\settings\skill\missle_res.txt`, and `\settings\skill\skill_mutex.ini`, including AES-256-CBC hex-wrapped tables when configured by `xx_config.ini`.
   - Resolve per-level attributes from TSV defaults and `LvlSetScript` curve definitions (`Line`, `Conic`, `Link`).
2. **SUB-13.2: Learned Skill Roster & Cooldown Engine (`LocalSkillRoster` & `CombatCooldowns`)**
   - Track learned skill base levels (`S2C 0x32` subtype `3`) and supplemental modifiers (`S2C 0x6e`).
   - Track action/cooldown deadlines on the 18 TPS world clock, shared cooldown groups (`[SkillCDShare]`), and UI cooldown fractions (`0.0..=1.0`).
3. **SUB-13.3: High-Throughput Projectile Engine (`MissileEngine`)**
   - Spawn projectiles from cast release events or `S2C 0x2b` sync packets, step trajectories (`MoveKind 0..=3` and vertical arcs), detect terrain/entity collisions, and retire expired/removed (`S2C 0x75`) instances.
4. **SUB-13.4: Overhead Combat Feedback & Status Lifecycle (`OverheadFeedbackQueue` & `LocalStatusTable`)**
   - Buffer up to 20 overhead numeric events per entity (`S2C 0x35`/`0x36`/`0x37`) with per-kind tick lifetimes and alternating `+15`/`-15` offsets.
   - Manage local player status bits/deadlines (`S2C 0x4d`/`0x81`/`0x82`), death preservation (`0x96..=0xa3`), and UI/entity visual descriptors.
5. **SUB-13.5: QuickBar & Combat Input Controller (`QuickBarState` & `CombatInputRouter`)**
   - Persist QuickBar slot assignments (`C2S 0x29`), render slot cooldown overlays, route skill shortcut selection/binding (`ShortcutSkill` / `DirectShortcutSkill`), and dispatch right-click target/ground casts vs. left-click movement.

---

## 4. Session Task Decomposition (Original Outline — Superseded)

> [!NOTE]
> The original 7-task outline below is preserved for historical context only. Execute the verified 19-task / 43-ticket plan in [`docs/tasks/FEAT-13/INDEX.md`](../tasks/FEAT-13/INDEX.md).

### TASK-13-01: Parse and Load `skills.txt` & `missles.txt` Databases
- **Estimated Duration:** `5.0 hours`
- **Priority:** `P1`
- **Session Goal:** Create the `jx2-combat` crate and read all parameter columns from `\settings\skill\skills.txt` and `\settings\skill\missles.txt` via `jx2-data`.
- **Reference:** Extracted `skills.txt` in `Jx2_2017_Research`.
- **Input:** Skill configuration text tables.
- **Output:** `crates/jx2-combat/src/data/skill_def.rs`, `crates/jx2-combat/src/data/missile_def.rs`.
- **Definition of Done (DoD):**
  - [ ] Successfully load 1,000+ martial arts skills across all sects.
  - [ ] Look up skills by ID and compute exact parameters per skill level.
  - [ ] Unit tests load the full table cleanly.
- **Test Command:**
  ```powershell
  cargo test -p jx2-combat --test skill_data_tests
  ```

---

### TASK-13-02: Implement Cooldown Engine & Cast Precondition Validator
- **Estimated Duration:** `4.5 hours`
- **Priority:** `P1`
- **Session Goal:** Build cast precondition checks (mana, range, weapon, target relation) and cooldown timers.
- **Reference:** `KSkill::CanCast` in `z.exe`.
- **Input:** Current character state and requested skill ID.
- **Output:** `crates/jx2-combat/src/cooldown.rs`, `crates/jx2-combat/src/validator.rs`.
- **Definition of Done (DoD):**
  - [ ] Reject casts while a skill or linked mutex group is on cooldown.
  - [ ] Return remaining cooldown ratio `0.0..=1.0` for UI overlay rendering.
  - [ ] Unit test simulating a 3-skill combo sequence.
- **Test Command:**
  ```powershell
  cargo test -p jx2-combat --test cooldown_tests
  ```

---

### TASK-13-03: Implement High-Performance `MissileEngine`
- **Estimated Duration:** `5.0 hours`
- **Priority:** `P1`
- **Session Goal:** Build a generational projectile manager updating positions across trajectories (Stationary, Straight, Homing, Vertical Arc).
- **Reference:** `KMissle` class in `z.exe`.
- **Input:** Missile definitions from `missile_def`.
- **Output:** `crates/jx2-combat/src/missile/engine.rs`.
- **Definition of Done (DoD):**
  - [ ] Projectiles travel along the specified 64-direction heading and speed.
  - [ ] Homing missiles re-aim toward moving targets at `Param1` intervals.
  - [ ] Retire projectiles on collision, lifetime expiry, or server removal.
- **Test Command:**
  ```powershell
  cargo test -p jx2-combat --test missile_tests
  ```

---

### TASK-13-04: Build Overhead Combat Feedback System
- **Estimated Duration:** `4.5 hours`
- **Priority:** `P1`
- **Session Goal:** Connect to `jx2-world` / `jx2-render` to project server-sent overhead combat numbers above targets with tick-based lifetimes.
- **Reference:** Number sprite aliases in `z_unpacked.exe`.
- **Input:** Authoritative feedback packets (`0x35`/`0x36`/`0x37`).
- **Output:** `crates/jx2-combat/src/feedback.rs`.
- **Definition of Done (DoD):**
  - [ ] Numeric events expire according to per-kind tick lifetimes.
  - [ ] Distinguish display kinds (red, green, white, yellow, blue, exp).
  - [ ] Alternate horizontal offsets (`+15`/`-15`) across circular ring slots.
- **Test Command:**
  ```powershell
  cargo test -p jx2-combat --test combat_feedback_queue_tests
  ```

---

### TASK-13-05: Implement Buff / Debuff Status Sync & Death Preservation
- **Estimated Duration:** `4.5 hours`
- **Priority:** `P1`
- **Session Goal:** Track active status IDs and deadlines on the local player (`0x4d`/`0x81`/`0x82`) and enforce death preservation rules.
- **Reference:** Local status table (`0x00a64730`) and death routine (`0x004a2d47`).
- **Input:** `S2cCombatStatus` packets from server.
- **Output:** `crates/jx2-combat/src/status.rs`.
- **Definition of Done (DoD):**
  - [ ] Track finite deadlines in world ticks and indefinite (`-1`) entries.
  - [ ] Preserve only eligible statuses (`0x96..=0xa3`) with positive whole seconds on death.
  - [ ] Expose descriptors cleanly to UI/render layers.
- **Test Command:**
  ```powershell
  cargo test -p jx2-world --test combat_status_sync_tests
  ```

---

### TASK-13-06: Integrate Combat Network Packets (`FEAT-05` -> `FEAT-13`)
- **Estimated Duration:** `5.0 hours`
- **Priority:** `P1`
- **Session Goal:** Emit `C2S 0x23` attack commands on validated casts and handle inbound `S2C 0x26`, `0x2b`, `0x75`, `0x35..0x37`, and `0x4d/0x81/0x82`.
- **Reference:** Combat opcodes in `jx2-protocol`.
- **Input:** Player cast actions and inbound server frames.
- **Output:** Protocol codecs in `jx2-protocol` and handlers in `jx2-world` / `jx2-app`.
- **Definition of Done (DoD):**
  - [ ] Validated right-click casts emit 26-byte `C2S 0x23` command `3`.
  - [ ] Server feedback and missile packets drive world simulation and render state without mutating HP locally.
- **Test Command:**
  ```powershell
  cargo test -p jx2-app --test combat_cast_wire_tests
  ```

---

### TASK-13-07: Package QuickBar, Hotkey Routing & Headless Replay Verification
- **Estimated Duration:** `5.0 hours`
- **Priority:** `P1`
- **Session Goal:** Wire QuickBar persistence (`C2S 0x29`), shortcut skill selection/binding, mouse target/ground routing, and full session replay.
- **Reference:** `KUiQuickBar` and `UiConfig.ini` shortcut bindings.
- **Input:** `InputEvent` stream from `jx2-app`.
- **Output:** `crates/jx2-combat/src/quickbar.rs`, `crates/jx2-app/src/combat_input.rs`, `crates/jx2-ui/src/widgets/quickbar.rs`.
- **Definition of Done (DoD):**
  - [ ] Skill shortcut keys select learned skills without spurious casts; `MouseForce1` casts on target/ground.
  - [ ] `DirectShortcutSkill` binds hovered skills and deduplicates sibling slots.
  - [ ] Full session replay and `2,000`-projectile release benchmark pass.
- **Test Command:**
  ```powershell
  cargo test -p jx2-app --test combat_session_tests
  ```
