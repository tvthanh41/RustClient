# Chỉ Mục Nhiệm Vụ: FEAT-05 — Bộ Đóng/Gói Giao Thức & Điều Phối Tin Nhắn (Protocol Engine)
> **Crate đích:** `crates/jx2-protocol` | **Tài liệu gốc:** [`docs/features/FEAT-05-PROTOCOL-DISPATCHER.md`](../../features/FEAT-05-PROTOCOL-DISPATCHER.md)
> **Binary đối soát (2021):** `D:\Games\Volam\Client-2021-Offline-Original\SO2Game.exe` & `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin`

## Danh Sách Task Theo Phase

### Phase 1: Core Protocol Foundation & Binary Serialization
- [x] [`Task-05-01.md`](./Task-05-01.md) — Khởi tạo crate `jx2-protocol`, bảng `C2sOpcode` (71 mã `0x23..=0x6f`), `S2cOpcode` và bộ kiểm tra kích thước gói tin theo `g_nProtocolSize` (`VA 0x01e98620` & `VA 0x0067b834`).
- [x] [`Task-05-02.md`](./Task-05-02.md) — Xây dựng `PacketReader`, `PacketWriter` (Unaligned Little-Endian `#pragma pack(1)`) và tiện ích chuỗi cố định/biến thiên TCVN3 $\leftrightarrow$ UTF-8 tích hợp `jx2-core::encoding`.

### Phase 2: Player, Entity & Spatial Synchronization
- [x] [`Task-05-03.md`](./Task-05-03.md) — Định nghĩa gói tin đồng bộ Player chuẩn 2021: `S2C_CurPlayerSync` (`0x22`, 14B), `S2C_PlayerNormalSync` (`0x23`, 273B với `i64 Exp`), `S2C_PlayerAttrSync` (`0x32` 6B / `0x33` 10B), `C2S_PlayerAddProperty` (`0x28`, 11B).
- [x] [`Task-05-04.md`](./Task-05-04.md) — Định nghĩa gói tin đồng bộ NPC & Di chuyển: `S2C_NpcNormalSync` (`0x24`, 300+len B), `S2C_NpcMinSync` (`0x6d`, 9B), `S2C_NpcMedSync` (`0x7e`, 21B), `S2C_NpcSecondarySync` (`0x27`, 23B), `S2C_NpcSyncWithoutPos` (`0x40`, 25B), `S2C_NpcCommandSync` (`0x26`, 23/31B), `C2S_NpcCommandSync` (`0x23`, 26B), `C2S_NpcImmedCommandSync` (`0x24`, 18B).

### Phase 3: Combat, Inventory, Trade & Social Protocols
- [x] [`Task-05-05.md`](./Task-05-05.md) — Định nghĩa gói tin Kỹ năng, Chiến đấu, PK & Vật thể mặt đất: `S2C_SkillLevelSync` (`0x3b`, 7B), `S2C_SkillExpSync` (`0x44`, 9B), `S2C_ObjAddSync` (`0x2b`, 21B), `C2S_PK` (`0x2b`), `C2S_SetQuickBar` (`0x29`).
- [x] [`Task-05-06.md`](./Task-05-06.md) — Định nghĩa gói tin Vật phẩm, Túi đồ, Cửa hàng & Giao dịch: `S2C_ItemSync` (`0x31`, 97+len B), `S2C_PlayerMoveItemSync` (`0x38`, 9B), `S2C_OpenSaleBoxSync` (`0x43`, 21B), `C2S_PlayerMoveItem` (`0x25`, 7B), `C2S_PlayerBuyCmd` (`0x27`, 7B), `C2S_Trade*` (`0x34..=0x39`).
- [x] [`Task-05-07.md`](./Task-05-07.md) — Định nghĩa gói tin Tán gẫu (Chat), Tổ đội (Team), Hội thoại NPC & Sub-opcode `Notify`: `S2C_PlayerShowChat` (`0x28`), `S2C_TeamSync` (`0x39`), `C2S_Team` (`0x2a`, 10B), `C2S_PlayerSelectResult` (`0x65`), `C2S_Notify` (`0x26`) / `C2S_NotifyBig` (`0x55`).

