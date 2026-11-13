# FEAT-11: World Entity Simulation & State Machine
## KPlayer, KNpc, KRegion Spatial Partitioning & Character State Machine

> **Metadata:**
> - **Feature Code:** `FEAT-11`
> - **Priority:** `P1 (Core Gameplay)`
> - **Complexity:** `8/10`
> - **Estimated Total Duration:** `6 sessions (~30 hours)`
> - **Kingsoft Legacy Modules:** `z.exe` (`KPlayer`, `KNpc`, `KSubWorld`, `KRegion`)
> - **Target Rust Crate:** `crates/jx2-world`

---

## 1. High-Level Overview

The core of the online world in Swordsman Online 2 (Võ Lâm Truyền Kỳ 2) is managing thousands of coexisting entities and updating their states in real time:

1. **Entity Taxonomy:**
   - **Local Player:** Controlled directly by client mouse/keyboard inputs; tracks detailed stats, full inventory, equipment, and skill trees.
   - **Remote Players:** Synchronized from server packets (coordinates, facing direction, equipped items, animation frames, health bar).
   - **Monsters & NPCs (`KNpc`):** Regular mobs, elite monsters, world bosses, quest NPCs, innkeepers, potion vendors. Each NPC has a `Kind` (Monster, Dialog, Shop), level, sect/faction, health bar, and overhead title.
2. **Character Finite State Machine (FSM):**
   - Every living entity operates under a finite state machine:
     - `Idle`: Standing, observing, breathing animation.
     - `Walk`: Slow movement (no stamina cost).
     - `Run`: Fast movement (consumes stamina points).
     - `Sit`: Meditation state (accelerates HP and MP regeneration).
     - `Riding`: Mounted on horse/tiger (increased movement speed, mounted animation set).
     - `CastSkill`: Casting martial arts skills (Charge Time, Cast Time, and Recovery Time).
     - `Hurt`: Stagger / Hit Reaction from incoming attacks.
     - `Stun`: Incapacitated (cannot receive movement or attack orders for $N$ seconds).
     - `Dead`: Fallen on ground, awaiting resurrection packet.
3. **9-Region Spatial Partitioning (`KRegion`):**
   - Each Region manages a collection of entities currently located within its geographic bounds.
   - When the local player moves, the system queries and renders entities within the 9 adjacent Regions, avoiding full iteration across thousands of global entities.
4. **Overhead Nameplates & Health HUD:**
   - Displays player names (white; red if PK flag is active), guild name in brackets `[ ]`, titles in purple or gold, and HP bar in red/green.

---

## 2. Importance Assessment & Modern Rust Strategy

- **Priority: P1 (Core Engine).** Governs all entity lifetimes, visual representation, and interactive simulation.
- **Modern Rust Architecture:**
  - Kingsoft managed entities via fixed static global arrays (`Npc[1024]`, `Player[256]`), causing buffer overflows when player density spiked (such as in Song-Jin battlegrounds or castle sieges).
  - Crate `jx2-world` employs high-performance generational indexing (`SlotMap`):
    - Completely eliminates use-after-free bugs from stale entity references.
    - Spatial hashing enables microsecond queries: "Find the monster closest to the mouse cursor".

---

## 3. Sub-Features Breakdown

1. **SUB-11.1: World Entity Storage (`EntityManager & WorldState`)**
   - Lifecycle management: `Spawn`, `Update`, `Despawn`.
   - Generational identifiers: `EntityId = (Index, Generation)`.
2. **SUB-11.2: Animation & Behavior State Machine (`CharacterStateMachine`)**
   - Enforce valid state transitions (e.g., cannot transition directly from `Sit` to `CastSkill`).
   - Synchronize states with SPR animations or 3D character meshes.
3. **SUB-11.3: Spatial Partitioning (`SpatialPartitioning`)**
   - Partition entities into `Region` buckets based on world coordinates $(X, Y)$.
   - Automatically transfer entities between buckets when crossing Region borders.
4. **SUB-11.4: Overhead Nameplates & Health HUD (`NameplateRenderer`)**
   - Compute overhead screen-space anchors.
   - Render dynamic HP bars and localized text colored according to faction, guild, and PK status.

---

## 4. Initial Task Decomposition (Historical)

> [!IMPORTANT]
> **This section is historical.** The authoritative, RE-grounded task plan is [`docs/tasks/FEAT-11/INDEX.md`](../tasks/FEAT-11/INDEX.md) with 7 primary tasks (`Task-11-01`..`Task-11-07`), 18 Task-11-05 remediation children and nine planned Task-11-06 implementation children (34 tracked tasks as of `2026-11-12`; see the [11-06 planning review](../tasks/FEAT-11/REVIEW-Task-11-06.md)). The summaries below are kept only for feature history; task numbers, durations, file names, and acceptance criteria in this section are superseded by the task files.

> [!NOTE]
> Per `AGENTS.md` Step 2 & 3, detailed specifications with verified offsets and opcodes are established in `docs/tasks/FEAT-11/Task-11-YY.md` via `/reverse-engineer-anything` before implementation.

