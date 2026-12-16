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
| **Task-07-10** | `[ ]` | **Fix BladeTrail & BladeBinaryFile (+0x08/+0x0c) Rendering, Shadow.png Decoding, DecorateModel/DecorateEffect Attachments, Status ColorAdjustment Tinting & Afterimage Parity** | Fix `BladeBinaryFile::parse` header offsets (`0x100130b0`), wire unlit double-sided `.blade` `BladeMtl` trails, `DecorateModelInfo`/`DecorateEffectInfo` attachments, `.png`/`.tga`/`.spr` `Shadow.png` decoding, status-effect RGB tinting, and `AfterimageTrail` parity (`Origin: R-15A`). | [`Task-07-10.md`](./Task-07-10.md) |
| **Task-07-11** | `[ ]` | **Wire Unified DDS .spr Decode Seam, WeaponEffectActive (packed_23) & Cap/Cloth/Foot/Horse DecorateEffectInfo Cosmetics, Shared Arc<NpcResRegistry> & Optional portrait.ini** | Wire unified `SprFile::decode_frame_with_vfs` across the 4 DDS `.spr` rejection sites, parse `weapon_effect_active_info.txt` and wire `packed_23`/`extra_slots`/`mount_aura` into `DecorateEffectInfo.ini`, share `Arc<NpcResRegistry>` across renderers, and add optional `portrait.ini` fallback (`Origin: R-15B`; `Depends on: TASK-07-10`). | [`Task-07-11.md`](./Task-07-11.md) |

