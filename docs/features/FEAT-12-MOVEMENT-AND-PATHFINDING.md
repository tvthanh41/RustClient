# FEAT-12: Movement, A* Pathfinding & Position Sync
## Obstacle Bitmask Grid, A* Pathfinding Engine & Client-Side Position Reconciliation

> **Metadata:**
> - **Feature ID:** `FEAT-12`
> - **Priority:** `P1 (Core Gameplay)`
> - **Complexity:** `7/10`
> - **Estimated Duration:** `4 sessions (~20 hours)`
> - **Legacy Kingsoft Modules:** `z.exe` (`KObstacleDef`, `KRegion::FindPath`, `c2s_walk`, `c2s_run`)
> - **Target Rust Crate:** `crates/jx2-nav`

> [!NOTE]
> Reverse-engineering verification has since recorded exact `z_unpacked.exe` / `SO2GameSvrD` binary findings in [obstacle-bitmask-and-barrier-queries.md](../evidence/obstacle-bitmask-and-barrier-queries.md), [movement-kinematics-and-findpath.md](../evidence/movement-kinematics-and-findpath.md), [automove-astar-and-crossmap-pathfinder.md](../evidence/automove-astar-and-crossmap-pathfinder.md), and [movement-c2s-s2c-sync-and-reconciliation.md](../evidence/movement-c2s-s2c-sync-and-reconciliation.md). The authoritative executable task breakdown lives in [`docs/tasks/FEAT-12/INDEX.md`](../tasks/FEAT-12/INDEX.md) (`TASK-12-01`..`TASK-12-05`), which supersedes the original Section 4 outline below.

---

## 1. High-Level Overview

Character movement in JX2 (*Võ Lâm Truyền Kỳ 2*) follows the classic ARPG click-to-move interaction model:

1. **Map Obstacle Grid:**
   - Each cell on the map measures $32 \times 32$ pixels or $16 \times 16$ pixels and carries binary bitmask flags:
     - `OBS_NONE (0)`: Flat terrain, completely walkable.
     - `OBS_BLOCKED (1)`: Absolute obstacle (cliffs, city walls, large tree trunks) — impassable to both walking and projectiles.
     - `OBS_WATER (2)`: Water surface or deep moats — cannot be walked across, but projectiles and leaps can pass over.
     - `OBS_JUMP (4)`: Low barrier — can be crossed using leap skills (*Khinh Công*).
2. **Hierarchical A* Pathfinding:**
   - When the player clicks a destination hundreds of meters away on the map, the A* engine analyzes the obstacle grid to compute the shortest sequence of turning waypoints.
   - **Path Smoothing:** Prunes unnecessary zigzag turns along straight line-of-sight segments whenever no obstacles block the chord between two waypoints.
3. **Client-Server Movement Prediction & Reconciliation:**
   - **Client-Side:** As soon as walking/running begins, the client immediately advances locally interpolated coordinates along the movement direction for responsive 0 ms feedback, while sending `c2s_walk` or `c2s_run` with the target destination to the GameServer.
   - **Server-Side:** The server validates movement speed legitimacy (anti-speedhack) and broadcasts `s2c_syncpos` position updates.
   - **Latency Compensation & Anti-Rubberbanding:** When client and server positions diverge within the tolerance threshold (< 32 pixels), the client smoothly interpolates toward the server coordinate instead of snapping abruptly (teleporting).
4. **Cross-Map Auto-Pathing:**
   - Locates transition nodes (carriage drivers / *Xa phu*, map portals) to route automatically from one city or region to another.

---

## 2. Priority Assessment & Cross-Platform Strategy

- **Priority: P1 (Core Gameplay).** Movement is the most fundamental physical interaction inside the virtual world. Any movement defect leaves the character stuck against walls or continuously rubberbanded by the server.
- **Rust Optimization Strategy:**
  - Kingsoft's original C++ A* implementation uses linked lists (`std::list`), causing stalls on long multi-region path queries.
  - The `jx2-nav` crate uses a `BinaryHeap` priority queue paired with a cache-friendly flat bitmask array:
    - Computing a 1,000-cell path takes < 2 milliseconds.
    - Supports multithreading (running A* on background worker threads via `rayon` without stalling the render loop).

---

## 3. Sub-Features Breakdown

1. **SUB-12.1: Bitmask Obstacle Grid Manager (`ObstacleGrid`)**
   - Loads obstacle flags from `.map` files in the VFS.
   - Provides cell passability queries: `is_walkable(x, y) -> bool`, `is_missile_passable(x, y) -> bool`.
