# Evidence: Workspace Refactoring Inventory

- **Source Artifact(s):** `crates/**/*.rs` (`769` `.rs` files under `crates/`), excluding `target/`, `.git/`, `.agents/` (including `69` unrelated fixture `.rs` files in `.agents/tmp/`) and generated file `crates/jx2-net/src/codec/sbox.rs` (`72,073` B, `719` lines, SHA-256 `386d8ad419bb2d36196355fdbcf6b5a1ab333276c11827ca95e342e68b145731`). Per-file hashes for the 18 Selected, 8 Excluded, and 17 Deferred files are tabulated below.
- **Baseline Commit:** `79681bd39797fcdd40226f5d02b527ba169f97f0`
- **Date:** 2026-12-29
- **Confidence:** **Observed** (file inventories, byte sizes, SHA-256 hashes, brace-depth line counts, existing `FEAT-01..23` / `RESEARCH` allocation); **Derived** (percentage shares, `#[cfg(test)]` splitter edge-case deltas, grouping into Selected/Excluded/Deferred); **Recommended** (module/function size targets and `FEAT-24` priority ordering).
- **Reproduce:** `git rev-parse HEAD` and a PowerShell/C# brace-depth `#[cfg(test)]` splitter walking `crates/**/*.rs` (excluding `target/`, `.git/`, `.agents/`) paired with `Get-FileHash -Algorithm SHA256` per file.
- **Used by:** `TASK-24-01` through `TASK-24-29`

---

## 1. Counting Method & `#[cfg(test)]` Edge Cases

Counts were produced by a PowerShell/C# brace-depth splitter scanning `crates/**/*.rs` while skipping `target/`, `.git/`, and `.agents/`. Each item preceded by `#[cfg(test)]` is counted into `inline_test` lines; all remaining lines in a `prod_src` file count toward `prod`.

Because single-item `#[cfg(test)]` attributes on individual helper functions or expression blocks differ slightly from a contiguous split at the first `#[cfg(test)] mod tests`, the following deltas are recorded explicitly (**Observed** / **Derived**):

| File | Automated cfg-gated (`prod / test`) | Contiguous split (`prod / test`) | Edge-case cause |
| :--- | :---: | :---: | :--- |
| `crates/jx2-screens/src/host.rs` | `18,566 / 1,472` | `18,582 / 1,456` | 16-line `#[cfg(test)]` branch inside `open_external_url` (`L2809–2824`) |
| `crates/jx2-screens/src/host/skill_screen.rs` | `5,048 / 715` | `5,047 / 716` | Single-item test helper (e.g., `fn is_f5_scroll_target`) |
| `crates/jx2-ui/src/shell/mod.rs` | `2,007 / 205` | `2,008 / 204` | Single-item `#[cfg(test)]` boundary accounting |
| `crates/jx2-ui/src/render/draw_list.rs` | `1,520 / 27` | `1,521 / 26` | Single-item `#[cfg(test)]` boundary accounting |

Notes:
- `.agents/tmp/` contains `69` unrelated fixture `.rs` files excluded by scoping strictly to `crates/`.
- `crates/jx2-net/src/codec/sbox.rs` (`719` lines, `72,073` B, SHA-256 `386d8ad419bb2d36196355fdbcf6b5a1ab333276c11827ca95e342e68b145731`) is generated data and excluded from refactoring.

---

## 2. Workspace Totals & Crate Breakdown

**Observed** totals under `crates/`:

| Category | Files | Prod lines | Inline test lines | Total lines |
| :--- | ---: | ---: | ---: | ---: |
| `prod_src` | `326` | `228,179` | `28,362` | `256,541` |
| `test_file` | `424` | — | — | `270,045` |
| `example` | `19` | — | — | `5,618` |
| **Total** | **`769`** | **`228,179`** | **`28,362`** | **`532,204`** |

All 18 workspace crates (`prod_src` files only):

