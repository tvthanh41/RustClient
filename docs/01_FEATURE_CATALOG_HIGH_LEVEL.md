# Comprehensive Catalog of 20 Major Features for Game Client (Kingsoft JX2) + Maintenance Feature
## Importance Assessment & Strategic Modern Rust Migration

> **High-Level Reference Document:** This catalog aggregates all major subsystems Kingsoft developed for the Swordsman Online 2 client over a decade of evolution, analyzes their roles within the original binaries (`z.exe`, `z_bin.exe`, and DLL ecosystem), and outlines the modern Rust transformation strategy for memory safety, cross-platform execution, and maintainability.

---

## 1. Feature Matrix & Priority Overview

| ID | Feature Name | Priority | Impact If Missing | Legacy Binary Module | Modern Rust Solution |
| :---: | :--- | :---: | :--- | :--- | :--- |
| **FEAT-01** | Virtual File System (VFS) & PAK Archives | **P0 (Critical)** | Game cannot load any assets, textures, maps, or scripts $\rightarrow$ Crashes immediately at startup | `engine.dll` / `Shiina.dll` (`g_OpenFile`, `g_FileNameHash`) | Crate `jx2-vfs`: mmap, polynomial string hash, pure Rust aPLib/zlib decompression |
| **FEAT-02** | Window Initialization & Game Loop | **P0 (Critical)** | No application window, no input handling, no lifecycle loop | `z.exe` (Win32 API `CreateWindowEx`, `PeekMessage`) | Crate `jx2-app`: `winit`, fixed 18 TPS simulation loop / uncapped VSync rendering loop |
| **FEAT-03** | Configuration Parsers & Data Tables | **P0 (Critical)** | Cannot parse `package.ini`, `config.ini`, or balance tables in `settings/*.txt` | `KIniFile`, `KTabFile` in `engine.dll` | Crate `jx2-data`: Zero-copy INI & TSV parsers with automated encoding detection |
| **FEAT-04** | TCP Network Transport, Cipher & Sessions | **P0 (Critical)** | Cannot connect to `Bishop` and `GameServer`, authentication fails | `rainbow.dll` (Winsock2 `WSASocket`, Select/IOCP) | Crate `jx2-net`: `tokio` asynchronous TCP streams, TEA/Cipher symmetric algorithms |
| **FEAT-05** | Protocol Codec & Packet Dispatcher | **P1 (Core)** | Server packets unhandled, entity positions static, state out of sync | `KProtocolProcess` (~200 opcodes `s2c_*`, `c2s_*`) | Crate `jx2-protocol`: Type-safe packet enums and binary codecs preventing buffer overflows |
| **FEAT-06** | 2.5D Isometric Map & Terrain Rendering | **P1 (Core)** | Black screen, missing ground tiles, scenery, obstacles, and lighting | `represent3.dll` (`iRepresentShell`), `KSubWorld` | Crate `jx2-render`: WGPU isometric tilemap pipeline (DirectX12/Vulkan/Metal), batched quads |
| **FEAT-07** | 2D Sprite Rendering & 3D Character Models | **P1 (Core)** | Characters, monsters, NPCs, weapons, and spell effects invisible | `represent3.dll` (`.spr` parser, 3D JX2 mesh, skeletal anim) | Crate `jx2-render`: SPR frame decoding to GPU Texture Atlas, dynamic paperdoll compositor |
| **FEAT-08** | Typography, TCVN3/GBK & Rich-Text | **P1 (Core)** | Corrupted Vietnamese/Chinese characters, unreadable NPC dialogs and tooltips | `KFont` (GDI bitmap fonts, TCVN3/GBK code pages) | Crate `jx2-text`: TCVN3/CP1258 to UTF-8 transcoding, TTF rasterization via `ab_glyph`/`cosmic-text` |
| **FEAT-09** | SFX Audio System & BGM Streamer | **P2 (Experience)** | Completely silent game, missing martial arts atmosphere and combat feedback | `sound.dll` (DirectSound 8, WAV/MP3 playback) | Crate `jx2-audio`: `kira` non-blocking streaming engine, crossfades, and 2D spatial mixer |
| **FEAT-10** | DawnUI Base Widget Framework (KWnd) | **P1 (Core)** | No buttons, no scrollbars, no windows, completely unresponsive interface | `DawnUI` (57 C++ widget classes inheriting `KWndWindow`) | Crate `jx2-ui`: Generational widget tree, WPF-style layout, hit-testing, window dragging |
| **FEAT-11** | World Entity Simulation & State Machine | **P1 (Core)** | Entities missing from world, no HP/Mana updates, no life/death transitions | `KPlayer`, `KNpc`, `KRegion` in `z.exe` | Crate `jx2-world`: ECS/Registry entity management, state machines (Idle, Walk, Run, Skill, Hurt) |
| **FEAT-12** | Movement, A* Pathfinding & Position Sync | **P1 (Core)** | Characters cannot move, clip through walls, desync with server | `KObstacleDef`, `KRegion`, A* pathfinder | Crate `jx2-nav`: Obstacle bitmask grid, flat-array A* pathfinding, client prediction |
| **FEAT-13** | Combat, Martial Arts Skills & Missiles | **P1 (Core)** | Cannot attack monsters, cast martial skills, or project missiles | `KSkill`, `KMissle` in `z.exe` | Crate `jx2-combat`: Five Elements skill trees, cooldown tracking, ballistic hit detection |
| **FEAT-14** | Item System, Inventory F4 & Equipment F3 | **P1 (Core)** | Cannot loot items, equip gear, or manage bags | `KItem`, `KItemSet`, `KUiEquipPad`, `KUiBag` | Crate `jx2-item`: Grid matrix inventory, equipment slots, attribute stacking calculations |
| **FEAT-15** | Collection of 249 KUi UI Screens | **P2 (Experience)** | Missing specialized screens (Guild, Master/Apprentice, Battlegrounds, Rankings) | 249 C++ `KUi*` classes loading layouts from `Ui/*.ini` | Crate `jx2-screens`: Modular screens loading original INI schemas, data-bound to entities |
| **FEAT-16** | NPC Dialogs, Merchant Shops & Quests | **P2 (Content)** | Cannot talk to NPCs, access potion shops, or complete quests | `KUiNpcDialog`, `KTask`, server Lua scripts | Crate `jx2-quest`: Branching dialog trees, merchant buy/sell interface, quest log |
| **FEAT-17** | Chat Channels, Guilds, Parties & Trading | **P2 (Social)** | Cannot chat, form parties for XP sharing, join guilds, or trade | `KUiChat`, `KTong`, `KTeam` | Crate `jx2-social`: Multi-channel chat, party system, secure 2-step player-to-player trade |
| **FEAT-18** | Lua Scripting VM & Shortcut Dispatcher | **P2 (Scripting)** | UI scripts unexecutable, Esc/F1-F12 modal conflicts causing crashes | `lualibdll.dll` (Lua 4.0), `KShortcutKeyCentre` | Crate `jx2-script`: Embedded Lua VM, intelligent hotkey management (`SmartEsc`) |
| **FEAT-19** | Cross-Platform Linux/macOS & Packaging | **P3 (Packaging)** | Locked to 32-bit Windows, dependent on legacy DLLs | MSVC x86 build target (`z.exe`) | Crate `jx2-desktop`: Native builds for Linux x86_64, Windows x64, macOS Apple Silicon |
| **FEAT-20** | Integration Bug Fixes & Infrastructure | **P1 (Reliability)** | Deceptive green tests, overlooked driver crashes/flakiness, untracked debt | *(N/A — Internal project Rust codebase)* | Living feature: Each bug has a task Task-20-YY + issue code B-xx with reproducible evidence |

