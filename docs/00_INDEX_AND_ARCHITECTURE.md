# Architecture for Võ Lâm Truyền Kỳ 2 Client Rebirth in Rust (RustClient)
## Master Index & Overall Architecture for AI Agents & Developers

> **Ultimate Goal:** Rebuild the entire legacy game client executable (`z.exe` / `z_bin.exe` ~ 5.24 MB and Kingsoft's DLL ecosystem) into **100% modern Rust**.
> - **Permanently Eliminate RAM Patching / Assembly Hooks:** All logic, UI, equipment, calculation formulas, and network protocols are programmed in high-level Rust: type-safe, memory-safe, and with performance on par with C++.
> - **Expand Cross-Platform Support:** Isolate a clean Hardware Abstraction Layer (HAL) so the client can compile and run natively on **Windows, Linux, and macOS** instead of being locked to legacy Win32 APIs.

---

## 1. System Architecture Map

The entire client architecture is structured into 7 independent, layered subsystems, communicating through explicit interfaces and event buses:

```mermaid
flowchart TB
    subgraph L7 ["LAYER 7: USER INTERFACE & INTERACTION"]
        direction LR
        KUI_SCREENS["249 UI Screens (KUi)<br/>F3 Character, F4 Inventory, F5 Skills, Minimap, etc."]
        KWND_WIDGETS["Base Widget Framework (DawnUI / KWnd)<br/>Window, Button, Text, Image, ObjMatrix, ScrollBar"]
        INPUT_DISPATCH["Mouse / Keyboard Event Dispatching<br/>KShortcutKeyCentre, SmartEsc, Hotkeys"]
    end

    subgraph L6 ["LAYER 6: GAMEPLAY LOGIC & SIMULATION"]
        direction LR
        COMBAT_SKILL["Skills & Combat (KSkill)<br/>Skill trees, Cooldowns, Buffs/Debuffs"]
        MISSILE_SYS["Missile Trajectory System (KMissle)<br/>Trajectories, Hit detection, Spell rays"]
        ITEM_EQUIP["Items & Equipment (KItem)<br/>Durability, Five Elements attributes, Socketing"]
        QUEST_NPC["Quests & NPC Dialogs<br/>Branching trees, Merchant shops, Storage"]
    end

    subgraph L5 ["LAYER 5: ENTITIES & SPATIAL SIMULATION"]
        direction LR
        PLAYER_ENTITY["Player Character (KPlayer)<br/>State machine for idle, move, sit, horse, cast"]
        NPC_MONSTER["Monsters & NPCs (KNpc)<br/>AI states, Overhead health bars, Titles"]
        WORLD_REGION["World Map System (KSubWorld & KRegion)<br/>9-Region Active Grid, Map transitions"]
        PATHFINDING["A* Pathfinding & Navigation<br/>Obstacle bitmask, Click-to-move"]
    end

    subgraph L4 ["LAYER 4: GRAPHICS PRESENTATION & AUDIO"]
        direction LR
        MAP_RENDER["2.5D Isometric Map Rendering<br/>Isometric tile grids, Shadows, Day/night lighting"]
        SPR_ANIM["Sprite & Model Decoder (SPR/Mesh)<br/>Animation frames, Dynamic equipment paperdoll"]
        FONT_TEXT["Typography & Rich-Text Engine<br/>TCVN3/GBK to UTF-8 transcoding, TTF rasterization"]
        AUDIO_ENGINE["Audio Subsystem<br/>BGM playback (OGG/MP3), 2D/3D positional SFX"]
    end

    subgraph L3 ["LAYER 3: NETWORKING & PROTOCOL TRANSPORT"]
        direction LR
        TCP_SESSION["Asynchronous TCP Connection Management<br/>Handshake, Keepalive (Ping/Pong)"]
        PACKET_CODEC["Packet Encryption & Decryption<br/>TEA / Stream cipher algorithms, Anti-tampering"]
        DISPATCHER["Protocol Dispatcher<br/>Routing ~200 opcodes (s2c_* and c2s_*)"]
    end

    subgraph L2 ["LAYER 2: DATA & VIRTUAL FILE SYSTEM (VFS)"]
        direction LR
        VFS_PAK["Virtual File System (VFS)<br/>PAK archive reader, g_FileNameHash, aPLib decompression"]
        INI_TAB_PARSER["Configuration Parsers<br/>KIniFile, KTabFile (TSV), Game balance tables"]
        LUA_RUNTIME["Scripting VM (Lua Engine)<br/>UI event bindings and client automation"]
    end

    subgraph L1 ["LAYER 1: PLATFORM ABSTRACTION LAYER (HAL)"]
        direction LR
        HAL_WINDOW["Window Management & Event Loop (Winit/SDL)<br/>Cross-platform: Windows, Linux (X11/Wayland), macOS"]
        HAL_GPU["Modern Cross-Platform Graphics (WGPU / Vulkan)<br/>Abstracting legacy DirectX 9 into modern GPU pipelines"]
        HAL_THREADS["Concurrency & Memory Safety<br/>Rayon threadpool, Asynchronous resource streaming"]
    end

    L7 --> L6
    L6 --> L5
    L5 --> L4
    L6 --> L3
    L5 --> L3
    L7 --> L2
    L6 --> L2
    L4 --> L1
    L3 --> L1
    L2 --> L1
```

---

## 2. Master Feature Catalog (24 Major Features)

Below is the catalog of 24 major features spanning the extensive legacy codebase developed by Kingsoft over more than a decade for Swordsman Online 2 (Võ Lâm Truyền Kỳ 2), plus internal structural refactoring (`FEAT-24`). Priorities follow software engineering best practices:
- **P0 (Critical Infrastructure):** Data loading, window lifecycle, networking; without these, the client cannot start or connect.
- **P1 (Core Gameplay & Engine):** Movement, map rendering, character sprites, protocols, combat, inventory.
- **P2 (Game Systems & Content):** Detailed UI screens, NPC dialogs, audio, chat, guilds.
- **P3 (Packaging & Cross-Platform Refinement):** Linux/macOS builds, performance tuning.

| Feature ID | Feature Name | Kingsoft Legacy Module | Priority | Complexity (1-10) | Estimated Sessions (5h/ea) | Detailed Specification |
| :--- | :--- | :--- | :---: | :---: | :---: | :--- |
| **FEAT-01** | Virtual File System & PAK Archive Manager | `engine.dll` / `Shiina.dll` | **P0** | 7/10 | 4 sessions (20h) | [FEAT-01-VFS-AND-PAK.md](features/FEAT-01-VFS-AND-PAK.md) |
| **FEAT-02** | Window Initialization & Game Loop | `z.exe` (WinMain) | **P0** | 6/10 | 3 sessions (15h) | [FEAT-02-PLATFORM-AND-LOOP.md](features/FEAT-02-PLATFORM-AND-LOOP.md) |
| **FEAT-03** | Config Parsers & TSV/INI Data Tables | `KIniFile`, `KTabFile` | **P0** | 5/10 | 3 sessions (15h) | [FEAT-03-CONFIG-AND-DATA.md](features/FEAT-03-CONFIG-AND-DATA.md) |
| **FEAT-04** | TCP Network Transport, Cipher & Session | `rainbow.dll` | **P0** | 8/10 | 5 sessions (25h) | [FEAT-04-NETWORK-TRANSPORT.md](features/FEAT-04-NETWORK-TRANSPORT.md) |
| **FEAT-05** | Protocol Codec & Packet Dispatcher | `KProtocolProcess` | **P1** | 9/10 | 8 sessions (40h) | [FEAT-05-PROTOCOL-DISPATCHER.md](features/FEAT-05-PROTOCOL-DISPATCHER.md) |
| **FEAT-06** | 2.5D Isometric Map & Terrain Rendering | `represent3.dll`, `KSubWorld` | **P1** | 9/10 | 7 sessions (35h) | [FEAT-06-MAP-AND-ISOMETRIC-RENDER.md](features/FEAT-06-MAP-AND-ISOMETRIC-RENDER.md) |
| **FEAT-07** | 2D Sprite Rendering & 3D Character Model/Anim | `represent3.dll` | **P1** | 9/10 | 8 sessions (40h) | [FEAT-07-SPRITE-AND-ANIMATION.md](features/FEAT-07-SPRITE-AND-ANIMATION.md) |
| **FEAT-08** | Typography, TCVN3/GBK & Rich-Text Engine | `KFont`, `represent3.dll` | **P1** | 6/10 | 3 sessions (15h) | [FEAT-08-FONT-AND-TYPOGRAPHY.md](features/FEAT-08-FONT-AND-TYPOGRAPHY.md) |
| **FEAT-09** | SFX Audio System & BGM Streamer | `sound.dll` | **P2** | 5/10 | 3 sessions (15h) | [FEAT-09-AUDIO-ENGINE.md](features/FEAT-09-AUDIO-ENGINE.md) |
| **FEAT-10** | DawnUI Base Widget Framework (KWnd) | `DawnUI` (57 classes) | **P1** | 8/10 | 6 sessions (30h) | [FEAT-10-WIDGET-FRAMEWORK.md](features/FEAT-10-WIDGET-FRAMEWORK.md) |
| **FEAT-11** | World Entity Simulation & State Machine | `KPlayer`, `KNpc`, `KRegion` | **P1** | 8/10 | 6 sessions (30h) | [FEAT-11-ENTITY-AND-WORLD-SIM.md](features/FEAT-11-ENTITY-AND-WORLD-SIM.md) |
| **FEAT-12** | Movement, A* Pathfinding & Position Sync | `KObstacleDef`, `KRegion` | **P1** | 7/10 | 4 sessions (20h) | [FEAT-12-MOVEMENT-AND-PATHFINDING.md](features/FEAT-12-MOVEMENT-AND-PATHFINDING.md) |
| **FEAT-13** | Combat, Martial Arts Skills & Missile Trajectory | `KSkill`, `KMissle` | **P1** | 9/10 | 7 sessions (35h) | [FEAT-13-COMBAT-SKILL-MISSILE.md](features/FEAT-13-COMBAT-SKILL-MISSILE.md) |
| **FEAT-14** | Item System, Inventory F4 & Equipment F3 | `KItem`, `KItemSet` | **P1** | 8/10 | 6 sessions (30h) | [FEAT-14-ITEM-AND-INVENTORY.md](features/FEAT-14-ITEM-AND-INVENTORY.md) |
| **FEAT-15** | Collection of 249 KUi UI Screens | `KUi*` (249 classes) | **P2** | 9/10 | 10 sessions (50h) | [FEAT-15-UI-SCREENS-COLLECTION.md](features/FEAT-15-UI-SCREENS-COLLECTION.md) |
| **FEAT-16** | NPC Dialogs, Merchant Shops & Quests | `KUiNpcDialog`, `KTask` | **P2** | 6/10 | 4 sessions (20h) | [FEAT-16-NPC-DIALOG-QUEST.md](features/FEAT-16-NPC-DIALOG-QUEST.md) |
| **FEAT-17** | Chat Channels, Guilds, Parties & Trading | `KUiChat`, `KTong`, `KTeam` | **P2** | 6/10 | 4 sessions (20h) | [FEAT-17-CHAT-AND-SOCIAL.md](features/FEAT-17-CHAT-AND-SOCIAL.md) |
| **FEAT-18** | Lua Scripting VM & Shortcut Dispatcher | `lualibdll.dll`, `KKeyCentre` | **P2** | 7/10 | 4 sessions (20h) | [FEAT-18-LUA-AND-AUTOMATION.md](features/FEAT-18-LUA-AND-AUTOMATION.md) |
| **FEAT-19** | Cross-Platform Linux/macOS & Packaging | `Cargo.toml`, Cross-toolchain | **P3** | 6/10 | 3 sessions (15h) | [FEAT-19-CROSS-PLATFORM-PACKAGING.md](features/FEAT-19-CROSS-PLATFORM-PACKAGING.md) |
| **FEAT-20** | Integration Bug Fixes & Infrastructure Reliability | Internal Rust Quality Gate | **P1** | 7/10 | Ongoing | [FEAT-20-INTEGRATION-BUG-FIXES.md](features/FEAT-20-INTEGRATION-BUG-FIXES.md) |
| **FEAT-21** | Live World Runtime Integration (Playable Client Assembly) | `z.exe` (`KSubWorldSet`/`KScenePlaceC`), `represent3.dll`, `sound.dll` | **P1** | 8/10 | 6 sessions (30h) | [FEAT-21-LIVE-WORLD-RUNTIME-INTEGRATION.md](features/FEAT-21-LIVE-WORLD-RUNTIME-INTEGRATION.md) |
| **FEAT-22** | Live Client Playability & Legacy Parity Remediation | `z.exe`, `SO2GameSvrD`, `KUiSelServer`/`KUiConnectInfo`/`KUiSelPlayer`/`KUiRoleStatus`/`KUiState` | **P0** | 9/10 | 8 sessions (40h) | [FEAT-22-LIVE-CLIENT-PLAYABILITY-REMEDIATION.md](features/FEAT-22-LIVE-CLIENT-PLAYABILITY-REMEDIATION.md) |
| **FEAT-23** | Full Legacy Parity & Missing Subsystems Remediation | `KProtocolProcess`, `KUi*` (186 missing), `KWnd*`, `\settings\*`, `KLuaScript` | **P1** | 9/10 | 12 sessions (60h) | [FEAT-23-FULL-LEGACY-PARITY-REMEDIATION.md](features/FEAT-23-FULL-LEGACY-PARITY-REMEDIATION.md) |
| **FEAT-24** | Workspace Structural Refactoring & Maintainability Decomposition | Internal Rust Refactoring (18 oversized files) | **P1** | 8/10 | ~15 sessions (74h) | [FEAT-24-WORKSPACE-REFACTORING.md](features/FEAT-24-WORKSPACE-REFACTORING.md) |

---

## 3. Execution Roadmap by Phase

```mermaid
flowchart LR
    P0["Phase 0: Core Infrastructure<br/>(FEAT-01, FEAT-02, FEAT-03)<br/>10 sessions (~50h)"]
    P1["Phase 1: Networking & Protocol<br/>(FEAT-04, FEAT-05)<br/>13 sessions (~65h)"]
    P2["Phase 2: Graphics & Audio<br/>(FEAT-06, FEAT-07, FEAT-08, FEAT-09)<br/>26 sessions (~130h)"]
    P3["Phase 3: World, Entities & Navigation<br/>(FEAT-11, FEAT-12)<br/>10 sessions (~50h)"]
    P4["Phase 4: UI Framework & Equipment<br/>(FEAT-10, FEAT-14, FEAT-15)<br/>22 sessions (~110h)"]
    P5["Phase 5: Combat, Skills, NPCs & Social<br/>(FEAT-13, FEAT-16, FEAT-17, FEAT-18)<br/>19 sessions (~95h)"]
    P6["Phase 6: Cross-Platform & Release<br/>(FEAT-19)<br/>3 sessions (~15h)"]

    P0 --> P1
    P0 --> P2
    P1 --> P3
    P2 --> P3
    P3 --> P4
    P4 --> P5
    P5 --> P6
```

---

## 4. AI Agent Protocol for Reading & Executing Tasks

> [!IMPORTANT]
> **MANDATORY EXECUTION PROTOCOL:** See [`AGENTS.md`](file:///d:/Games/Volam/RustClient/AGENTS.md) for full rules.
> All new documentation and task specifications must be written in **ENGLISH**.

Every AI Agent receiving a development request must strictly execute these steps:
1. **Step 1 — Read System Architecture:** Locate subsystem layer, dependency direction, and target crate in this document. Then read **only one** process document, based on your task type:
   - **Implement a task** → [`docs/02_TASK_EXECUTION_FRAMEWORK.md`](file:///d:/Games/Volam/RustClient/docs/02_TASK_EXECUTION_FRAMEWORK.md) + the task document itself
   - **Review a task's output** → [`docs/03_REVIEW_PROCESS.md`](file:///d:/Games/Volam/RustClient/docs/03_REVIEW_PROCESS.md)
   - **Review a feature** → [`docs/04_FEATURE_REVIEW_PROCESS.md`](file:///d:/Games/Volam/RustClient/docs/04_FEATURE_REVIEW_PROCESS.md)
   - **Create tasks (planning)** → [`docs/05_TASK_CREATION.md`](file:///d:/Games/Volam/RustClient/docs/05_TASK_CREATION.md)
   - **Execute a research task** → [`docs/06_RESEARCH_TASK_FRAMEWORK.md`](file:///d:/Games/Volam/RustClient/docs/06_RESEARCH_TASK_FRAMEWORK.md)
2. **Step 2 — Read High-Level Feature Doc:** [`docs/features/FEAT-XX-*.md`](file:///d:/Games/Volam/RustClient/docs/features/), as your process document directs.
3. **Step 3 — Deep Reverse Engineering & Task Creation:** Use `/reverse-engineer-anything` on the original binaries/settings, write the findings as evidence files in `docs/evidence/`, then create `docs/tasks/FEAT-XX/Task-XX-YY.md` per `docs/05_TASK_CREATION.md`, in English.
4. **Step 4 — MANDATORY STOPPING POINT (PLAN REVIEW GATE):** Stop completely, present task list, ACs, and technical plan to the User. **STRICTLY DO NOT CODE WITHOUT EXPLICIT APPROVAL.**
5. **Step 5 — Create Feature Branch & Implement:** Once approved, checkout `feat/FEAT-XX-...` and execute task-by-task under "Think First - Code Later", stopping after each task for user approval before proceeding to the next.
