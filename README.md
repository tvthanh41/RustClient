# Võ Lâm Truyền Kỳ 2 Client Rebuilding in Rust (RustClient)

> **Objective:** Completely rebuild the original client executable `z.exe` from `D:\Games\Volam\Client-2021-Offline-Original` using **Rust**, liberating the project from legacy closed-source binaries and x86 machine code dependencies. This enables high-level customization of all systems and ensures native cross-platform support (Windows, Linux, macOS).

---

## ⚡ Mandatory Directives for AI Agents (ANTIGRAVITY)
Before performing any work, AI Agents **must read and strictly follow the mandatory rules** located at:
- 📜 **[`AGENTS.md`](./AGENTS.md)**: Agent instructions, English-only documentation directive, mandatory workflow, quality gate summary, RE guidelines, Git command reference, and Rust modernization strategy.
- 📌 **[`docs/tasks/MASTER_TASK_INDEX.md`](./docs/tasks/MASTER_TASK_INDEX.md)**: Global task progress tracking index (token-efficient).

---

## 📚 Architecture & Task Documentation Hub

All detailed architecture specifications and execution plans are organized under [`docs/`](./docs/):

1. 🧭 **[`docs/00_INDEX_AND_ARCHITECTURE.md`](./docs/00_INDEX_AND_ARCHITECTURE.md)**: 7-layer system architecture, 20 major feature catalog, and 6-phase roadmap. For detailed per-feature analysis (Kingsoft binary mapping, Rust strategy), see individual [`docs/features/FEAT-XX-*.md`](./docs/features/) files.
2. ⏱️ **[`docs/02_TASK_EXECUTION_FRAMEWORK.md`](./docs/02_TASK_EXECUTION_FRAMEWORK.md)**: How to **implement a task** — worker rules, closure, and the single home for task naming & finding allocation (§6). Read this only for implementation work.
3. 🔁 **[`docs/03_REVIEW_PROCESS.md`](./docs/03_REVIEW_PROCESS.md)**: How to **review one task's output** — what to check, triage of findings, closure. Read this only for task reviews.
4. 🧩 **[`docs/04_FEATURE_REVIEW_PROCESS.md`](./docs/04_FEATURE_REVIEW_PROCESS.md)**: How to **review a whole feature** — audit passes, evidence output, and the compact review record in `docs/reviews/`. Read this only for feature reviews.
5. ✏️ **[`docs/05_TASK_CREATION.md`](./docs/05_TASK_CREATION.md)**: How to **create task documents** — decomposition rules and the single task format. Read this only when planning/splitting work.
6. 🛡️ **[`docs/ENGINEERING_QUALITY_GATE.md`](./docs/ENGINEERING_QUALITY_GATE.md)**: Engineering quality gate ("Green Tests ≠ Done"), 5 DoD questions, invariant scanning rules, and seam verification.
7. 🔍 **[`docs/REVERSE_ENGINEERING_WORKFLOW.md`](./docs/REVERSE_ENGINEERING_WORKFLOW.md)**: Reverse engineering protocol, toolchain matrix (PE, Ghidra, Frida, objdump), and 28-binary inventory.
8. 🗂️ **[`docs/evidence/`](./docs/evidence/)**: Project-wide evidence library — one write-once file per subject (binary findings, VA tables, measured facts). Tasks link evidence; they never copy it.
9. 📂 **Detailed Feature Documentation:** [`docs/features/`](./docs/features/)
   - [FEAT-01: Virtual File System (VFS) & PAK Archive Manager](./docs/features/FEAT-01-VFS-AND-PAK.md) `[P0]`
   - [FEAT-02: Window Initialization & Game Loop](./docs/features/FEAT-02-PLATFORM-AND-LOOP.md) `[P0]`
   - [FEAT-03: Configuration Parser & TSV/INI Data Tables](./docs/features/FEAT-03-CONFIG-AND-DATA.md) `[P0]`
   - [FEAT-04: TCP Network Transport, Cipher & Session Management](./docs/features/FEAT-04-NETWORK-TRANSPORT.md) `[P0]`
   - [FEAT-05: Protocol Codec & Packet Dispatcher](./docs/features/FEAT-05-PROTOCOL-DISPATCHER.md) `[P1]`
   - [FEAT-06: Map, 2.5D Isometric Coordinates & Terrain Rendering](./docs/features/FEAT-06-MAP-AND-ISOMETRIC-RENDER.md) `[P1]`
   - [FEAT-07: 2D Sprite Rendering & 3D Character Model/Animation](./docs/features/FEAT-07-SPRITE-AND-ANIMATION.md) `[P1]`
   - [FEAT-08: Typography, TCVN3/GBK & Rich-Text Engine](./docs/features/FEAT-08-FONT-AND-TYPOGRAPHY.md) `[P1]`
   - [FEAT-09: SFX Audio System & BGM Streamer](./docs/features/FEAT-09-AUDIO-ENGINE.md) `[P2]`
   - [FEAT-10: DawnUI Widget Framework (KWnd)](./docs/features/FEAT-10-WIDGET-FRAMEWORK.md) `[P1]`
   - [FEAT-11: World Entity Simulation & State Machine](./docs/features/FEAT-11-ENTITY-AND-WORLD-SIM.md) `[P1]`
   - [FEAT-12: Movement, A* Pathfinding & Position Sync](./docs/features/FEAT-12-MOVEMENT-AND-PATHFINDING.md) `[P1]`
   - [FEAT-13: Combat, Martial Arts Skills & Missile Trajectory](./docs/features/FEAT-13-COMBAT-SKILL-MISSILE.md) `[P1]`
   - [FEAT-14: Item System, Inventory F4 & Equipment F3](./docs/features/FEAT-14-ITEM-AND-INVENTORY.md) `[P1]`
   - [FEAT-15: Collection of 249 KUi UI Screens](./docs/features/FEAT-15-UI-SCREENS-COLLECTION.md) `[P2]`
   - [FEAT-16: NPC Dialog, Quest System & Shops](./docs/features/FEAT-16-NPC-DIALOG-QUEST.md) `[P2]`
   - [FEAT-17: Chat Channels, Guilds, Parties & Trading](./docs/features/FEAT-17-CHAT-AND-SOCIAL.md) `[P2]`
   - [FEAT-18: Lua Scripting VM & Shortcut Dispatcher (SmartEsc)](./docs/features/FEAT-18-LUA-AND-AUTOMATION.md) `[P2]`
   - [FEAT-19: Cross-Platform (Windows, Linux, macOS) & Packaging](./docs/features/FEAT-19-CROSS-PLATFORM-PACKAGING.md) `[P3]`
   - [FEAT-20: Integration Bug Fixes & Infrastructure Reliability](./docs/features/FEAT-20-INTEGRATION-BUG-FIXES.md) `[P1]`
10. 📂 **Task Directories & Templates:** [`docs/tasks/`](./docs/tasks/)
   - Task format: [`docs/05_TASK_CREATION.md`](./docs/05_TASK_CREATION.md) (the former `docs/tasks/TASK_TEMPLATE.md` now redirects there)
   - Master task index: [`docs/tasks/MASTER_TASK_INDEX.md`](./docs/tasks/MASTER_TASK_INDEX.md)