### TASK-11-01: Entity Data Structures & EntityManager via SlotMap
- **Estimated Duration:** `4.5 hours`
- **Priority:** `P1`
- **Session Objective:** Create crate `crates/jx2-world`, define `PlayerEntity` and `NpcEntity`, and build an `EntityManager` supporting safe generational allocation and deallocation.
- **Reference Docs:** Structs `tagNpc`, `tagPlayer` in `z.exe`.
- **Inputs:** Entity parameters from packet `s2c_playerspawn`.
- **Outputs:** `crates/jx2-world/src/entity.rs`, `crates/jx2-world/src/manager.rs`.
- **Acceptance Criteria (DoD):**
  - [ ] Allocate 1,000 entities and randomly remove 500 without fragmentation or memory leaks.
  - [ ] Entity lookups by `EntityId` operate in $O(1)$ time.
  - [ ] Stale `EntityId` lookups safely return `None` (no use-after-free).
- **Verification Command:**
  ```powershell
  cargo test -p jx2-world --test entity_manager_tests
  ```

---

### TASK-11-02: Character Finite State Machine (FSM)
- **Estimated Duration:** `5.0 hours`
- **Priority:** `P1`
- **Session Objective:** Implement state machine with states: Stand, Walk, Run, Sit, Riding, CastSkill, Hurt, Dead.
- **Reference Docs:** Action enums `DO_STAND`, `DO_WALK`, `DO_RUN`, `DO_SKILL` in legacy C++.
- **Inputs:** State opcodes from `s2c_syncpos` and player input events.
- **Outputs:** `crates/jx2-world/src/state_machine.rs`.
- **Acceptance Criteria (DoD):**
  - [ ] Accurately tracks durations for each state (e.g. sword swing lasting 12 ticks).
  - [ ] Smooth state transitions (run $\rightarrow$ stop $\rightarrow$ idle).
  - [ ] Unit tests cover 100% of valid and invalid transition permutations.
- **Verification Command:**
  ```powershell
  cargo test -p jx2-world --test state_machine_tests
  ```

---

### TASK-11-03: Region Spatial Partitioning System
- **Estimated Duration:** `5.0 hours`
- **Priority:** `P1`
- **Session Objective:** Partition entities into $16 \times 32$ cell Region buckets, providing fast spatial range queries for camera viewports.
- **Reference Docs:** Class `KRegion` in `z.exe`.
- **Inputs:** Coordinate distribution of 500 entities across a map.
- **Outputs:** `crates/jx2-world/src/spatial.rs`.
- **Acceptance Criteria (DoD):**
  - [ ] Transferring entities across Region boundaries takes < 1 µs.
  - [ ] Fast 9-Region active query around the local player.
  - [ ] Spatial query function `find_nearest_entity(mouse_world_pos, radius) -> Option<EntityId>`.
- **Verification Command:**
  ```powershell
  cargo test -p jx2-world --test spatial_tests
  ```

---

### TASK-11-04: Overhead Nameplate & Health Bar System
- **Estimated Duration:** `4.5 hours`
- **Priority:** `P1`
- **Session Objective:** Connect `jx2-world` with `jx2-render` and `jx2-text` to draw HP bars and overhead names.
- **Reference Docs:** Name color conventions (white, yellow, red, blue) in legacy client.
- **Inputs:** Health ratio `current_hp / max_hp`, character name, guild name.
- **Outputs:** `crates/jx2-world/src/nameplate.rs`.
- **Acceptance Criteria (DoD):**
  - [ ] Health bar scales smoothly with HP ratio.
  - [ ] Overhead text remains centered over entity position during motion.
  - [ ] Colors accurately reflect PK status and guild affiliations.
- **Verification Command:**
  ```powershell
  cargo test -p jx2-world --test nameplate_tests
  ```

---

### TASK-11-05: Network Entity Synchronization (FEAT-05 $\rightarrow$ FEAT-11)
- **Estimated Duration:** `5.0 hours`
- **Priority:** `P1`
- **Session Objective:** Ingest `s2c_playerspawn`, `s2c_npcspawn`, and `s2c_entitydestroy` packets from `jx2-protocol` to spawn and despawn entities within `EntityManager`.
- **Reference Docs:** Entity replication opcodes in `jx2-protocol`.
- **Inputs:** Network packet streams from GameServer.
- **Outputs:** `crates/jx2-world/src/sync.rs`.
- **Acceptance Criteria (DoD):**
  - [ ] Spawning packets instantiate entities in `EntityManager` immediately.
  - [ ] Despawn packets cleanly deallocate entities from memory.
  - [ ] Packet processing latency < 1 ms.
- **Verification Command:**
  ```powershell
  cargo test -p jx2-world --test sync_tests
  ```

---

### TASK-11-06: World Simulation Tick Loop
- **Estimated Duration:** `4.5 hours`
- **Priority:** `P1`
- **Session Objective:** Implement `world.tick(dt)` on a fixed 18 TPS cadence, updating state machines, interpolating positions, and assembling render lists.
- **Reference Docs:** `KSubWorld::Activate` in `z.exe`.
- **Inputs:** Simulation tick from `jx2-app`.
- **Outputs:** `crates/jx2-world/src/world.rs`, `crates/jx2-world/src/lib.rs`.
- **Acceptance Criteria (DoD):**
  - [ ] Stable simulation of 1,000 simultaneous entities with CPU usage < 5%.
  - [ ] Complete public API ready for client consumption.
  - [ ] Publish alpha build of crate `jx2-world`.
- **Verification Command:**
  ```powershell
  cargo test -p jx2-world
  ```