---

## 2. Detailed Technical Breakdown by Feature

### FEAT-01: Virtual File System (VFS) & PAK Archives
- **Kingsoft Analysis:** Kingsoft packages resources into `.pak` archives with a 32-byte header (`PACK`), 16-byte index entries (`uHash`, `uOffset`, `uUncompressedSize`, `uCompressedSize`), polynomial string hashing `g_FileNameHash`, and dictionary bitstream decompression (**aPLib**). VFS reads `package.ini` and prioritizes local disk overrides before PAK contents.
- **Priority:** **P0**. Graphics, sounds, character balance, maps, and scripts are stored in PAK files (`resource.pak`, `settings_c.pak`, `Ui.pak`...).
- **Rust Strategy:** Implement `jx2-vfs` using `memmap2` for zero-copy memory mapping, 100% safe Rust aPLib bitstream decoding, and multi-threaded parallel lookup via `rayon`.

### FEAT-02: Window Initialization & Game Loop
- **Kingsoft Analysis:** Legacy executable calls `CreateWindowExA` for Win32 window creation, nesting a `PeekMessageA` message pump and timers for 18 FPS logic and 60 FPS DirectX 9 rendering.
- **Priority:** **P0**. Core driver for the application lifecycle.
- **Rust Strategy:** Use standard `winit` crate for instant Windows, Linux (X11 & Wayland), and macOS support. Decouple into two execution frequencies: Fixed 18 TPS for gameplay simulation and Uncapped/VSync FPS for graphics rendering.

