# Danh Mục Task Chi Tiết — FEAT-07: Render Sprite 2D & Model Nhân Vật 3D/Animation (`jx2-render`)

> [!IMPORTANT]
> **Chiến lược Tiết Kiệm Token:**
> Khi tiếp nhận yêu cầu làm việc trên `FEAT-07`, AI Agent **CHỈ ĐỌC FILE NÀY** để xác định task tiếp theo có trạng thái `[ ]` hoặc `[/]`, sau đó **CHỈ NẠP DUY NHẤT FILE `Task-07-YY.md` TƯƠNG ỨNG**. Tuyệt đối không đọc đồng loạt toàn bộ các file task đã hoàn thành `[x]`.

---

## Tổng Quan Lộ Trình 4 Phase Tiến Hóa (`FEAT-07`)

Dựa trên kết quả dịch ngược chuyên sâu nhị phân `represent3.dll` (SHA-256: `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`), `Engine.dll`, `Shiina.dll` cùng đối soát trực tiếp các gói `.pak` thực tế (`spr.pak`, `resource.pak`, `image.pak`, `uimage.pak`, `settings.pak`, `settings_c.pak`) trong bản **Client 2021** (`D:\Games\Volam\Client-2021-Offline-Original`), hệ thống hiển thị thực thể lai 2D/3D của Võ Lâm Truyền Kỳ 2 được phân rã thành **4 Phase tiến hóa** gồm **9 Task**:

### Phase 1: Giải Mã Sprite 2D (`.spr`) & Bộ Điều Khiển Hoạt Ảnh 8 Hướng
| Mã Task | Trạng Thái | Tên Task | Tóm Tắt 1 Câu | File Chi Tiết |
| :--- | :---: | :--- | :--- | :--- |
| **Task-07-01** | `[x]` | **Bộ Giải Mã Nhị Phân Sprite 2D (`.spr`) & Giải Nén RLE** | Tái hiện 100% cấu trúc `SPRHEAD` (32B), bảng màu 256 RGB, `SPROFFS`, 3 biến thể lưu trữ (Monolithic RLE, `TYPE_FRAME` phân mảnh, DDS Atlas `bNewSpr`) và giải nén RLE (`VA 0x10008c40` / `0x10009a90`). | [`Task-07-01.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-07/Task-07-01.md) |
| **Task-07-02** | `[x]` | **Máy Trạng Thái Hoạt Ảnh Sprite 2D (`SpriteAnimator`), Neo Tâm & Cắt UV** | Xây dựng bộ điều khiển hoạt ảnh đa hướng (`1`/`8`/`16` hướng), công thức đặt tọa độ neo tâm `RUIMAGE_RENDER_FLAG_REF_SPOT` và cắt khung UV cục bộ (`VA 0x100154a0..0x10015920`). | [`Task-07-02.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-07/Task-07-02.md) |

### Phase 2: Giải Mã 3D Mesh (`.mesh`), Vật Liệu (`.mtl`) & Hoạt Ảnh Khung Xương/Morph (`.ani`)
| Mã Task | Trạng Thái | Tên Task | Tóm Tắt 1 Câu | File Chi Tiết |
| :--- | :---: | :--- | :--- | :--- |
| **Task-07-03** | `[x]` | **Bộ Giải Mã 3D Mesh (`HSEM`), Cây Xương (`Bone`), Trọng Số Skinning & Socket** | Phân tích định dạng `.mesh` (`0x4d455348` tại `+0x54`, `VA 0x1000e010`), nạp đỉnh/tam giác/subset, phân cấp xương (`FL_`/`GL_`/`AL_`), tối đa 4 trọng số blend/đỉnh và danh sách điểm gắn `Socket`. | [`Task-07-03.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-07/Task-07-03.md) |
| **Task-07-04** | `[x]` | **Bộ Giải Mã Vật Liệu (`.mtl` — `LTAM`) & Hoạt Ảnh 3D (`.ani` — `MINA`)** | Giải mã tệp vật liệu đa tầng `.mtl` (`VA 0x1000f8c0`, khôi phục đường dẫn texture từ path 3dsMax) và tệp hoạt ảnh `.ani` (`VA 0x100106f0`, hỗ trợ Skeletal `type=10` và Vertex Morph `type=1,2`). | [`Task-07-04.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-07/Task-07-04.md) |