| Crate | `prod_src` files | Prod lines | Inline test lines | Total lines |
| :--- | ---: | ---: | ---: | ---: |
| `jx2-screens` | 60 | 76,653 | 15,707 | 92,360 |
| `jx2-protocol` | 19 | 22,601 | 394 | 22,995 |
| `jx2-world` | 28 | 22,582 | 1,544 | 24,126 |
| `jx2-ui` | 47 | 22,242 | 3,683 | 25,925 |
| `jx2-render` | 24 | 18,982 | 3,263 | 22,245 |
| `jx2-app` | 19 | 17,389 | 1,376 | 18,765 |
| `jx2-item` | 16 | 10,601 | 427 | 11,028 |
| `jx2-combat` | 18 | 7,723 | 524 | 8,247 |
| `jx2-social` | 10 | 4,862 | 0 | 4,862 |
| `jx2-audio` | 16 | 4,311 | 977 | 5,288 |
| `jx2-nav` | 13 | 3,771 | 61 | 3,832 |
| `jx2-script` | 7 | 3,672 | 221 | 3,893 |
| `jx2-text` | 15 | 3,454 | 25 | 3,479 |
| `jx2-net` | 10 | 2,857 | 33 | 2,890 |
| `jx2-quest` | 6 | 2,780 | 0 | 2,780 |
| `jx2-data` | 9 | 1,542 | 0 | 1,542 |
| `jx2-vfs` | 7 | 1,503 | 46 | 1,549 |
| `jx2-xtask` | 2 | 654 | 81 | 735 |
| **Total (18 crates)** | **326** | **228,179** | **28,362** | **532,204** *(incl. tests/examples)* |

*Note: `prod_src` total across all 18 crates is `256,541` lines (`228,179` prod + `28,362` inline test).*

---

## 3. Task Namespace Allocation & Size Targets

- **Existing allocation (Observed):** `FEAT-01`..`FEAT-23` = `870/870` completed (`0` in progress, `0` planned); `RESEARCH` = `25/25` completed (`0` planned); `0` conflicts. Allocated new namespace: **`FEAT-24`** (`TASK-24-01` through `TASK-24-29`).
- **Practical size targets (Recommended):**
  - Production modules: `<= 1,100` prod lines (typical `300–1,000`).
  - Functions: `<= 150` prod lines (documented exceptions: exhaustive flat protocol/opcode matchers and declarative GPU pipeline initialization).
  - Test files: `<= ~1,500` lines per `docs/05_TASK_CREATION.md` §2.7.
- **Oversized integration test files (Observed — out of scope for this prod-source refactor unless explicitly added):** `pak_skin_atlas_tests.rs` (`5,207` L), `network_sync_tests.rs` (`4,109` L), `skill_screen_tests.rs` (`4,108` L).

---

## 4. Priority Matrix — 18 Selected Files

Combined scope: **`81,491` prod lines = `35.7%` of `228,179` prod lines in `crates/`** (**Derived**), plus shared-helper extraction from `host/trade.rs` and `host/enhance.rs` in `TASK-24-01` (see [host-submodules-and-ui-helpers.md](host-submodules-and-ui-helpers.md)).