### FEAT-03: Configuration Parsers & Data Tables TSV/INI
- **Kingsoft Analysis:** Core classes `KIniFile` (reads `.ini` sections and key-values) and `KTabFile` (reads tab-delimited tables `.txt`). Nearly all equipment attributes, monster stats, and skill formulas are loaded from these tables.
- **Priority:** **P0**. Required from second one to parse `package.ini`, `config.ini`, and `settings/*.txt`.
- **Rust Strategy:** Dedicated zero-copy string slice parsers in `jx2-data`, automatically detecting ANSI, GBK, and UTF-8 encodings.

### FEAT-04: TCP Network Transport, Cipher & Sessions
- **Kingsoft Analysis:** `rainbow.dll` handles TCP sockets to `Bishop` (port 5622) for authentication and `GameServer` (port 32489) for gameplay. Packets follow the frame: `Header (Length, PacketID) + Payload + Checksum`, protected by symmetric encryption (TEA/Stream Cipher).
- **Priority:** **P0**. Essential for online gameplay and state replication.
- **Rust Strategy:** Use `tokio` async I/O, separate read and write channels, and implement automatic ping-pong heartbeats.

### FEAT-05: Protocol Codec & Packet Dispatcher
- **Kingsoft Analysis:** Class `KProtocolProcess` contains a massive switch-case handling ~200 opcodes (`s2c_*` server-to-client and `c2s_*` client-to-server): movement sync, health updates, chat, item drops, etc.
- **Priority:** **P1**. Semantic bridge between server and client.
- **Rust Strategy:** Define Rust packet enums with type-safe binary serialization macros, completely eliminating buffer overflows.

### FEAT-06: 2.5D Isometric Map & Terrain Rendering
- **Kingsoft Analysis:** JX2 maps consist of `.wor` and `.map` files divided into Regions. Each cell contains multiple layers: ground tiles, obstacle bitmasks, dynamic lighting, and day/night tinting in 2.5D isometric projection.
- **Priority:** **P1**. Spatial environment for all in-game gameplay.
- **Rust Strategy:** Leverage `wgpu` to build a high-performance batched tilemap pipeline, supporting smooth zoom and antialiasing.

### FEAT-07: 2D Sprite Rendering & 3D Character Models
- **Kingsoft Analysis:** JX2 bridged 2D and 2.5D: monsters and scenery use multi-directional Sprite `.spr` files, while player characters combine 3D meshes with skeletal animation and dynamic equipment composition (Paperdoll).
- **Priority:** **P1**. Visual representation of all world entities.
- **Rust Strategy:** Decode `.spr` files into GPU Texture Atlases; implement a custom 3D mesh loader and skinning pipeline for dynamic paperdoll equipment layering.

### FEAT-08: Typography, TCVN3/GBK & Rich-Text
- **Kingsoft Analysis:** The Vietnamese release utilized TCVN3 (ABC legacy 1-byte encoding) combined with bitmap/GDI fonts. Text supports inline color formatting such as `<color=red>`.
- **Priority:** **P1**. Critical for localization, readability, and user experience.
- **Rust Strategy:** High-performance TCVN3/CP1258/GBK to UTF-8 transcoding; crisp text rasterization via `ab_glyph` and `cosmic-text`.

### FEAT-09: SFX Audio System & BGM Streamer
- **Kingsoft Analysis:** `sound.dll` wraps DirectSound: streaming `.mp3` background music per map area and triggering `.wav` sound effects for footstep audio, sword clashes, and spell effects.
- **Priority:** **P2**. Atmosphere and acoustic feedback.
- **Rust Strategy:** Use `kira` for non-blocking streaming, smooth map crossfades, and a 2D spatial sound mixer.

### FEAT-10: DawnUI Base Widget Framework (KWnd)
- **Kingsoft Analysis:** The `DawnUI` core comprises 57 C++ classes: `KWndWindow`, `KWndButton`, `KWndImage`, `KWndText`, `KWndList`, `KWndObjMatrix`, etc. Controls handle mouse and keyboard events with z-ordered visual rendering.
- **Priority:** **P1**. Foundation for all 249 user interface screens.
- **Rust Strategy:** Modern generational widget tree, WPF-style Dock/Stack/Canvas layout passes, hit-testing, and skinning loaded directly from Kingsoft INI files.

### FEAT-11: World Entity Simulation & State Machine
- **Kingsoft Analysis:** Characters and monsters inherit from `KCharacterBase` with explicit state machines: Idle, Walk, Run, Skill, Sit, Stun, Hurt, and Death.
- **Priority:** **P1**. Governs entity behavior and world simulation.
- **Rust Strategy:** Model states using Rust `enum` variants, enforcing state transition validity at compile time.