### Phase 3: Hệ Thống Paperdoll 3D (`model_t`), Socket Attachment & Bảng Tài Nguyên NPC (`npcres`)
| Mã Task | Trạng Thái | Tên Task | Tóm Tắt 1 Câu | File Chi Tiết |
| :--- | :---: | :--- | :--- | :--- |
| **Task-07-05** | `[x]` | **Bộ Đọc Cấu Hình Tài Nguyên NPC & Trang Bị (`\settings\npcres\*.txt`)** | Đọc các bảng ánh xạ kiểu hình nhân vật (`人物类型.txt`), bộ phận cơ thể (`头部/躯体/下身/坐骑`), vũ khí (`武器图形类型表.txt`), NPC thường (`普通npc资源.txt`) và bảng liên kết hành động. | [`Task-07-05.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-07/Task-07-05.md) |
| **Task-07-06** | `[x]` | **Thực Thể `Model3D` (`model_t`), Ghép Mảnh Paperdoll, Socket & Nội Suy Khung Xương** | Tái hiện bộ tính toán ma trận xương (`final = offset * anim`, `VA 0x1001ef00`), ghép mảnh Paperdoll 4 bộ phận và gắn kết vũ khí/hiệu ứng qua `Socket` (`VA 0x1001f708`). | [`Task-07-06.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-07/Task-07-06.md) |