| # | File | Prod | Test | Total | Bytes | SHA-256 | Priority (Risk) | Tasks |
| ---: | :--- | ---: | ---: | ---: | ---: | :--- | :--- | :--- |
| 1 | `crates/jx2-screens/src/host.rs` | 18,566 | 1,472 | 20,038 | 899,814 | `b04c05d2c991f89153e8876f301b01d58dfdf3bba8f35e81a0f7b3f7cd30ef1b` | P0 (High) | `TASK-24-06..11` |
| 2 | `crates/jx2-app/src/game_session.rs` | 10,645 | 729 | 11,374 | 448,924 | `0116fbc4c44c3d57215660c842fbbdb86ccb25c5dbcf9aef7b0607da2b541ed5` | P0 (High) | `TASK-24-12..15` |
| 3 | `crates/jx2-ui/src/item_screen.rs` | 5,527 | 911 | 6,438 | 242,733 | `638a719d6fa0ec920b5025b65114f46d8804b1ab0264e68880f76276f1b54681` | P0 (High) | `TASK-24-16` |
| 4 | `crates/jx2-screens/src/host/skill_screen.rs` | 5,048 | 715 | 5,763 | 204,923 | `bd3f1c5ce0d87ec1ffbda618700c936c528a8f6906d490801a0cc60e8217399e` | P0 (High) | `TASK-24-02` |
| 5 | `crates/jx2-world/src/world.rs` | 4,775 | 198 | 4,973 | 204,235 | `56af51140a3177dfc707cdfd688a5d3e76c725d2593b1bab69b42fb3839e302e` | P0 (High) | `TASK-24-19` |
| 6 | `crates/jx2-protocol/src/item.rs` | 4,070 | 0 | 4,070 | 123,530 | `063c8468896cac0fda8e1fb29ab0cce09884b8d0a783845dd18cb6d4439acf52` | P2 (Medium) | `TASK-24-27` |
| 7 | `crates/jx2-protocol/src/social.rs` | 3,809 | 18 | 3,827 | 131,922 | `ae3a436a9574cf8a41c5d6980fddbe80535f455565c28310ffb26c4f7328756d` | P2 (Medium) | `TASK-24-26` |
| 8 | `crates/jx2-render/src/entity_pipeline.rs` | 3,460 | 214 | 3,674 | 147,002 | `8a6df47d8426685321d50429d60912ff5a6f31b978cf68d22dda37c0cd4d8e08` | P1 (High) | `TASK-24-23` |
| 9 | `crates/jx2-screens/src/host/guild.rs` | 3,429 | 227 | 3,656 | 130,409 | `cf8c4104200d8b74263504055436022ae07a4c1a4dab0a183476a67459977c56` | P1 (High) | `TASK-24-03` |
| 10 | `crates/jx2-screens/src/world_renderer.rs` | 3,156 | 1,135 | 4,291 | 166,744 | `4227d635ecd96bcc78e006077ccc0e60de45bf8c62a5386dd35b6ab4f7414f85` | P1 (High) | `TASK-24-24` |
| 11 | `crates/jx2-world/src/sync.rs` | 3,134 | 0 | 3,134 | 135,408 | `697d9b48553882efa4db786de160ffbe2533da4e026a3433243ff6293d434141` | P0 (High) | `TASK-24-20` |
| 12 | `crates/jx2-world/src/render_bridge.rs` | 3,050 | 480 | 3,530 | 142,487 | `e398e7681e47274becf76ad4a571fddb5d57283da4ae660beb65fc429d696bf0` | P0 (High) | `TASK-24-21` |
| 13 | `crates/jx2-render/src/npcres.rs` | 2,713 | 155 | 2,868 | 110,389 | `28275d5a34c8e7fab1758948fd3115079a52ed9e7cdacff81e365508ef3141d2` | P1 (High) | `TASK-24-22` |
| 14 | `crates/jx2-protocol/src/chat.rs` | 2,705 | 0 | 2,705 | 103,212 | `c2884cf46ec98c5d723c60fc0bababdd28a4314a043d65c756000d5c75bec138` | P2 (Medium) | `TASK-24-25` |
| 15 | `crates/jx2-screens/src/host/party.rs` | 2,371 | 213 | 2,584 | 83,796 | `59d264c8be3b300a33f2b74991b8625b28f6617a064fc4429f3c0d69715c51cf` | P1 (Medium) | `TASK-24-04` |
| 16 | `crates/jx2-ui/src/shell/mod.rs` | 2,007 | 205 | 2,212 | 87,081 | `ddb92e0e0153d7b4f9440eec9f4fa48164efe9fe2ffedf830cede9984c3917e4` | P2 (Medium) | `TASK-24-18` |
| 17 | `crates/jx2-ui/src/render/draw_list.rs` | 1,520 | 27 | 1,547 | 55,966 | `115068e22d2732fb413d36f2c0337b4b26bb5099dac1047f623869c7884a936d` | P2 (Medium) | `TASK-24-17` |
| 18 | `crates/jx2-script/src/runtime.rs` | 1,506 | 158 | 1,664 | 56,791 | `4fec7106e6ae2eecc4f2039e6d0ee3fd49f8ef49bbd7fe409ceb493159484031` | P2 (Medium) | `TASK-24-28` |

---

## 5. Excluded Items (9 Files + 3 Folder-Split Exclusions)

**1 generated file + 8 prod files excluded from decomposition:**