2. **SUB-12.2: A* Pathfinding & Smoothing**
   - 8-directional grid A* (North, South, East, West, and 4 diagonals).
   - Ray-casting line-of-sight pruning (String Pulling / Line-of-Sight smoothing).
3. **SUB-12.3: Movement Controller & Position Interpolation (`MovementController`)**
   - Computes velocity and facing direction (0..255 or 0..16 directions).
   - Interpolates entity position over elapsed frame time between simulation ticks.
4. **SUB-12.4: Latency Compensation & Server Sync (`PositionReconciler`)**
   - Consumes `s2c_syncpos` packets from the protocol layer.
   - Applies linear interpolation (LERP) to eliminate rubberbanding artifacts.

---

## 4. Session Task Decomposition (Original Outline)

### TASK-12-01: Implement `ObstacleGrid` Storage
- **Estimated Duration:** `4.5 hours`
- **Priority:** `P1`
- **Session Goal:** Create the `jx2-nav` crate and design `ObstacleGrid` to read the obstacle bitmask matrix from map data parsed in FEAT-06.
- **Reference:** `Obstacle` flags in `represent3.dll` and `KRegion`.
- **Input:** Obstacle matrix for the Bianjing (*Biện Kinh*) map.
- **Output:** `crates/jx2-nav/src/obstacle.rs`.
- **Definition of Done (DoD):**
  - [ ] $O(1)$ obstacle attribute lookup for any `(X, Y)` cell.
  - [ ] Bounding-box collision query helpers.
  - [ ] Unit tests covering 1,000 cells across map boundaries and obstacles.
- **Test Command:**
  ```powershell
  cargo test -p jx2-nav --test obstacle_tests
  ```

---

### TASK-12-02: Implement A* Pathfinding and Ray-Casting Smoothing
- **Estimated Duration:** `5.0 hours`
- **Priority:** `P1`
- **Session Goal:** Implement 8-directional A* pathfinding over the obstacle grid with line-of-sight path smoothing.
- **Reference:** `FindPath` routine in `z.exe`.
- **Input:** Start coordinate `(StartX, StartY)` and destination `(DestX, DestY)`.
- **Output:** `crates/jx2-nav/src/pathfinding.rs`, `crates/jx2-nav/src/smoothing.rs`.
- **Definition of Done (DoD):**
  - [ ] Finds shortest detour path around obstacles.
  - [ ] Safely handles destinations inside fully blocked regions (clamps to nearest valid cell).
  - [ ] Completes a 500-step path search in < 3 ms.
- **Test Command:**
  ```powershell
  cargo test -p jx2-nav --test pathfinding_tests
  ```

---

### TASK-12-03: Implement `MovementController` & Movement Packet Dispatch
- **Estimated Duration:** `5.0 hours`
- **Priority:** `P1`
- **Session Goal:** Build `MovementController` to steer the character along waypoint sequences and emit `c2s_walk`/`c2s_run` packets to the server.
- **Reference:** Movement packets in `jx2-protocol`.
- **Input:** Waypoint list from A* and character run speed.
- **Output:** `crates/jx2-nav/src/controller.rs`.
- **Definition of Done (DoD):**
  - [ ] Smooth transition across consecutive waypoints without mid-path pauses.
  - [ ] Decelerates near the destination and stops on the clicked cell.
  - [ ] Repeated clicks in a new direction immediately redirect the active path.
- **Test Command:**
  ```powershell
  cargo test -p jx2-nav --test controller_tests
  ```

---

### TASK-12-04: Implement Position Reconciliation & LERP Smoothing
- **Estimated Duration:** `4.5 hours`
- **Priority:** `P1`
- **Session Goal:** Eliminate client-server position snapping under network jitter via linear interpolation (LERP).
- **Reference:** Synchronization logic in `z.exe`.
- **Input:** `s2c_syncpos` packets from GameServer.
- **Output:** `crates/jx2-nav/src/reconciliation.rs` and `crates/jx2-nav/src/lib.rs`.
- **Definition of Done (DoD):**
  - [ ] Zero visible teleport jitter under simulated 50 ms–200 ms latency variation.
  - [ ] Complete public API integrated with `jx2-world` and `jx2-render`.
  - [ ] Alpha build of `jx2-nav` crate compiling cleanly.
- **Test Command:**
  ```powershell
  cargo test -p jx2-nav
  ```