### Phase 4: Isometric Z-Order Scene Queue (`scene_t`), WGPU Entity Pipeline, Visual FX (`.3e` / `.blade`) & Ứng Dụng Demo Tương Tác Bản Đồ (`map_demo`)
| Mã Task | Trạng Thái | Tên Task | Tóm Tắt 1 Câu | File Chi Tiết |
| :--- | :---: | :--- | :--- | :--- |
| **Task-07-07** | `[x]` | **Hàng Đợi Sắp Xếp Chiều Sâu Isometric (`SceneQueue`) & WGPU Skinned/Sprite Pipeline** | Triển khai hàng đợi phân loại Y/Z-order (`scene_t`) và shader WGSL kết hợp Instanced 2D Sprite + Hardware-Skinned 3D Mesh (thay thế 10 shader `vs.1.1` tại `VA 0x10117a90`). | [`Task-07-07.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-07/Task-07-07.md) |
| **Task-07-08** | `[x]` | **Bộ Giải Mã & Hiển Thị Hiệu Ứng 3D (`.3e`), Vệt Vũ Khí Catmull-Rom (`.blade`) & Tàn Ảnh** | Giải mã tệp hiệu ứng hạt `.3e` (`"3de\0"`/`"a3de"`, `VA 0x10011750`), nội suy vệt sáng vũ khí Catmull-Rom `.blade` (`VA 0x100216a0`) và hàng đợi tàn ảnh chuyển động (`VA 0x100282b4`). | [`Task-07-08.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-07/Task-07-08.md) |
| **Task-07-09** | `[x]` | **Ứng Dụng Demo Tương Tác Bản Đồ 2.5D, Di Chuyển & Nhân Vật 3D/Sprite 2D (`map_demo`)** | Tích hợp nạp tile `.spr` thật vào `WorldMapScene` và xây dựng cửa sổ demo tương tác (`map_demo`) cho phép hiển thị bản đồ game (Tuyền Châu/Thành Đô/Biện Kinh), nhân vật 3D Paperdoll và di chuyển tự do xung quanh bản đồ để kiểm thử thực tế. | [`Task-07-09.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-07/Task-07-09.md) |

### Phase 5: Legacy Parity Remediation (`R-15A`, `R-15B`)
| Task ID | Status | Title | One-Line Summary | Task Document |
| :--- | :---: | :--- | :--- | :--- |
| **Task-07-10-01** | `[ ]` | **Fix `BladeBinaryFile::parse` (`+0x08`/`+0x0c`) & Rename `.3e` `EffectKeyTracks` Fields** | Fix `BladeBinaryFile::parse` header offsets (`0x100130b0..0x100131f2`) to `num_frames` at `+0x08` and `data_offset` at `+0x0c`, rename `.3e` `EffectKeyTracks` fields to legacy `rotation_y_*`/`scale_xyz_*`/`visibility_*`/`rotation_pivot_*`, and add regression tests (`Origin: R-15A`). | [`Task-07-10-01.md`](./Task-07-10-01.md) |
| **Task-07-10-02** | `[ ]` | **Upgrade `BladeTrail` to Persistent Buffers, Unlit Double-Sided `BladeMtl`/Screen-Blend Pipeline & `.blade` Frame Sampling** | Add `blade_trail.wgsl` + double-sided (`cull_mode: None`) unlit alpha/screen-blend pipelines with a persistent growable vertex buffer in `EntityRenderPipeline`, and wire `blade_ani`/`blade_mtl`/`elapsed_ms`/`screen_blend` into `BladeTrailRenderDescriptor` and `update_blade_trails` (`Origin: R-15A`; `Depends on: TASK-07-10-01`). | [`Task-07-10-02.md`](./Task-07-10-02.md) |
| **Task-07-10-03** | `[ ]` | **Parse `DecorateEffectInfo.ini` & Wire `DecorateModel` / `DecorateEffect` Socket Attachments** | Add `DecorateEffectInfo.ini` (`0xfddb46aa`) parser + `NpcResRegistry::decorate_effects` and emit `DecorateModelInfo` mesh + `DecorateEffectInfo` `.3e` socket attachments from `WorldRenderBridge` (`Origin: R-15A`; `Depends on: TASK-07-10-02`). | [`Task-07-10-03.md`](./Task-07-10-03.md) |
| **Task-07-10-04** | `[ ]` | **Decode `Shadow.png` (`.png`/`.tga`/`.spr`) & Wire `NpcResRegistry::shadow_config_for` with `ShadowConfig` Rotation/Type** | Promote `png = "0.17"` to `[dependencies]` in `jx2-render`, add `decode_png` (`tga.rs`), decode `.png`/`.tga`/`.spr` shadow textures in `ensure_shadow_texture`, and pass `ShadowConfig` from `NpcResRegistry::shadow_config_for` via `EntityShadowDescriptor` (`Origin: R-15A`; `Depends on: TASK-07-10-03`). | [`Task-07-10-04.md`](./Task-07-10-04.md) |
| **Task-07-10-05** | `[ ]` | **Parse `color_adjustment.ini` Status Tints & Fix `AfterimageTrail` Material/Multi-Emitter Parity** | Add `ColorAdjustmentTable` (`\settings\color_adjustment.ini`, `0x915953a5`, `/ 256.0`) to `NpcResRegistry` and `resolve_entity_status_tint_with_table`, preserve `ghost.material` in `append_entity_afterimages`, and sample all resolved `.3e` emitters in `append_missile_afterimages` (`Origin: R-15A`; `Depends on: TASK-07-10-04`). | [`Task-07-10-05.md`](./Task-07-10-05.md) |
| **Task-07-11-01** | `[ ]` | **Wire Unified DDS `.spr` Decode Seam Across `jx2-render`, `jx2-ui` & `jx2-screens`** | Add `SprFile::decode_frame_with_reader`/`decode_frame_with_vfs` and route all 4 DDS `.spr` rejection sites (`spr.rs`, `scene.rs`, `sprites.rs`, `world_renderer.rs`) through the unified VFS/PAK `.dds` fallback (`Origin: R-15B`; `Depends on: TASK-07-10-05`). | [`Task-07-11-01.md`](./Task-07-11-01.md) |
| **Task-07-11-02** | `[ ]` | **Parse `weapon_effect_active_info.txt` & Optional `portrait.ini` in `NpcResRegistry`** | Add `WeaponEffectActiveEntry` (`weapon_effect_active_info.txt`), optional `PortraitConfig` (`\settings\portrait.ini`, silent empty default when absent), and load both in `NpcResRegistry::load_from_vfs` (`Origin: R-15B`; `Depends on: TASK-07-10-05`). | [`Task-07-11-02.md`](./Task-07-11-02.md) |
| **Task-07-11-03** | `[ ]` | **Wire `packed_23` (`WeaponEffectActive`) & `extra_slots`/`mount_aura` (`DecorateEffectInfo`) in `WorldRenderBridge`** | Wire `extra_slots[0..6]` (`Cap_%d`/`Cloth_%d`/`Foot_%d`), `mount_aura` (`Horse_%d` / `Horse_%d_%d`), and `packed_23` (`weapon_effect_active_info.txt`) in `WorldRenderBridge::collect_scene_reconciled_into` using `DecorateEffectInfo` (`Origin: R-15B`; `Depends on: TASK-07-10-03, TASK-07-11-02`). | [`Task-07-11-03.md`](./Task-07-11-03.md) |
| **Task-07-11-04** | `[ ]` | **Share One `Arc<NpcResRegistry>` Across `WorldRenderBridge`, `WorldSimulation`, `RolePreviewRenderer`, `ScreenHost` & `main.rs`** | Replace duplicated `NpcResRegistry` instances with a shared `Arc<NpcResRegistry>` cached on `ScreenHost` and passed into `WorldSimulation`, `WorldRenderBridge`, `RolePreviewRenderer`, and `main.rs` (`Origin: R-15B`; `Depends on: TASK-07-11-03`). | [`Task-07-11-04.md`](./Task-07-11-04.md) |