| File | Prod lines | SHA-256 | Reason |
| :--- | ---: | :--- | :--- |
| `crates/jx2-net/src/codec/sbox.rs` | 719 (tot) | `386d8ad419bb2d36196355fdbcf6b5a1ab333276c11827ca95e342e68b145731` | Generated cipher S-box table |
| `crates/jx2-screens/src/script_bridge.rs` | 793 | `7307b0ed8aec9241045c7627925a93f7fa21c9e5cb26bf72527e77782698695b` | Stateless lookup/parser tables |
| `crates/jx2-render/src/mesh.rs` | 758 | `a114e690243295ed70c65cd1f5c21a6a33e46d6fa0fbb8646865bac23e615dc1` | Single cohesive binary `.mesh` reader |
| `crates/jx2-protocol/src/dispatcher.rs` | 1,612 | `c48a5d9e606b87547804b27b163cd3fc628ceabbfbf6c90071d64fb26d2c841e` | Exhaustive flat opcode router |
| `crates/jx2-protocol/src/opcode.rs` | 1,582 | `0f778a753dfd074ae573b861cb22c6601cf2b5a5c213261e34632b476cf33edc` | Authoritative C2S/S2C length table matching `z_unpacked.exe` |
| `crates/jx2-protocol/src/player.rs` | 1,425 | `de609ddaa40d9b30291cb4d976928106fcac6cb958137e449cc9b304b832e143` | Single cohesive domain |
| `crates/jx2-world/src/relation.rs` | 910 | `3e1cd1f818acd629389b9676554cf7db9952629a5e244c3d83fce71d8237022c` | 556L VA-by-VA `KNpc::GetRelation` transcription |
| `crates/jx2-ui/src/render/renderer.rs` | 1,107 | `d5d329c47901ce944f0b4e6f39941a5fea10df803bc5d826d0069862faef68f0` | Flat declarative wgpu pipeline setup |
| `crates/jx2-ui/src/layout/engine.rs` | 1,093 | `d4509d703c05a5a1d23145d49ed623274b79ba9b8c847f5f7e1f6994c9d2f062` | Single recursive measure/dock pass |

**3 `ParityScreenModule` folder-split exclusions** (cohesive modules; inline tests account for much of total size):

| File | Prod | Inline test | Total | SHA-256 | Notes |
| :--- | ---: | ---: | ---: | :--- | :--- |
| `crates/jx2-screens/src/host/enhance.rs` | 1,882 | 1,316 (41.2%) | 3,198 | `eab186a551b64aae86decaa1575e57fd4c6b13a7142916f38f6b3a439c15feb5` | Extracts only 42L shared helpers in `TASK-24-01` |
| `crates/jx2-screens/src/host/ib_shop.rs` | 1,415 | 483 | 1,898 | `fc6c13a1d6e6ca547ebeddc52c45f3ca983b8f2179b403e1987326e3400b9035` | Cohesive `ParityScreenModule` |
| `crates/jx2-screens/src/host/crafting.rs` | 1,263 | 1,077 (46.0%) | 2,340 | `6456426599f8c8cd00cefcd2d707f9b642fe22c8009f90b32da8ab789eb550b8` | Cohesive `ParityScreenModule` |

---

## 6. Deferred Items (17 Files — Cohesive or Low-ROI Today)

