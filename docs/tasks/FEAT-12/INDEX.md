# TASK INDEX: FEAT-12 â€” Movement, A* Pathfinding & Position Sync

Task navigation and current counts only. Read the linked task document for requirements, dependencies, execution steps, and verification gates.

[Master index](../MASTER_TASK_INDEX.md) Â· [Feature specification](../../features/FEAT-12-MOVEMENT-AND-PATHFINDING.md)

| Total tasks | Completed | In progress | Planned |
| :---: | :---: | :---: | :---: |
| 26 | 25 | 0 | 1 |

Counts include primary tasks and sub-tasks owned by this feature.

## Primary tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-12-01](Task-12-01.md) | Fix obstacle bitmask decoding and create jx2-nav ObstacleGrid (parent plan) | None | [x] Completed |
| [TASK-12-02](Task-12-02.md) | Implement KFindPath local obstacle avoidance and world tick integration (parent plan) | TASK-12-01 | [x] Completed |
| [TASK-12-03](Task-12-03.md) | Implement 8-dir A* pathfinder, DDA smoothing, and AutoMoveController (parent plan) | TASK-12-01 | [x] Completed |
| [TASK-12-04](Task-12-04.md) | Wire click-to-move input, C2S 0x24/0x23 emission, and local prediction (parent plan) | TASK-12-02, TASK-12-03 | [x] Completed |
| [TASK-12-05](Task-12-05.md) | Implement smooth visual position reconciliation and E2E seam tests (parent plan) | TASK-12-04 | [x] Completed |

## Task-12-01 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-12-01-01](Task-12-01-01.md) | Fix ObstacleKind/ObstacleShape bitmask decoding and sub-cell queries in jx2-render | None | [x] Completed |
| [TASK-12-01-02](Task-12-01-02.md) | Create crates/jx2-nav crate and implement ObstacleGrid with two-layer barrier queries | TASK-12-01-01 | [x] Completed |

## Task-12-02 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-12-02-01](Task-12-02-01.md) | Move 64-dir trig to jx2-nav and implement LocalPathFinder + has_direct_los | TASK-12-01 | [x] Completed |
| [TASK-12-02-02](Task-12-02-02.md) | Implement EntityOccupancyQuery for KSubWorld and move_multi_step_with_avoidance in jx2-world | TASK-12-02-01 | [x] Completed |
| [TASK-12-02-03](Task-12-02-03.md) | Wire LocalPathFinder, ObstacleGrid, and immobilize_root into WorldEntity & WorldState::step_entity_fsm | TASK-12-02-02 | [x] Completed |

## Task-12-03 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-12-03-01](Task-12-03-01.md) | Add NavError pathfinding variants, ObstacleGrid grid helpers, and AStarPathfinder | TASK-12-01 | [x] Completed |
| [TASK-12-03-02](Task-12-03-02.md) | Implement grid-cell/MPS coordinate helpers, DDA LOS, and [32, 16, 8, 4, 2] smoother | TASK-12-03-01 | [x] Completed |
| [TASK-12-03-03](Task-12-03-03.md) | Implement same-map AutoMoveController with 32-waypoint chunking and stuck handling | TASK-12-03-02 | [x] Completed |

## Task-12-04 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-12-04-01](Task-12-04-01.md) | Align C2sNpcCommandSync (0x23) wire length (18B non-Attack / 26B Attack) | TASK-12-02, TASK-12-03 | [x] Completed |
| [TASK-12-04-02](Task-12-04-02.md) | Add NpcDoing::blocks_client_move and implement MovementCommandEmitter (C2S 0x24) | TASK-12-04-01 | [x] Completed |
| [TASK-12-04-03](Task-12-04-03.md) | Wire click-to-move, walk/run toggle, AutoMoveController, and outbound packets in GameSession | TASK-12-04-02 | [x] Completed |

## Task-12-05 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-12-05-01](Task-12-05-01.md) | Implement VisualPositionReconciler in jx2-nav | TASK-12-04 | [x] Completed |
| [TASK-12-05-02](Task-12-05-02.md) | Emit ReconcileEvent in WorldSyncHandler and apply visual offsets in WorldRenderBridge | TASK-12-05-01 | [x] Completed |
| [TASK-12-05-03](Task-12-05-03.md) | Wire VisualPositionReconciler into GameSession and add end-to-end movement seam tests | TASK-12-05-02 | [x] Completed |

## Task-12-06 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-12-06-01](Task-12-06-01.md) | Parse Full 11-Column `object.txt` Schema & Implement `GroundObject` State/Label Core | None | [x] Completed |
| [TASK-12-06-02](Task-12-06-02.md) | Wire `GroundObject` Render Descriptors & Formatted Overhead Labels | TASK-12-06-01 | [x] Completed |
| [TASK-12-06-03](Task-12-06-03.md) | Add `C2sObjStateRequest` (`0x26/0x08`) & Wire Unknown `S2C 0x2d` Recovery | TASK-12-06-01 | [x] Completed |

## Task-12-07 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-12-07-01](Task-12-07-01.md) | Parse ExtractedMap Region Graph & Cell Weights and Add Typed MapTrafficKind::Sprite | None | [x] Completed |
| [TASK-12-07-02](Task-12-07-02.md) | Store ExtractedMap Routing Data on ObstacleGrid and Wire Hierarchical Cell-Weight A* | TASK-12-07-01 | [x] Completed |
| [TASK-12-07-03](Task-12-07-03.md) | Add ObstacleGrid Dynamic Overlay Layer and Wire Live KObj Dynamic Obstacles | TASK-12-06-01, TASK-12-07-02 | [x] Completed |

## Task-12-08

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-12-08](Task-12-08.md) | Add `allow_scrolls` to `PlayerTravelContext` & `GameSession` World-Map Pathfinding Options (`Origin: R-20B`) | None | [ ] Planned |