### Phase 4: Central Dispatcher & Network Codec Integration
- [x] [`Task-05-08.md`](./Task-05-08.md) — Xây dựng `ProtocolDispatcher` (`ServerPacket`, `ClientPacket`, `DispatchStats`) và kiểm thử tích hợp toàn trình với `jx2-net::PacketCodec`.

### Phase 5: Binary Precision Remediation
- [x] [`Task-05-09.md`](./Task-05-09.md) — Khắc phục toàn diện các sai lệch nhị phân P0, P1 trong FEAT-05 (Opcode Lengths, Struct Layouts, Bitfields & Wire Compatibility).
- [x] [`Task-05-10.md`](./Task-05-10.md) — Khắc phục 2 lỗi P0 còn lại: `C2S_PK` (`0x2B`) thiếu `param2` (14B) và nhóm `C2S_Trade*` (`0x34..=0x39`) sai kích thước wire (5/6/6/3/5/2).
- [x] [`Task-05-11.md`](./Task-05-11.md) — Align 71 `PacketLengthSpec` theo bảng `g_nProtocolSize` runtime; sửa `C2S_NpcCommandSync` (`0x23`, `-1`) sang gói động có `wLength`, hỗ trợ 18/26 byte.
- [x] [`Task-05-12.md`](./Task-05-12.md) — Đưa toàn bộ `g_nProtocolSize` (85 entry) vào validator C2S, xác thực cả 13 opcode chưa có enum; thêm test khóa bảng runtime.

### Phase 6: Pre-Game / Bishop Gateway
- [x] [`Task-05-13.md`](./Task-05-13.md) — Bishop pre-game hoàn tất: framing 4 byte, login `0x20`, role list `0x21`, create role `0x21`, enter world `0x23`, handoff game server 6666 (login `0x21` → initial sync `0x22`), example `live_login` chạy được; `KNewProtocolProcess` audit xong (server-only, không cần client code). Delete role không cần (client không cho xoá).