| # | File | Prod lines | SHA-256 | Notes |
| ---: | :--- | ---: | :--- | :--- |
| 1 | `crates/jx2-screens/src/host/storage.rs` | 2,068 | `5d60a59f161cf6882c4abbcce354ee2f29f17c2be147f071b091f0c9f9b14280` | Helper dedup only in `TASK-24-05` |
| 2 | `crates/jx2-screens/src/host/chat.rs` | 1,878 | `cb936de103c5ee9b46f41684f76419cf540ef8979a81066587ae17029b86f4de` | Helper dedup only in `TASK-24-05` |
| 3 | `crates/jx2-screens/src/host/stall.rs` | 1,804 | `1ddbfec1c918e2a903754940e1d231c74dc593bd9da6c10a312a767635cbdbba` | Helper dedup only in `TASK-24-05` |
| 4 | `crates/jx2-screens/src/host/trade.rs` | 1,735 | `dc74707705323c8f97906f98186274bba94d1202cbd2106ca2d4ccda1f5df1b5` | Shared helpers extracted in `TASK-24-01` |
| 5 | `crates/jx2-screens/src/host/shop.rs` | 1,604 | `e5db3f5e6d1ffeae059850a4ec21c63bd8b1a7b817fb953792abfeb602644b5d` | Helper dedup only in `TASK-24-05` |
| 6 | `crates/jx2-protocol/src/npc.rs` | 1,827 | `7b91ff14b73c7ff708b05eccd4acd485f58dbf6ab60be083d4d636125c3ca3d8` | Cohesive / low ROI |
| 7 | `crates/jx2-item/src/enhance.rs` | 1,801 | `7ae44900d14b6fffe7f5b0c2e2dd1364a953d26c6b71f1aff784f88ddd3ed707` | Cohesive / low ROI |
| 8 | `crates/jx2-ui/src/tree/mod.rs` | 1,764 | `5255d3949c3648db3c8e5df04bc295eaea9ffd260861cfae2152cfe46541bd82` | Cohesive / low ROI |
| 9 | `crates/jx2-combat/src/data/skill_def.rs` | 1,693 | `30b6f6a5b90ab28042cf8c50c689f55dd70503544eec521a44425796a92af724` | Cohesive / low ROI |
| 10 | `crates/jx2-combat/src/missile/engine.rs` | 1,492 | `cb70003c27ef716201ae054991abd52094f3ecbab8fdce70293596b354ca3706` | Cohesive / low ROI |
| 11 | `crates/jx2-app/src/shop.rs` | 1,443 | `50b709c3771ae1c93c5ba890878a052e6c3b3b4ca8dc02251d6d8a1d6fb02770` | Cohesive / low ROI |
| 12 | `crates/jx2-world/src/visual_resources.rs` | 1,437 | `773d56e95ef865fd0d0fdc863d5e8052c0828a4fe04eaca2eabd75f31d4c66c1` | Cohesive / low ROI |
| 13 | `crates/jx2-screens/src/login.rs` | 1,343 | `3643bca1e78cea2a1f157c0de7e902de722f8063fff9a500322ca99723ed75c5` | Cohesive / low ROI |
| 14 | `crates/jx2-screens/src/main.rs` | 1,247 | `39242f8d2052ba31d7da847c0c539a8d8bf9e45d0b0ab00f4702b0a2c17eab82` | Cohesive / low ROI |
| 15 | `crates/jx2-screens/src/role_preview.rs` | 1,220 | `d57371252a89ed8204733396c7c6384b9805db18991fe79bb93450ab8a3fc279` | Cohesive / low ROI |
| 16 | `crates/jx2-world/src/player_visual.rs` | 1,193 | `8c3f73a6cd8f4df37afb17bdda777b77e5814b39060c1056796d5515d0898e97` | Cohesive / low ROI |
| 17 | `crates/jx2-render/src/fx.rs` | 1,188 | `254e6a75143b445881658ac690e45ca388c34fa1df26f8dc976dace7d0a3cee7` | Cohesive / low ROI |

---

## 7. Open Unknowns Cross-Reference

- **`U-24-1`:** Orphaned 158L `party_hud_menu` in `crates/jx2-screens/src/host/party.rs` (0 prod callers, 1 inline test); see [host-submodules-and-ui-helpers.md](host-submodules-and-ui-helpers.md).
- **`U-24-2`:** `item_screen.rs` crate placement (`jx2-ui` vs higher crate; Option A in-place split recommended); see [jx2-ui-item-screen-and-core-decomposition.md](jx2-ui-item-screen-and-core-decomposition.md).
- **`U-24-3`:** Bidirectional intra-crate import `jx2_world::world` ↔ `jx2_world::render_bridge` (`MissileAudioEvent` ↔ `SkillAudioCommand`/`WorldState`); see [jx2-world-simulation-decomposition.md](jx2-world-simulation-decomposition.md).
- **`U-24-4`:** Visibility/re-export boundary for `host/tests.rs` vs `106/122` integration test targets and `open_external_url`'s 16L `#[cfg(test)]` branch; see [screen-host-decomposition.md](screen-host-decomposition.md).
- **`U-24-5`:** `OfflineTradeState::pending_s2c_sync` and 3-way economy-panel reset convergence pending wire observation; see [game-session-decomposition.md](game-session-decomposition.md).


## Addendum — 2026-12-30 (Post-Refactor Audit)

- **Reference:** `feat/TASK-24-29` at `e753f5af` compared with the §4 baseline at `79681bd39797fcdd40226f5d02b527ba169f97f0`. All 14 prerequisite task rows were marked Completed in the FEAT-24 index.
- **Confidence:** Observed command results, file counts, and name coverage. The production-line counts use the lexical scan described below.