### FEAT-12: Movement, A* Pathfinding & Position Sync
- **Kingsoft Analysis:** Map cells are partitioned into obstacle categories (Walkable, Movement Blocked, Missile Blocked, Flyover). Clicking initiates A* pathfinding, dispatches target coordinates to server, and smoothly interpolates positions.
- **Priority:** **P1**. Responsive movement without wall-clipping or desynchronization.
- **Rust Strategy:** Cache-friendly flat-array A* pathfinder with client-side prediction and server reconciliation.

### FEAT-13: Combat, Martial Arts Skills & Missiles
- **Kingsoft Analysis:** Ten major martial arts sects (Shaolin, Wudang, Tang Clan, Emei, Beggar's Sect, etc.) with active, passive, AoE, and ballistic missile skills (`KMissle` trajectory calculation), governed by Five Elements interactions.
- **Priority:** **P1**. Core driver of PK, PvE grinding, and Song-Jin battlegrounds.
- **Rust Strategy:** Decouple skill configuration tables (`settings/skill.txt`) from execution pipelines, precisely controlling frame-by-frame hitboxes.

### FEAT-14: Item System, Inventory F4 & Equipment F3
- **Kingsoft Analysis:** Grid matrix storage (`KWndObjMatrix`), drag-and-drop mechanics, 10–25 equipment slots (weapons, armor, jewelry, mounts, mantles, secret books), randomized stats, durability, and gem socketing.
- **Priority:** **P1**. Economy and character progression backbone.
- **Rust Strategy:** Type-safe data structures, safe slot swaps, and instant real-time combat power calculations.

### FEAT-15: Collection of 249 KUi UI Screens
- **Kingsoft Analysis:** 249 `KUi*` classes implementing individual dialogs: F3 Stats, F4 Inventory, F5 Skills, F11 Quests, MiniMap, Full-screen TAB map, Guild, Mentorship, Arena, and Ranking boards.
- **Priority:** **P2**. Delivers full UI parity with the legacy client.
- **Rust Strategy:** Modular screens loading layout definitions directly from `Ui/*.ini` files to preserve exact visual pixel parity.

### FEAT-16: NPC Dialogs, Merchant Shops & Quests
- **Kingsoft Analysis:** Interacting with an NPC requests options from the server, rendering `KUiNpcDialog`. Supports potion/equipment vendor shops, warehouse storage, and quest turn-in/acceptance.
- **Priority:** **P2**. Storyline progression and player daily routine.
- **Rust Strategy:** Responsive dialog dispatch and intuitive merchant store workflows.

### FEAT-17: Chat Channels, Guilds, Parties & Trading
- **Kingsoft Analysis:** Multi-channel chat (World, Sect, Party, Guild, Whisper), rich-text item hyperlinks, XP-sharing party mechanics, guild structures, castle sieges, and 2-step direct trading.
- **Priority:** **P2**. Community and social interaction backbone.
- **Rust Strategy:** Rich-text chat formatting and atomic, verified two-step trade transactions.

### FEAT-18: Lua Scripting VM & Shortcut Dispatcher
- **Kingsoft Analysis:** Kingsoft embedded Lua to script UI interactions (`Ui/autoexec.lua`). `KShortcutKeyCentre` routes F1-F12 hotkeys, number row 1-8, and Esc handling.
- **Priority:** **P2**. Script customization and fixing legacy modal conflicts.
- **Rust Strategy:** Modern embedded Lua engine and smart hotkey management (`SmartEsc`), preventing modal window deadlock.

### FEAT-19: Cross-Platform Linux/macOS & Packaging
- **Kingsoft Analysis:** Legacy binary is 100% bound to 32-bit Windows PE (x86), DirectX 9, and Win32 APIs.
- **Priority:** **P3**. Future-proofing the client on Linux (Steam Deck, Ubuntu) and macOS (Apple Silicon).
- **Rust Strategy:** Pure Rust adhering to POSIX standards and `wgpu` graphics, supporting native cross-compilation without Wine emulators.

### FEAT-20: Integration Bug Fixes & Infrastructure Reliability
- **Analysis:** Bugs identified while implementing unrelated features (GPU driver crashes, flaky tests, documentation drifts) are frequently ignored as "out of scope"; this feature provides an official tracking mechanism.
- **Priority:** **P1** for infrastructure stability and CI reliability.
- **Rust Strategy:** Clean and reproducible CI — every issue receives a task Task-20-YY + code B-xx with before/after measurements and explicit mitigation rationale.
