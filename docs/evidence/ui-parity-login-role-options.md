# Evidence: UI Parity Audit — Login, Role Select/Create, Loading & Options

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,update_c,ui}.pak` (EopiVip.ini mount order); workspace `HEAD 0a38f025`
- **Date:** 2026-12-31
- **Confidence:** observed (PAK INI extraction across all 12 legacy pre-world/system layouts, `login_flow_tests`, `hud_resolution_anchoring_tests`, `system_huds_parity_tests`, and source inspection)
- **Reproduce:**
  - `cargo test -p jx2-screens --test login_flow_tests --test hud_resolution_anchoring_tests --test system_huds_parity_tests -- --nocapture`
  - Python PAK extraction of `0x10858ae1`, `0xf1a61d4b`, `0x46ef3b3b`, `0x7676fac8`, `0x2a89b2eb`, `0x83a1ad7d`, `0xedfa442b`, `0x5a8f1093`, `0xfb1b47c4`, `0xa88348cf`, `0xb2b0d28a`, `0xa6e77a63` from `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak`
- **Used by:** Pending task allocation (no open mismatches in this group)

## 1. Element Inventory

| ElementID | Screen | Rust source | Legacy source | Status |
| :--- | :--- | :--- | :--- | :--- |
| `UI-PRE-01` | `KUiLogo` (Startup Splash) | `crates/jx2-screens/src/login.rs` (`LEGACY_LOGO_HASH`) | `shiina.pak` `0x10858ae1` (`12` secs, `100,100 600×400`) | `MATCH` |
| `UI-PRE-02` | `KUiLoading` (Map/World Transition Overlay) | `crates/jx2-screens/src/loading.rs`, `host/world_lifecycle.rs:97-148` | `shiina.pak` `0xf1a61d4b` (`18` secs, `0,108 800×400`, `AutoAglin=1,3,3`) | `MATCH` |
| `UI-PRE-03` | `KUiLoginBackGround` (Login/Role Backdrop) | `crates/jx2-screens/src/login.rs` (`LEGACY_LOGIN_BG_HASH`) | `shiina.pak` `0x46ef3b3b` (`29` secs, `0,0 800×400`, `AutoAglin=1,0,0`) | `MATCH` |
| `UI-PRE-04` | `KUiLogin` (Account/Password Entry) | `crates/jx2-screens/src/login.rs` (`LEGACY_LOGIN_HASH`) | `shiina.pak` `0x7676fac8` (`22` secs, `25,26 750×550`, `AutoAglin=1,3,3`) | `MATCH` |
| `UI-PRE-05` | `KUiSelServer` (Realm/Server Selector) | `crates/jx2-screens/src/login.rs` (`LEGACY_REALM_SELECT_HASH`) | `shiina.pak` `0x2a89b2eb` (`13` secs, `5,5 789×600`, `AutoAglin=1,3,3`) | `MATCH` |
| `UI-PRE-06` | `KUiConnectInfo` (Connection/Status Modal) | `crates/jx2-screens/src/connect_info.rs` (`LEGACY_CONNECT_INFO_HASH`) | `shiina.pak` `0x83a1ad7d` (`14` secs, `0,0 800×600`, `[RuningImgBg]` root) | `MATCH` |
| `UI-PRE-07` | `KUiInputDynamicPassword` (2FA Token Modal) | `crates/jx2-screens/src/host/login_flow.rs` (`LEGACY_DYNAMIC_PASSWORD_HASH`) | `ui.pak` `0xedfa442b` (`10` secs, `50,50 200×300`) | `MATCH` |
| `UI-PRE-08` | `KUiAntiPlug` (Anti-Bot Captcha Modal) | `crates/jx2-screens/src/host/world_lifecycle.rs:11-95` (`LEGACY_ANTI_PLUG_HASH`) | `ui.pak` `0x5a8f1093` (`14` secs, `260,194 288×184`) | `MATCH` |
| `UI-PRE-09` | `KUiSelPlayer` (Role Selection + 3D Preview) | `crates/jx2-screens/src/role_select.rs`, `role_preview.rs` | `shiina.pak` `0xfb1b47c4` (`53` secs, `0,166 800×1024`, `Left_1024=224`, `Left_1280=480`, `Left_1920=870`) | `MATCH` |
| `UI-PRE-10` | `KUiNewPlayer` (Role Creation + Body Preview) | `crates/jx2-screens/src/role_select.rs` (`LEGACY_CREATE_ROLE_HASH`) | `update_c.pak` `0xa88348cf` (`43` secs, `0,0 800×1024`, `AutoAglin=1,3,0`) | `MATCH` |
| `UI-PRE-11` | `KUiESCDlg` (System Menu Modal) | `crates/jx2-screens/src/options.rs` (`LEGACY_SYSTEM_MENU_HASH`) | `shiina.pak` `0xb2b0d28a` (`7` secs, `319,163 165×225`, `AutoAglin=1,3,3`) | `MATCH` |
| `UI-PRE-12` | `KUiOptions` (Audio/Video/Gameplay Settings) | `crates/jx2-screens/src/options.rs` (`LEGACY_OPTIONS_HASH`) | `shiina.pak` `0xa6e77a63` (`41` secs, `276,100 232×391`, `AutoAglin=1,3,3`) | `MATCH` |
| `UI-PRE-13` | Headless Synthetic Pre-World Fallbacks | `STARTUP_HASH` (`0x4a583501`), `LOGIN_SCREEN_HASH` (`0x4a583507`), `ROLE_SELECT_HASH` (`0x4a583508`), `CREATE_ROLE_HASH` (`0x4a583509`), `OPTIONS_SCREEN_HASH` (`0x4a58350a`), `SYSTEM_MENU_HASH` (`0x4a583502`) | *(Only active when `ui.pak`/`shiina.pak` absent)* | `MATCH` |

## 2. Six-Property Verification Summary

- **Geometry (800×600, 1024×768, 1280×800, 1920×1080):** All 12 legacy INIs load directly from the winning PAK (`shiina.pak` / `update_c.pak` / `ui.pak`). `KUiOptions` (`0xa6e77a63`) and `KUiESCDlg` (`0xb2b0d28a`) stay centered via `AutoAglin=1, XAglinType=3, YAglinType=3` (verified by `centered_options_modal_stays_centered_across_resolutions`). `KUiSelPlayer` (`0xfb1b47c4`) applies exact `Left_1024=224`, `Left_1280=480`, `Left_1920=870` offsets while full-screen backdrop `m_ImgBg` stays unoffset.
- **Art & Legacy Missing-Asset Caveat:** `11/12` layouts resolve 100% of their referenced `.spr`/`.jpg` assets across the 14 mounted PAKs. In `LEGACY_LOGIN_BG_HASH` (`0x46ef3b3b`, `shiina.pak`), sections `[Login3_02]`, `[Login3_03]`, `[Login4_02]`, `[Login4_03]` reference `\UImage\第三版\d登陆界面\x新建角色\x新建角色_背景图1280.jpg` (`0x14cea247`) and `...1920.jpg` (`0xd0d68cc0`), which do not exist in any shipped PAK; Rust's `select_legacy_login_bg` falls back to the present `800`/`1024` backdrop asset, matching legacy behavior.
- **Text:** Decoded via `jx2_text::decode_mixed` and rendered with `font.pak` ASF glyphs; `KUiLoading` loads tips directly from `[Main]`/`InfoString` in the mounted PAKs; `KUiConnectInfo` reads `InfoStringTable` (`0x6fcaa162`, `shiina.pak`).
- **States:** `KUiAntiPlug` (`0x5a8f1093`) binds `Select1..Select8` toggle checkboxes + `Qure` confirm button (`world_lifecycle.rs:37-74`); `KUiOptions` separates Master/Music/SFX/Ambient audio buses and toggle checkboxes (`options_separates_music_and_sfx_buses_and_handles_toggles`).
- **Visibility & Behavior:** Verified by `login_flow_tests` (7/7 passed): splash skips on input/timeout to `KUiSelServer`; `KUiLogin` SRD widgets stay hidden; `KUiSelPlayer` cancel returns to `KUiSelServer`; `KUiInputDynamicPassword` clears default text and cancels back to `KUiLogin`; `KUiLoading` opens on enter-game and closes on `S2C_SYNC_END` or exit-to-sel-game.
- **Overlap:** Full-screen backdrops render strictly behind modal/login controls; `KUiConnectInfo` and `KUiAntiPlug` open with `modal=true`, blocking clicks to underlying screens.