### Workspace verification

| Command | Result |
| :--- | :--- |
| `cargo nextest --version` | `cargo-nextest 0.9.152` |
| `cargo nextest run --workspace --no-fail-fast -j 4` | Exit 0. 3,286 passed, 0 failed, and 9 skipped across 436 binaries. Nextest flagged 2 passing tests as slow. Run time 2,227.024 seconds. |
| `cargo test --workspace --doc` | Exit 0. 6 passed, 0 failed, and 0 ignored. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Exit 0 with zero warnings or errors. |
| `cargo fmt --all -- --check` | Exit 1. Windows returned `The filename or extension is too long. (os error 206)` while invoking rustfmt with the workspace-wide arguments. |
| `cargo fmt -p $pkg -- --check` for each package below | All 18 commands exited 0 with zero formatting differences. |

The package-level invocation shortens the rustfmt argument list while covering every workspace package. This follows the [prior Windows reproduction](social-friends-mail-chat-and-emotes-parity.md#addendum-2026-12-28--task-17-12-02-implementation-notes) and the formatting precedent in Task-17-12-02/03. The exact package loop was:

```powershell
$packages = 'jx2-app','jx2-audio','jx2-combat','jx2-data','jx2-item','jx2-nav','jx2-net','jx2-protocol','jx2-quest','jx2-render','jx2-screens','jx2-script','jx2-social','jx2-text','jx2-ui','jx2-vfs','jx2-world','jx2-xtask'
foreach ($pkg in $packages) {
    cargo fmt -p $pkg -- --check
    Write-Output "FMT $pkg EXIT $LASTEXITCODE"
}
```

The three preceding repair commits, `e537f0b4`, `a12c647d`, and `e753f5af`, addressed successive batches of 23, 7, and 4 failing workspace test fixtures. `a12c647d` also addressed four Clippy diagnostics.

### Production line counts

The original inventory records the PowerShell/C# method without a runnable script. This audit used an equivalent Node.js brace-depth scan executed inline over `git show <baseline>:<path>` and `git ls-files crates` (filtered to `^crates/[^/]+/src/.*\.rs$`, 464 files). It masks comments and literals while preserving physical line breaks, subtracts lines covered by `#[cfg(test)]` items (files declared with `#[cfg(test)] mod …;` count as zero production lines), and uses `git ls-tree -r --name-only <baseline> -- crates` plus `git diff --no-renames --diff-filter=A` / `--diff-filter=M` to distinguish new paths and threshold crossings.

The `Before` column uses the recorded §4 counts. The substitute scan reproduced 17 of 18 baseline counts and measured the old `host.rs` at 18,578 production lines. It excluded the four physical lines of the nested `#[cfg(test)]` branch in `open_external_url`, compared with the 16-line adjustment recorded in §1. The difference has no effect on the post-refactor threshold check.

Each façade is the corresponding folder's `mod.rs`. Submodule counts exclude the façade. The `host.rs` row counts its own extraction files and excludes the separately tracked skill, guild, and party trees, the existing host siblings, and the shared `ui_helpers.rs` extraction.

| Baseline file under `crates/` | Before, prod | Façade after, prod | Submodules, prod + test | Largest submodule by prod lines | Largest submodule by physical lines |
| :--- | ---: | ---: | :--- | :--- | :--- |
| `jx2-screens/src/host.rs` | 18,566 | 2,418 | 20 + 1 | `input_pre_shell.rs` (1,326) | `tests.rs` (1,724) |
| `jx2-app/src/game_session.rs` | 10,645 | 537 | 14 + 1 | `navigation.rs` (1,250) | `navigation.rs` (1,250) |
| `jx2-ui/src/item_screen.rs` | 5,527 | 48 | 11 + 1 | `controller.rs` (982) | `controller.rs` (982) |
| `jx2-screens/src/host/skill_screen.rs` | 5,048 | 433 | 8 + 1 | `f5_book.rs` (959) | `f5_book.rs` (959) |
| `jx2-world/src/world.rs` | 4,775 | 244 | 7 + 1 | `fsm.rs` (1,041) | `fsm.rs` (1,041) |
| `jx2-protocol/src/item.rs` | 4,070 | 158 | 6 + 0 | `inventory.rs` (1,101) | `inventory.rs` (1,101) |
| `jx2-protocol/src/social.rs` | 3,809 | 109 | 7 + 0 | `notify.rs` (772) | `notify.rs` (772) |
| `jx2-render/src/entity_pipeline.rs` | 3,460 | 401 | 7 + 1 | `scene_pass.rs` (962) | `scene_pass.rs` (962) |
| `jx2-screens/src/host/guild.rs` | 3,429 | 596 | 5 + 1 | `synthetic_panel.rs` (1,184) | `synthetic_panel.rs` (1,184) |
| `jx2-screens/src/world_renderer.rs` | 3,156 | 622 | 6 + 1 | `vfx_3e.rs` (781) | `tests.rs` (1,130) |
| `jx2-world/src/sync.rs` | 3,134 | 399 | 5 + 0 | `entity_sync.rs` (1,196) | `entity_sync.rs` (1,196) |
| `jx2-world/src/render_bridge.rs` | 3,050 | 233 | 6 + 1 | `reconcile.rs` (904) | `reconcile.rs` (904) |
| `jx2-render/src/npcres.rs` | 2,713 | 126 | 4 + 1 | `resolve.rs` (964) | `resolve.rs` (964) |
| `jx2-protocol/src/chat.rs` | 2,705 | 121 | 4 + 0 | `tong_s2c.rs` (1,306) | `tong_s2c.rs` (1,306) |
| `jx2-screens/src/host/party.rs` | 2,371 | 139 | 5 + 1 | `panel_synthetic.rs` (946) | `panel_synthetic.rs` (946) |
| `jx2-ui/src/shell/mod.rs` | 2,007 | 782 | 6 + 1 | `dispatch.rs` (851) | `dispatch.rs` (851) |
| `jx2-ui/src/render/draw_list.rs` | 1,520 | 538 | 2 + 0 | `emit.rs` (620) | `emit.rs` (620) |
| `jx2-script/src/runtime.rs` | 1,506 | 227 | 4 + 1 | `bindings_kluascript.rs` (593) | `bindings_kluascript.rs` (593) |
| **Total** | **81,491** | **8,131** | **127 + 13** | | |

No newly extracted production submodule exceeds 1,500 lines, and no modified existing source crossed that threshold. The sole added path over 1,500 lines, `host/mod.rs`, is the retained `host.rs` façade. Its 2,418 production lines and 2,420 physical lines fit the [documented 2,140–2,440-line range](screen-host-decomposition.md#addendum-2026-12-29--task-24-10-host-size). The [documented single-enum Tong codec exception](render-protocol-script-decomposition.md#14-cratesjx2-protocolsrcchat-task-24-25) measures 1,306 production lines.

### Public façade coverage

The scan compared public module-scope declarations and the exported names of `pub use` trees, including aliases. It expanded the two post-refactor local globs in `entity_pipeline` and `render_bridge`. All 656 baseline module-scope public names, including 176 explicitly re-exported names, appear at their corresponding façade paths across all 18 modules. Zero re-exported names were dropped. `game_session::LocalStatAllocationState` now forwards through `character_and_pets`, which still re-exports the original `jx2_world` type. This comparison covers names and re-export paths at module scope.

### Tracked unknowns

- **`U-24-1`** remains open under `TASK-24-04`. `host/party/hud_menu.rs` isolates the menu. The source scan found one unit test exercising the entry points and no production callers outside the isolated menu implementation. The decision to wire or retire it remains deferred. [Host submodules evidence](host-submodules-and-ui-helpers.md#4-open-unknowns)
- **`U-24-2`** adopted Option A under `TASK-24-16`. `jx2-ui/src/lib.rs` still exposes `item_screen` from `jx2-ui`, with the implementation under `item_screen/`. A crate relocation remains deferred. [Item screen evidence](jx2-ui-item-screen-and-core-decomposition.md#2-crate-boundary-evaluation-u-24-2)
- **`U-24-3`** remains tracked under `TASK-24-19` and `TASK-24-21`. `world` still uses `render_bridge::MissileAudioEvent`, and `render_bridge` still imports `world::{SkillAudioCommand, WorldState}`. [World simulation evidence](jx2-world-simulation-decomposition.md#2-public-api--cross-module-contracts-u-24-3)