### Phase 7: Post-FEAT-23 Parity Remediation
- [x] [`Task-05-14-01.md`](./Task-05-14-01.md) — Add IBShop C2S builders (`C2S 0x26/0x21,0x23`, `C2S 0x55/0x00`) and rename `S2cOpcode` `0x71`/`0x74` (`Complexity: Medium`).
- [x] [`Task-05-14-02.md`](./Task-05-14-02.md) — Add `S2cIbShopSortListSync` (`S2C 0x74`) and `S2cOpenIbShopSync` (`S2C 0x32/0x24`) codecs & dispatcher wiring (`Complexity: Medium`; Depends on: `TASK-05-14-01`).
- [x] [`Task-05-14-03.md`](./Task-05-14-03.md) — Add `S2cIbShopPageSync` (`S2C 0x71`) wire codec & dispatcher wiring (`Complexity: Medium`; Depends on: `TASK-05-14-02`).
- [x] [`Task-05-15-01.md`](./Task-05-15-01.md) — Add authoritative `S2cOpenUiSync` IDs (`0x00..=0x15`) and `S2cBattleReportSync` (`S2C 0x7a`) codec (`Complexity: Medium`; Depends on: `TASK-05-14-03`; `Origin: R-03`).
- [x] [`Task-05-15-02.md`](./Task-05-15-02.md) — Preserve `S2cPlayerShowChat` raw bytes and decode `S2C 0x28` binary `str_id` / `dw_param` (`Complexity: Medium`; Depends on: `TASK-05-15-01`; `Origin: R-03`).
- [x] [`Task-05-15-03.md`](./Task-05-15-03.md) — Map remaining `S2C 0x34` unmapped tags (`0x0c, 0x0d, 0x1b, 0x2d, 0x2e`) and replace 9 synthetic `0x1_0000` attrs on `WorldEntity` (`Complexity: Medium`; Depends on: None; `Origin: R-03`).
- [x] [`Task-05-15-04.md`](./Task-05-15-04.md) — Wire local player `attr 0x18a` into `GameSession::equipped_book_view` (close `U-BK-1`) (`Complexity: Medium`; Depends on: None; `Origin: R-03`).
- [x] [`Task-05-16-01.md`](./Task-05-16-01.md) — Rename `S2cOpcode::Unverified0x70` to `AttributeSetSync` (`Complexity: Medium`; Depends on: `TASK-05-15-01`; `Origin: R-06A`).
- [x] [`Task-05-16-02.md`](./Task-05-16-02.md) — Fix `S2cItemSync` (`S2C 0x31`) field labels (`lingqi`/`max_lingqi`, `timeout_flag`, `expiration_timeout`) and update callers (`Complexity: Medium`; Depends on: `TASK-05-15-01`, `TASK-05-15-04`; `Origin: R-06A`).
- [x] [`Task-05-16-03.md`](./Task-05-16-03.md) — Type `S2cPlayerCharmSync` (`0xa4`) and `S2cSubsystemRecord` (`0x9b`), tighten `0x87`/`0xa4` length checks, and add opaque-tail parity tests (`Complexity: Medium`; Depends on: `TASK-05-15-02`, `TASK-05-15-03`, `TASK-05-16-01`; `Origin: R-06A`).
- [x] [`Task-05-17-01.md`](./Task-05-17-01.md) — Promote `S2C 0x62` `RawParsed-5` (`0x0a, 0x0e, 0x18, 0x30, 0x36`) & `BinaryNoOp-5` (`0x04, 0x13, 0x21, 0x22, 0x23`) to typed variants and migrate `GuildStore` (`Complexity: Medium`; Depends on: `TASK-05-16-01`; `Origin: R-06A`).
- [x] [`Task-05-17-02.md`](./Task-05-17-02.md) — Add typed `S2C 0x62` codecs for 15 fixed `ActiveUnhandled-23` sub-commands (`0x0d, 0x12, 0x14, 0x17, 0x1a, 0x1d, 0x20, 0x24, 0x26, 0x27, 0x29, 0x2b, 0x2c, 0x2d, 0x33`) (`Complexity: Medium`; Depends on: `TASK-05-17-01`; `Origin: R-06A`).
- [x] [`Task-05-17-03.md`](./Task-05-17-03.md) — Add boxed `S2C 0x62` codecs for 8 structured `ActiveUnhandled-23` sub-commands (`0x02, 0x03, 0x09, 0x10, 0x19, 0x1e, 0x1f, 0x25`) & 54-subcommand test suite (`Complexity: Medium`; Depends on: `TASK-05-17-02`; `Origin: R-06A`).
- [x] [`Task-05-17-04.md`](./Task-05-17-04.md) — Wire `S2C 0x62 sub 0x08` (`RelayListReady`) `list_kind 10/11` auto-pull & drain `GuildStore::pending_relay_lists` (`Complexity: Medium`; Depends on: `TASK-05-17-03`; `Origin: R-06A`).
- [x] [`Task-05-18-01.md`](./Task-05-18-01.md) — Complete `S2cOpcode` registry for remaining 53 absent slots (`0x30..=0xac`) (`Complexity: Medium`; Depends on: `TASK-05-14-03`, `TASK-05-15-01`, `TASK-05-16-03`, `TASK-05-17-04`; `Origin: R-06A`).
- [x] [`Task-05-18-02.md`](./Task-05-18-02.md) — Add `s2c_remaining.rs` codecs & dispatcher wiring for 57 untasked S2C opcodes (`0x30..=0xac` excl. `0xa6`) (`Complexity: Medium`; Depends on: `TASK-05-18-01`; `Origin: R-06A`).
- [x] [`Task-05-18-03.md`](./Task-05-18-03.md) — Add `S2C 0xa6` (`S2cMailOperation`) wire codec & `jx2-social` `S2cMailEvent` conversion seam (`Complexity: Medium`; Depends on: `TASK-05-18-02`; `Origin: R-06A`).
- [x] [`Task-05-19-01.md`](./Task-05-19-01.md) — Fix C2S `VarU32` framing (`0x66, 0x67, 0x68, 0x6a, 0x72`), rename `0x4f`/`0x72` (`PingEcho`/`FriendRelation`) & document `7` `UnusedNullSlot` slots (`Complexity: Medium`; Depends on: `TASK-05-18-03`; `Origin: R-06B`).
- [x] [`Task-05-19-02.md`](./Task-05-19-02.md) — Add typed C2S codecs (`0x47, 0x4b, 0x52, 0x5f, 0x60, 0x66, 0x67, 0x68, 0x6a` & `0x72 FriendRelation`) in `c2s_remaining.rs` & dispatcher wiring (`Complexity: Medium`; Depends on: `TASK-05-19-01`; `Origin: R-06B`).
- [x] [`Task-05-19-03.md`](./Task-05-19-03.md) — Migrate `friends.rs`, `arena.rs` & `bounty.rs` off `ClientPacket::RawUnknown` to typed C2S codecs (`Complexity: Medium`; Depends on: `TASK-05-19-02`; `Origin: R-06B`).
- [x] [`Task-05-20-01.md`](./Task-05-20-01.md) — Add `C2S 0x55` (`0x02, 0x04..=0x09`) & `C2S 0x57` (`0x00..=0x0e`) named constants and builders (`Complexity: Medium`; Depends on: `TASK-05-14-01`; `Origin: R-06B`).
- [x] [`Task-05-20-02.md`](./Task-05-20-02.md) — Rename 18 `C2sNewTongHandler::SubXX` placeholder variants to semantic names (`Complexity: Medium`; Depends on: `TASK-05-19-03`; `Origin: R-06B`).
- [x] [`Task-05-20-03.md`](./Task-05-20-03.md) — Prune duplicate `GameSession` / `GameSessionParityExt` wrappers & annotate orphaned senders (`Complexity: Medium`; Depends on: `TASK-05-19-03`; `Origin: R-06B`).
- [x] [`Task-05-21-01.md`](./Task-05-21-01.md) — Add C2S `0x26` 111-subcommand registry (`C2sNotifySubOpcode`) & named builders (`Complexity: Medium`; Depends on: `TASK-05-14-03`, `TASK-05-20-01`; `Origin: R-06B`).
- [x] [`Task-05-21-02.md`](./Task-05-21-02.md) — Migrate 11 inline `C2S 0x26` callers in `jx2-app` & `jx2-screens` to named `C2sNotify` builders (`Complexity: Medium`; Depends on: `TASK-05-21-01`; `Origin: R-06B`).
- [ ] [`Task-05-22.md`](./Task-05-22.md) — Type `S2C 0x77` (`S2cGatherItemListSync`) & add `C2S 0x26` builders (`0x24` gather query, `0x28`/`0x29`/`0x2a` per-item lock/unlock) (`Complexity: Medium`; Depends on: None; `Origin: R-19B`).
- [ ] [`Task-05-23.md`](./Task-05-23.md) — Type `S2C 0x85` (`S2cWeaponEffectSync`), `S2C 0x9A` (`S2cSubModuleSync`) & add `C2S 0x26/0x34` (`WeaponEffectActive`) (`Complexity: Medium`; Depends on: `TASK-05-22`; `Origin: R-20B`).
- [ ] [`Task-05-24.md`](./Task-05-24.md) — Type `S2C 0x61`/`0x9F`/`0xA1`, `S2C 0x32` sub-constants (`0x24`, `0x49..=0x4B`, `0x4D`) & `C2S 0x26` builders (`0x1B/0x1C`, `0x54..=0x5F`, `0x62/0x63`, `0x65`) (`Complexity: Medium`; Depends on: `TASK-05-23`; `Origin: R-21B`).


