# Chỉ Mục Nhiệm Vụ: FEAT-06 — Bản Đồ, Tọa Độ Đẳng Cự 2.5D & Render Địa Hình
> **Crate đích:** `crates/jx2-render` | **Tài liệu gốc:** [`docs/features/FEAT-06-MAP-AND-ISOMETRIC-RENDER.md`](../../features/FEAT-06-MAP-AND-ISOMETRIC-RENDER.md)
> **Binary & Dữ liệu đối soát (2021):** `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll`, `data\maps.pak`, `config.ini` & `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin`, `data\maps_s.pak`

## Danh Sách Task Theo Phase

### Phase 1: Hệ Thống Toán Học Đẳng Cự 2.5D & Phân Tích Dữ Liệu Bản Đồ (.WOR / .DAT)
- [x] [`Task-06-01.md`](./Task-06-01.md) — Cài đặt hệ thống toán học tọa độ Thế giới & Chiếu nghiêng Đẳng cự 2.5D (`Map2Mps`, `Mps2Map`, `world_to_screen`, `screen_to_world`, Camera `LookAt` & Zoom theo `VA 0x006cde00`, `0x006d99d0` và `represent3.dll` `VA 0x10029d30`, `0x1002a2f0`).
- [x] [`Task-06-02.md`](./Task-06-02.md) — Cài đặt bộ phân tích `\maps\map_list.ini`, tệp `.wor` (`[MAIN] rect`, `IsInDoor`, `color`, `windspeed`) và tệp nhị phân Region (`v_%03d\%03d_Region_C.dat` / `Region_S.dat`: 6 Elementary Sections, Obstacle Matrix `16x32`, Trap Matrix, Ground Tiles `8x8` & Ground/Buildin Objects).

### Phase 2: Quản Lý Không Gian & Nạp Động Lưới 9 Vùng (9-Region Active Grid Streaming)
- [x] [`Task-06-03.md`](./Task-06-03.md) — Xây dựng cơ chế quản lý `ActiveRegionGrid` (Lưới 9 vùng `3x3` quanh Camera/Player, liên kết 8 hướng `m_nConnectRegion[8]`, nạp/giải phóng Region từ VFS và truy vấn va chạm `ObstacleKind` / `Trap` xuyên biên).

### Phase 3: Hạ Tầng Đồ Họa WGPU Đa Nền Tảng & Texture Atlas
- [x] [`Task-06-04.md`](./Task-06-04.md) — Khởi tạo `GraphicsContext` WGPU đa nền tảng (`RenderConfig` từ `config.ini`, hỗ trợ cả `winit::window::Window` và chế độ `new_headless` cho kiểm thử tự động, xử lý resize `0x0` an toàn).
- [x] [`Task-06-05.md`](./Task-06-05.md) — Cài đặt bộ quản lý `TerrainTextureAtlas` (`ShelfAtlasPacker` đóng gói RGBA8 không chồng lấn, chống trùng lặp `(path_hash, frame_index)` và chống lem viền UV).

### Phase 4: Render Địa Hình Batch Quad, Ánh Sáng Ngày/Đêm & Tương Tác Bản Đồ
- [x] [`Task-06-06.md`](./Task-06-06.md) — Viết Shader WGSL (`terrain.wgsl`), bảng nội suy ánh sáng ngày/đêm `[TIMEAMBIENT]` (`MIDNIGHT`..`EVENING`) và `TerrainRenderer` gom Batch Quad (`max_batched_quad_count=4096`, Frustum Culling 2D).
- [x] [`Task-06-07.md`](./Task-06-07.md) — Tích hợp `CameraController`, tương tác Click chuột trên bản đồ (`Screen -> World -> Region/Cell/Obstacle`), facade `WorldMapScene` và kiểm thử tích hợp toàn trình `jx2-render`.

### Phase 5: Legacy Parity Remediation (`R-15A`)
- [ ] [`Task-06-08-01.md`](./Task-06-08-01.md) — Fix `WorldMapScene::set_hour_from_tick` & wire S2C 0x60 server-frame day/night sync (`Origin: R-15A`, `[Complexity: Medium]`, `Depends on: TASK-15-33-01`).
- [ ] [`Task-06-08-02.md`](./Task-06-08-02.md) — Gate 3D mesh `PointLights` on `RenderConfig::dynamic_light && OptionsRuntimeToggles::light_switch` (`Origin: R-15A`, `[Complexity: Medium]`, `Depends on: TASK-15-33-01, TASK-06-08-01`).
- [ ] [`Task-06-08-03.md`](./Task-06-08-03.md) — Extend `WeatherTable` & `WorldGpuRenderer` for `KWeatherRain` (`LifeTimeMin/Max`, `LenRate`, `FlareTime` flash) and `KWeatherSnow` (`Origin: R-15A`, `[Complexity: Medium]`, `Depends on: TASK-06-08-02`).
- [ ] [`Task-06-08-04.md`](./Task-06-08-04.md) — Add `KUiLoading` map-transition loading overlay state (`0xf1a6_1d4b`) in `ScreenHost` (`Origin: R-15A`, `[Complexity: Medium]`, `Depends on: TASK-06-08-01`).

