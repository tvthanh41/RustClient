# BÁO CÁO RÀ SOÁT CHUYÊN SÂU FEAT-04 (`jx2-net`) & FEAT-05 (`jx2-protocol`)
## Đối Chiếu Nhị Phân Gốc 2021 (Ghidra 12.1.4 + ELF Relocation Audit)

> **Ngày thực hiện:** 2026-11-07
> **Phạm vi rà soát:**
> - **FEAT-04 (`crates/jx2-net`):** Tầng Giao Vận Mạng, Framing, Mã Hóa KSG, `IdentifyCode`, Handshake & Quản Lý Phiên (`NetworkSession`).
> - **FEAT-05 (`crates/jx2-protocol`):** Tầng Giao Thức Nhị Phân C2S/S2C, Bảng Opcode, Struct Gói Tin & Bộ Điều Phối (`ProtocolDispatcher`).
> - **Tài liệu Task đã đối chiếu:** [`docs/tasks/FEAT-04/`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-04/INDEX.md) (`Task-04-01` .. `Task-04-05`) và [`docs/tasks/FEAT-05/`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-05/INDEX.md) (`Task-05-01` .. `Task-05-08`).

---

## 1. Tổng Quan & Bằng Chứng Nhị Phân (Binary Evidence)

Để đảm bảo tính chính xác 100% trên đường truyền (wire compatibility) với bản 2021, toàn bộ mã nguồn của [`crates/jx2-net`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/lib.rs) và [`crates/jx2-protocol`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/lib.rs) đã được kiểm toán độc lập bằng:
1. **Ghidra 12.1.4 Decompiler (`headless_analyzer`)** trên `rainbow.dll` của Client 2021 để trích xuất mã giả C/C++ hoàn chỉnh của `KG_SecuritySocketStream`, `KG_AsyncSocketStream`, `_RecvSecurityKey`, các chế độ mã hóa (`Mode 0..3`) và `IdentifyCode`.
2. **Giải mã bảng `.rela.dyn` + `.dynsym` + `.dynstr` kết hợp `objdump` x86-64** trên `SO2GameSvrD_unpacked.bin` của GameServer 2021 để xác định chính xác từng hàm xử lý `C2S_*` trong `KProtocolProcess` và các hàm đóng gói `S2C_*` trong `KNetCommand`.

### Tham Chiếu Tệp Nhị Phân Gốc 2021

| Tệp nhị phân | Đường dẫn | Kích thước | SHA-256 / Ghi chú |
| :--- | :--- | :--- | :--- |
| **`rainbow.dll`** | `D:\Games\Volam\Client-2021-Offline-Original\rainbow.dll` | 155,648 bytes | `48243611ccf4605ce10d2d63224b6763a029eaac4b2b6460869f1d237e7f69b7` (PE32 x86, không pack, ImageBase `0x10000000`) |
| **`engine.dll`** | `D:\Games\Volam\Client-2021-Offline-Original\engine.dll` | 888,832 bytes | `c5ca07db8ca2f5d1555c78223d5279d0d6f00816a183b6423d0d1d02695f200b` (PE32 x86, không pack) |
| **`SO2GameSvrD_unpacked.bin`** | `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` | 25,399,296 bytes (`0x1839000`) | ELF64 x86-64 (`PT_LOAD[2]` tại `VA 0x00400000..0x01a1d000`, `PT_LOAD[3]` tại `VA 0x01c1c740..0x01e38000`) |

---

### Bảng Tổng Hợp Các Vấn Đề Phát Hiện

| Mã lỗi | Mức độ | Phân hệ | Tóm tắt vấn đề | Trạng thái trên Wire |
| :--- | :---: | :--- | :--- | :--- |
| **BUG-04-01** | **CRITICAL (P0)** | `FEAT-04` | Lệch khóa & đảo ngược thứ tự giữa `IdentifyKey` và `CipherKey` trong [`FramedWriter::send_packet`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/transport.rs#L192-L207) / [`FramedReader::read_packet`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/transport.rs#L97-L115) | **Hỏng 100% từ gói tin số 1** khi bật đồng thời mã hóa + `IdentifyCode` |
| **BUG-04-02** | **CRITICAL (P0)** | `FEAT-04` | Bị ngược `send_key` và `recv_key` trong [`EasyCryptAccountBegin::parse`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/handshake.rs#L225-L246) | **Hỏng 100%** khi handshake bằng `EASYCRYPT_ACCOUNT_BEGIN` |
| **BUG-04-03** | **CRITICAL (P0)** | `FEAT-04` | [`HeartbeatTracker`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/session.rs#L309) trong `NetworkSession` bị cô lập hoàn toàn khỏi luồng đọc/ghi | **Tự động đứt kết nối sau đúng 30 giây** trên mọi phiên mạng |
| **BUG-04-04** | **HIGH (P1)** | `FEAT-04` | Cấu trúc [`PingPayload`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/heartbeat.rs#L31-L68) 12 byte tự chế không có opcode byte, không khớp gói Ping thực tế (`0xE6`, 5 byte) | Server từ chối gói tin nếu gửi trực tiếp |
| **BUG-04-05** | **MEDIUM (P2)** | `FEAT-04` | Thiếu Cipher Mode 1 (RC4 `"kvkaz"` đi kèm `EASYCRYPT_ACCOUNT_BEGIN`), Mode 2, Mode 3 và Identify Mode `0..=3` | Không hỗ trợ các chế độ mã hóa phụ của `rainbow.dll` |
| **BUG-05-01** | **CRITICAL (P0)** | `FEAT-05` | [`C2sPlayerAddProperty`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/player.rs#L387-L436) (`0x28`) sai kích thước (10 byte thay vì 11 byte) và sai toàn bộ layout (1 thuộc tính thay vì mảng `5 x i16`) | **Gửi sai dữ liệu cộng điểm tiềm năng & gây đọc tràn bộ đệm trên Server** |
| **BUG-05-02** | **CRITICAL (P0)** | `FEAT-05` | [`C2sPkChange`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/combat.rs#L269-L315) (`0x2B`) cố định 5 byte trong khi Server đọc `sub_cmd` tại offset `+0x05` và tham số tới `+0x0E` (7–14 byte) | **Đọc ngoài vùng nhớ (OOB read) trên Server** |
| **BUG-05-03** | **CRITICAL (P0)** | `FEAT-05` | [`C2sSetQuickBar`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/combat.rs#L322-L375) (`0x29`) 6 byte tự chế thay vì 9 byte (`u8 opcode + u32 packed_bitfield + i32 entry_id`) | **Hỏng 100% thao tác gán phím tắt** |
| **BUG-05-04** | **CRITICAL (P0)** | `FEAT-05` | [`C2sNotify`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/social.rs#L312-L390) (`0x26`) và `C2sNotifyBig` (`0x55`) bị cài đặt thành gói độ dài động có `u16 wLength` tại `+0x01`, trong khi bản gốc là gói cố định 6 byte và 10 byte (`sub_opcode` nằm ngay tại `+0x01`) | **Hỏng 100% mọi gói `C2S_Notify` (111 sub-cmd) & `C2S_NotifyBig` (10 sub-cmd)** |
| **BUG-05-05** | **CRITICAL (P0)** | `FEAT-05` | Nhóm 6 gói giao dịch [`C2sTradePacket`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/item.rs#L220-L299) (`0x34..=0x39`) bị gộp sai vào 1 struct 6 byte đồng nhất do tra nhầm địa chỉ hàm khi chưa giải mã `.rela.dyn` | **Hỏng tính năng giao dịch người chơi (`TradeReply`, `TradePutItem`, `TradeGetItem`, `TradeStateChange`)** |
| **BUG-05-06** | **CRITICAL (P0)** | `FEAT-05` | [`C2sPlayerSelectResult`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/social.rs#L254-L309) (`0x65`) cố định 6 byte thay vì gói độ dài động (`>= 18 byte`, chọn menu tại `+0x11`, chuỗi tại `+0x12..`) | **Hỏng 100% việc bấm chọn hội thoại NPC (Talk/Say menu)** |
| **BUG-05-07** | **CRITICAL (P0)** | `FEAT-05` | [`S2cOpcode::NpcCommandSync`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/opcode.rs#L407) (`0x26`) khai báo `Fixed(23)` trong `opcode.rs`, khiến [`ProtocolDispatcher::decode_s2c`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/dispatcher.rs#L171-L185) từ chối toàn bộ gói xuất chiêu 31 byte (`cmd_kind == 3` hoặc `0x19`); đồng thời [`C2sNpcCommandSync`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/npc.rs#L440-L497) (`0x23`) thiếu 2 trường `param4`, `param5` (26 byte) khi xuất chiêu | **Rơi 100% gói xuất chiêu của NPC/Player từ Server & thiếu tham số khi Client xuất chiêu** |
| **BUG-05-08** | **HIGH (P1)** | `FEAT-05` | Thiếu byte kết thúc chuỗi `\0` trong [`S2cNpcNormalSync::encode`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/npc.rs#L261-L321) (`0x24`) và [`S2cPlayerShowChat`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/social.rs#L74-L169) (`0x28`); `S2cPlayerShowChat::decode` dùng `decode_tcvn3` thay vì `decode_tcvn3_fixed` làm dính ký tự `\0` vào cuối chuỗi chat | Lỗi giải mã chuỗi chat & lệch `wLength` 1 byte |
| **BUG-05-09** | **HIGH (P1)** | `FEAT-05` | [`C2sPlayerBuyCmd`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/item.rs#L168-L216) (`0x27`) thiếu byte thứ 7 (`count` là `u16` tại `+0x05..+0x07`); [`C2sTeam`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/social.rs#L196-L249) (`0x2A`) cắt cụt 6 byte thay vì 10 byte (thiếu `u32 param2` tại `+0x06..+0x0A`) | Sai số lượng mua vật phẩm & hỏng thao tác tổ đội cần 2 tham số |
| **BUG-05-10** | **HIGH (P1)** | `FEAT-05` | Hàng loạt khai báo `PacketLengthSpec` trong [`opcode.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/opcode.rs#L106-L187) được gán mặc định `Fixed(6)` do nghiên cứu cũ chưa đọc được `g_nProtocolSize` | Bộ kiểm tra `validate_c2s_frame` / `validate_s2c_frame` báo sai kích thước nhiều gói |
| **BUG-05-11** | **HIGH (P1)** | `FEAT-05` | Thiếu hoàn toàn nhóm gói tin **Pre-Game (Login / Bishop / Role List / Select Role / Enter World)** và hệ thống **Extended Protocol (`KNewProtocolProcess`)** đã nêu trong đặc tả [`FEAT-05-PROTOCOL-DISPATCHER.md`](file:///d:/Games/Volam/RustClient/docs/features/FEAT-05-PROTOCOL-DISPATCHER.md) | Chưa thể thực hiện luồng đăng nhập & chọn nhân vật vào game |

---

## 2. Phân Tích Chi Tiết `FEAT-04` (`crates/jx2-net`)

### 2.1. `[CRITICAL / P0]` BUG-04-01: Lệch Khóa & Đảo Ngược Thứ Tự Giữa `IdentifyKey` và `CipherKey` Khi Bật Đồng Thời Mã Hóa và `IdentifyCode`

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-net/src/transport.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/transport.rs#L97-L115) (`FramedReader::read_packet`)
  - [`crates/jx2-net/src/transport.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/transport.rs#L192-L207) (`FramedWriter::send_packet`)
  - [`docs/tasks/FEAT-04/Task-04-03.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-04/Task-04-03.md) & [`Task-04-04.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-04/Task-04-04.md)

#### Bằng chứng nhị phân trong `rainbow.dll` (Ghidra 12.1.4 Decompilation)

Trong `rainbow.dll`, cả `KG_SecuritySocketStream` (`ctor` tại `0x1000bbf0`, `Send` tại `0x1000bd10`, `Recv` tại `0x1000be80`) và `KG_AsyncSocketStream` (`Send` tại `0x1000d7a0`, `Recv` tại `0x1000dac0`) đều duy trì **2 cặp khóa (key pairs) độc lập** trên mỗi chiều truyền nhận:
1. **`uSendIdentifyKey` (`stream + 0x0c`) & `uRecvIdentifyKey` (`stream + 0x10`):** Được khởi tạo qua `FUN_1000ef70` (`0x1000ef70`), mỗi gói tin chỉ tiến đúng **1 bước** thông qua `KSG_GenIdentifyCode` (`0x10009280`) / `KSG_VerifyIdentifyCode` (`0x10009320`) với hệ số nhân `0x98920d` (`*key = *key * 0x98920d + 0x8088405`).
2. **`uSendCipherKey` (`sec_stream + 0x1c` / `async_stream + 0x4c`) & `uRecvCipherKey` (`sec_stream + 0x20` / `async_stream + 0x50`):** Dùng để mã hóa/giải mã payload theo từng word 4-byte với hệ số nhân `0x540c35` (`*key = *key * 0x540c35 + 0x8088405`).

**Mã giả Ghidra của `KG_SecuritySocketStream::Send` (`VA 0x1000bd10`):**
```c
// rainbow.dll @ 0x1000bd10 (KG_SecuritySocketStream::Send)
int __thiscall KG_SecuritySocketStream::Send(void *this, int *param_1) {
    // ...
    uVar2 = *(uint *)((int)this + 0x1c); // Lưu bản sao uSendCipherKey để rollback nếu send lỗi
    if (*(code **)((int)this + 0x24) != NULL) { // pfnEncrypt != NULL
        // Kiểm tra xem stream có bật pfnGenIdentifyCode hay không (FUN_1000f020(stream, 1))
        iVar4 = FUN_1000f020(*(int *)((int)this + 8), 1);
        if (iVar4 == 1) {
            // QUAN TRỌNG: Đồng bộ uSendCipherKey = uSendIdentifyKey TRƯỚC KHI sinh IdentifyCode!
            iVar4 = FUN_1000eff0(*(int *)((int)this + 8), (int)this + 0x1c, 0);
        }
        // 1. Mã hóa payload bằng uSendCipherKey (lúc này bằng uSendIdentifyKey trước khi bước):
        (**(code **)((int)this + 0x24))(uVar3, iVar5, (int)this + 0x1c);
    }
    // 2. Gọi底层 stream->Send (0x1000ba50): ghi u16 pack_size, và gọi KSG_GenIdentifyCode
    //    trên byte header[2], làm uSendIdentifyKey tiến 1 bước (* 0x98920d + 0x8088405)
    iVar4 = (**(code **)(**(int **)((int)this + 8) + 0x10))(param_1);
    if ((iVar4 != 1) && (*(code **)((int)this + 0x28) != NULL)) {
        // Nếu gửi thất bại: khôi phục uSendCipherKey và giải mã trả lại buffer
        *(uint *)((int)this + 0x1c) = uVar2;
        (**(code **)((int)this + 0x28))(uVar3, iVar5, &uVar2);
    }
    return iVar4;
}
```

**Mã giả Ghidra của `KG_SecuritySocketStream::Recv` (`VA 0x1000be80`):**
```c
// rainbow.dll @ 0x1000be80 (KG_SecuritySocketStream::Recv)
int __thiscall KG_SecuritySocketStream::Recv(void *this, int *param_1) {
    // 1. Lưu lại uRecvIdentifyKey TRƯỚC KHI底层 stream->Recv gọi KSG_VerifyIdentifyCode!
    iVar1 = FUN_1000eff0(*(int *)((int)this + 8), &local_1c, 0);
    // 2. Gọi底层 stream->Recv (0x1000ba90): đọc gói tin và gọi KSG_VerifyIdentifyCode(header + 2, &uRecvIdentifyKey)
    iVar1 = (**(code **)(**(int **)((int)this + 8) + 0x14))(param_1);
    if ((iVar1 == 1) && (*(code **)((int)this + 0x28) != NULL)) {
        // 3. Nếu stream có bật pfnVerifyIdentifyCode: gán uRecvCipherKey = local_1c (khóa Identify trước khi verify)
        iVar2 = FUN_1000f020(*(int *)((int)this + 8), 0);
        if (iVar2 == 1) {
            *(uint *)((int)this + 0x20) = local_1c;
        }
        // 4. Giải mã payload bằng uRecvCipherKey
        (**(code **)((int)this + 0x28))(uVar3, iVar4, (int)this + 0x20);
    }
    return iVar1;
}
```
*(Hành vi hoàn toàn tương đương cũng xuất hiện trong `KG_AsyncSocketStream::Send` tại `0x1000d7a0` và `KG_AsyncSocketStream::Recv` tại `0x1000dac0`).*

#### Hiện trạng lỗi trong [`crates/jx2-net/src/transport.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/transport.rs)

Trong code Rust hiện tại:
1. `FramedReader` và `FramedWriter` chỉ lưu **một khóa duy nhất** (`recv_key: Option<u32>` và `send_key: Option<u32>`).
2. Khi gửi ([`FramedWriter::send_packet`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/transport.rs#L192-L207)):
   - Gọi `ksg_gen_identify_code(key)` **trước** (làm `key` bị nhân với `0x98920d + 0x8088405`).
   - Sau đó mới gọi `ksg_encode_decode(&mut payload, key)` trên chính `key` đó (làm `key` bị nhân tiếp `N/4` lần với `0x540c35 + 0x8088405`).
3. Khi nhận ([`FramedReader::read_packet`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/transport.rs#L97-L115)):
   - Gọi `ksg_encode_decode(&mut body, key)` **trước** (làm `key` tiến `N/4` lần theo `0x540c35`).
   - Sau đó mới gọi `ksg_verify_identify_code(ident_byte, key)` (kiểm tra byte định danh bằng chiếc khóa đã bị biến đổi bởi payload!).

> [!CAUTION]
> **Hậu quả:**
> 1. Ngay cả khi nối `FramedWriter` của chính chúng ta vào `FramedReader` của chính chúng ta với `use_identify = true` và `key = Some(...)`, **gói tin đầu tiên sẽ lập tức báo lỗi `NetError::IdentifyVerificationFailed`** vì bên gửi tính `IdentifyCode` trước khi mã hóa payload, còn bên nhận lại kiểm tra `IdentifyCode` sau khi giải mã payload! (Hiện tại các bài test trong `crates/jx2-net` chưa phát hiện ra lỗi này vì chưa có test nào bật đồng thời cả `set_key(Some(...))` và `set_use_identify(true)`).
> 2. Khi giao tiếp với Client/Server 2021 thật:
>    - Nếu `use_identify == true`: mỗi gói tin thứ `i` phải lấy `cipher_key = identify_key` (trước khi bước), mã hóa/giải mã payload bằng `cipher_key`, và chỉ cập nhật `identify_key` đúng 1 bước qua `ksg_gen_identify_code` / `ksg_verify_identify_code`.
>    - Nếu `use_identify == false`: `cipher_key` tự tiến liên tục từ gói này sang gói khác qua `ksg_encode_decode`.

---

### 2.2. `[CRITICAL / P0]` BUG-04-02: Đảo Ngược `send_key` và `recv_key` Trong `EasyCryptAccountBegin`

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-net/src/handshake.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/handshake.rs#L225-L246) (`EasyCryptAccountBegin::parse`)
  - [`docs/tasks/FEAT-04/Task-04-04.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-04/Task-04-04.md)

#### Bằng chứng nhị phân trong `rainbow.dll` (`VA 0x1000afa0` & `0x1000bbf0`)

Hàm khởi tạo `KG_SecuritySocketStream` tại `0x1000bbf0`:
```c
// rainbow.dll @ 0x1000bbf0
void * __thiscall FUN_1000bbf0(
    void *this, int *param_1,
    uint param_2, // -> *(this + 0x1c) = uSendKey (dùng trong Send @ 0x1000bd10)
    uint param_3, // -> *(this + 0x20) = uRecvKey (dùng trong Recv @ 0x1000be80)
    uint param_4, // cipher_mode
    uint param_5  // identify_mode
)
```
Và trong `_RecvSecurityKey` tại `0x1000afa0`:
```c
// rainbow.dll @ 0x1000afa0 (_RecvSecurityKey)
switch (param_2) {
case 0: // ACCOUNT_BEGIN (42 bytes)
case 2:
case 3:
    // ...
    // param_2 (uSendKey) = decode(pcVar3 + 8)    [offset 8..17]
    // param_3 (uRecvKey) = decode(pcVar3 + 0x11) [offset 17..26]
    this_00 = FUN_1000bbf0(this_00, *param_1, uVar6, uVar1, param_2, param_3);
    break;
case 1: // EASYCRYPT_ACCOUNT_BEGIN (32 bytes)
    // ...
    // param_2 (uSendKey) = ~*(uint *)(pcVar3 + 0xc) [offset 12..16]
    // param_3 (uRecvKey) = ~*(uint *)(pcVar3 + 8)   [offset 8..12]
    this_00 = FUN_1000bbf0(this_00, *param_1,
                           ~*(uint *)(pcVar3 + 0xc),
                           ~*(uint *)(pcVar3 + 8),
                           1, param_3);
    break;
}
```

#### Hiện trạng lỗi trong [`crates/jx2-net/src/handshake.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/handshake.rs#L225-L246)
Trong `EasyCryptAccountBegin::parse`:
```rust
let client_key = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
let server_key = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
Ok(Self {
    send_key: !client_key, // SAI: offset 8 là uRecvKey (param_3), không phải uSendKey!
    recv_key: !server_key, // SAI: offset 12 mới là uSendKey (param_2)!
})
```
**Nguyên nhân gốc:** Ở lần nghiên cứu trước (khi chưa dùng Ghidra), tác giả đọc lệnh `push` x86 từ trên xuống dưới mà quên mất quy ước gọi hàm `__thiscall`/`__stdcall` đẩy tham số từ phải sang trái (`push ~[eax+8]` là `param_3 = uRecvKey`, còn `push ~[eax+0xc]` mới là `param_2 = uSendKey`).

---

### 2.3. `[CRITICAL / P0]` BUG-04-03: `HeartbeatTracker` Trong `NetworkSession` Bị Cô Lập Và Luôn Gây Timeout Ngắt Kết Nối Sau 30 Giây

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-net/src/session.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/session.rs#L228-L253) (Reader loop)
  - [`crates/jx2-net/src/session.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/session.rs#L302-L335) (Heartbeat loop)

#### Phân tích chi tiết lỗi trong [`crates/jx2-net/src/session.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/session.rs)
Tại dòng 309 của `session.rs`:
```rust
let heartbeat_handle = tokio::spawn(async move {
    let mut ticker = tokio::time::interval(config.heartbeat.ping_interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let tracker = HeartbeatTracker::new(config.heartbeat, Instant::now()); // <-- Biến cục bộ bất biến (immutable)!
    ...
    loop {
        tokio::select! {
            _ = hb_shutdown_rx.changed() => { break; }
            _ = ticker.tick() => {
                let status = tracker.check(Instant::now());
                if status == HeartbeatStatus::TimedOut {
                    ...
                    break;
                }
            }
        }
    }
});
```
1. `tracker` là biến cục bộ không `mut`, nằm riêng lẻ bên trong task `heartbeat_handle`.
2. Luồng đọc (`reader_handle`, dòng 228–253) khi nhận được gói tin từ Server **không hề gọi `tracker.record_activity(Instant::now())` hay `tracker.handle_pong(...)`**.
3. Luồng `heartbeat_handle` cũng **không bao giờ gọi `tracker.next_ping(...)`** và không giữ kênh gửi nào để phát gói Ping xuống `writer_handle`.
4. **Hậu quả:** `tracker.last_activity` bị đóng băng vĩnh viễn tại thời điểm khởi tạo phiên. Sau đúng `timeout_threshold` (mặc định **30 giây**), `tracker.check(Instant::now())` **luôn luôn trả về `HeartbeatStatus::TimedOut`**, bắn sự kiện `NetEvent::Disconnected` và tự động hủy kết nối (hoặc kích hoạt reconnect lặp vô tận mỗi 30 giây), bất chấp kết nối đang nhận hàng trăm gói tin mỗi giây! Đồng thời chỉ số `session_rtt_ms` luôn bằng `0`.

---

### 2.4. `[HIGH / P1]` BUG-04-04: Cấu Trúc `PingPayload` 12 Byte Tự Chế Không Khớp Giao Thức Ping Thực Tế

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-net/src/heartbeat.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/heartbeat.rs#L31-L68) (`PingPayload`)
  - Đối chiếu với [`crates/jx2-protocol/src/opcode.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/opcode.rs#L451) (`S2cOpcode::PingResponse = 0xE6`)

#### Phân tích chi tiết
- Trong `heartbeat.rs`, `PingPayload` được thiết kế là 12 byte: `[seq: u32 (4B), timestamp_ms: u64 (8B)]` và **không có byte Opcode ở offset `0`**.
- Trong giao thức JX2 thật (và ngay trong `jx2-protocol/src/opcode.rs`), mọi gói tin trên đường truyền sau framing đều bắt đầu bằng 1 byte Opcode (`+0x00`), và gói Ping là **5 byte** (`u8 opcode + u32 timestamp/tick`, ví dụ `0xE6` cho `PingResponse`).
- Nếu gửi `PingPayload` 12 byte không có opcode lên `SO2GameSvrD`, hàm `CheckProtocolSize` (`VA 0x0067b834`) sẽ đọc byte đầu tiên của `seq` làm mã lệnh `opcode`, dẫn tới lỗi sai kích thước hoặc sai mã lệnh và bị Server ngắt kết nối ngay lập tức.

---

### 2.5. `[MEDIUM / P2]` BUG-04-05: Thiếu Cipher Mode 1 (`RC4 "kvkaz"`), Mode 2, Mode 3 và Identify Mode `0..=3`

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-net/src/codec/crypto.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/codec/crypto.rs)
  - [`crates/jx2-net/src/handshake.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/handshake.rs)
  - [`crates/jx2-net/src/transport.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/transport.rs#L108)

#### Bằng chứng nhị phân trong `rainbow.dll`
Qua decompile các hàm `0x1000a610` (chọn Cipher Mode), `0x1000a710` (chọn Identify Mode) và `0x1000afa0` (`_RecvSecurityKey`), `rainbow.dll` hỗ trợ 4 chế độ mã hóa (`cipher_mode = 0, 1, 2, 3`) và 4 chế độ Identify (`identify_mode = 0, 1, 2, 3`):

1. **Các chế độ mã hóa (`0x1000a610`):**
   - **Mode 0 (`0x100090c0` / `0x100090f0` -> `0x10008fd0`):** Mã hóa LCG `0x540c35` + bảng hằng số `"Gold"` (`0x1001d838`) + tail byte `0x7a`. Đã được cài đặt chính xác trong [`crypto.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/codec/crypto.rs).
   - **Mode 1 (`0x10010ac0` Encrypt / `0x10010e30` Decrypt -> `0x10010c50` RC4):**
     - Được `_RecvSecurityKey` (`0x1000afa0`) sử dụng **riêng cho `EASYCRYPT_ACCOUNT_BEGIN` (`case 1`)**!
     - Thuật toán: Đảo vị trí và lấy bù bit (`~`) byte đầu tiên và byte cuối cùng của payload; tạo khóa RC4 gồm `[first_byte, last_byte, "kvkaz", sprintf("%u", *key)]`; sau đó chạy RC4 (`0x10010c50`) trên phần thân `payload[1 .. len-1]`.
     - Hiện tại `handshake.rs` có hỗ trợ đọc `EasyCryptAccountBegin`, nhưng `crypto.rs` lại chưa có Mode 1!
   - **Mode 2 (`0x10009220` / `0x10009250` -> `0x10009140`):** Tạo bản sao cục bộ của `*key`, XOR các word 4-byte và các byte lẻ cuối gói với `*key`, **không làm thay đổi `*key`** sau khi mã hóa.
   - **Mode 3 (`0x10009120` / `0x10009200` -> `0x10009140`):** XOR toàn bộ word 4-byte và byte lẻ cuối gói với giá trị `*key` ban đầu, sau đó cập nhật `*key = *key * 0x1f + 0x8088405` đúng 1 lần cho mỗi gói tin.

2. **Các chế độ `IdentifyCode` (`0x1000a710`):**
   - `mode 0`: Tắt cả chiều gửi và chiều nhận (`pfnGen = NULL, pfnVerify = NULL`).
   - `mode 1`: Chỉ bật chiều gửi (`pfnGen = 0x10009280, pfnVerify = NULL`).
   - `mode 2`: Chỉ bật chiều nhận (`pfnGen = NULL, pfnVerify = 0x10009320`).
   - `mode 3`: Bật cả 2 chiều gửi và nhận (`pfnGen = 0x10009280, pfnVerify = 0x10009320`).
   - *(Lưu ý: Thuật toán `ksg_gen_identify_code` và `ksg_verify_identify_code` trong [`identify.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/codec/identify.rs) đã được kiểm chứng toán học với `0x10009280` trong Ghidra và cho kết quả khớp 100%).*

3. **Lỗi nhỏ trong [`transport.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/transport.rs#L108):**
   - Khi `ksg_verify_identify_code` thất bại, `transport.rs` đang gán cứng `expected: 0` trong `NetError::IdentifyVerificationFailed { expected: 0, actual: ident_byte }` thay vì gọi `ksg_peek_identify_code(*key)` trước khi verify.

---

## 3. Phân Tích Chi Tiết `FEAT-05` (`crates/jx2-protocol`)

### 3.1. Nguyên Nhân Gốc Rễ Của Các Sai Sót Nghiên Cứu Trong `FEAT-05`

Qua kiểm tra cấu trúc ELF của `SO2GameSvrD_unpacked.bin`, có **2 nguyên nhân kỹ thuật** dẫn đến việc tài liệu nghiên cứu cũ (`Task-05-01` .. `Task-05-07`) suy đoán sai kích thước và cấu trúc của nhiều gói tin C2S:

1. **Bảng `g_nProtocolSize` nằm ngoài phạm vi cắt file của `SO2GameSvrD_unpacked.bin`:**
   - Trong bảng ký hiệu động `.dynsym` (entry `#947`), biến toàn cục `g_nProtocolSize` có địa chỉ `VA 0x01e98620` và kích thước `340 bytes` (`85 x i32`).
   - Tuy nhiên, phân đoạn `PT_LOAD[3]` (`.data`) trong file dump `SO2GameSvrD_unpacked.bin` bắt đầu tại file offset `0x161c740` (`VA 0x01c1c740`) và **kết thúc ở cuối file tại offset `0x1839000` (`VA 0x01e38000`)**. Do `0x01e98620 > 0x01e38000`, vùng nhớ chứa `g_nProtocolSize` đã bị cắt mất khi tạo bản dump.
   - Hơn nữa, tại hàm `CheckProtocolSize` (`VA 0x0067b834`), chỉ số tra bảng `g_nProtocolSize` thực tế là **`opcode - 0x1f`** (cho các opcode từ `0x20` đến `0x73`, tương ứng 84 mã lệnh nằm ở index `1..=84` của mảng 85 phần tử):
     ```asm
     ; SO2GameSvrD_unpacked.bin @ 0x0067b834 (_Z17CheckProtocolSizePhi)
     0x0067b863: cmp    eax, 0x1f
     0x0067b866: jle    0x67b870          ; Từ chối nếu opcode <= 0x1f
     0x0067b868: cmp    eax, 0x73
     0x0067b86b: jle    0x67b877          ; Hợp lệ nếu 0x20 <= opcode <= 0x73
     ...
     0x0067b877: mov    rax, QWORD PTR [rip+0x181c5aa] ; &g_nProtocolSize (GOT @ 0x1e97e28)
     0x0067b87d: lea    edx, [rax-0x1f]   ; index = opcode - 0x1f (1..=84)
     0x0067b880: movsxd rdx, edx
     0x0067b883: mov    eax, DWORD PTR [rax+rdx*4] ; expected_size = g_nProtocolSize[opcode - 0x1f]
     ```

2. **Chưa giải mã bảng Relocation `.rela.dyn` khi đọc `KProtocolProcess::KProtocolProcess()` (`VA 0x00663124`):**
   - Hàm khởi tạo `KProtocolProcess` (`VA 0x00663124..0x00663a70`) nạp địa chỉ của 71 hàm xử lý `C2S_*` thông qua các ô nhớ `.got` (`0x01e89000..0x01e8f000`), mà bản thân vùng `.got` này cũng nằm sau `VA 0x01e38000`.
   - Ở lần nghiên cứu trước, agent không giải mã bảng `.rela.dyn` (nằm ở file offset `0x35000..0x90000`, hoàn toàn đọc được trong file!) nên đã đoán mò địa chỉ hàm của một số opcode (`0x34..0x39`, `0x65`, v.v.) và gán bừa kích thước `Fixed(6)` cho hàng loạt gói tin.
   - Trong đợt rà soát này, toàn bộ **2,573 bản ghi `.rela.dyn`** đã được ánh xạ chính xác sang `.dynsym`/`.dynstr`, tìm ra **100% địa chỉ hàm thật sự** của cả 71 handler `C2S_*` (xem bảng đầy đủ tại Mục 3.11).

---

### 3.2. `[CRITICAL / P0]` BUG-05-01: `C2S_PlayerAddProperty` (`0x28`) Sai Kích Thước Và Sai Toàn Bộ Cấu Trúc

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-protocol/src/player.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/player.rs#L387-L436) (`C2sPlayerAddProperty`)
  - [`crates/jx2-protocol/src/opcode.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/opcode.rs#L114) (`C2sOpcode::PlayerAddProperty`)
  - [`docs/tasks/FEAT-05/Task-05-03.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-05/Task-05-03.md)

#### Bằng chứng hợp ngữ tại `VA 0x006681d8` (`_ZN16KProtocolProcess21C2S_PlayerAddPropertyEiPhi`)
```asm
; SO2GameSvrD_unpacked.bin @ 0x006681d8
0x0066820a: mov    rax, QWORD PTR [rbp-0x10] ; rax = pProtocol
0x0066820e: movzx  eax, WORD PTR [rax+0x1]   ; +0x01..+0x03: i16 str_add (Sức mạnh, prop 0)
0x00668212: cwtl
0x0066821c: mov    esi, 0x0
0x00668224: call   0x4e15de
0x00668229: mov    rax, QWORD PTR [rbp-0x10]
0x0066822d: movzx  eax, WORD PTR [rax+0x3]   ; +0x03..+0x05: i16 vit_add (Gân cốt, prop 1)
0x0066823b: mov    esi, 0x1
0x00668243: call   0x4e15de
0x00668248: mov    rax, QWORD PTR [rbp-0x10]
0x0066824c: movzx  eax, WORD PTR [rax+0x5]   ; +0x05..+0x07: i16 dex_add (Thân pháp, prop 2)
0x0066825a: mov    esi, 0x2
0x00668262: call   0x4e15de
0x00668267: mov    rax, QWORD PTR [rbp-0x10]
0x0066826b: movzx  eax, WORD PTR [rax+0x7]   ; +0x07..+0x09: i16 eng_add (Nội công, prop 3)
0x00668279: mov    esi, 0x3
0x00668281: call   0x4e15de
0x00668286: mov    rax, QWORD PTR [rbp-0x10]
0x0066828a: movzx  eax, WORD PTR [rax+0x9]   ; +0x09..+0x0b: i16 obs_add (Linh hoạt, prop 4)
0x00668298: mov    esi, 0x4
0x006682a0: call   0x4e15de
```

#### So sánh Bản Gốc vs Hiện Trạng Rust

| Offset | Bản gốc `SO2GameSvrD` (**11 bytes**) | Hiện tại trong `player.rs` (**10 bytes** — SAI) |
| :---: | :--- | :--- |
| `+0x00` | `u8 opcode = 0x28` | `u8 opcode = 0x28` |
| `+0x01..+0x03` | `i16 str_add` (Sức mạnh) | `u8 attr_kind` (`+0x01`) + byte thấp của `u16 amount` (`+0x02`) |
| `+0x03..+0x05` | `i16 vit_add` (Gân cốt) | byte cao của `u16 amount` (`+0x03`) + `reserved[0]` (`+0x04`) |
| `+0x05..+0x07` | `i16 dex_add` (Thân pháp) | `reserved[1..3]` |
| `+0x07..+0x09` | `i16 eng_add` (Nội công) | `reserved[3..5]` |
| `+0x09..+0x0B` | `i16 obs_add` (Linh hoạt) | `reserved[5]` + **Đọc tràn 1 byte ngoài buffer!** |

---

### 3.3. `[CRITICAL / P0]` BUG-05-02: `C2S_PK` (`0x2B`) Sai Kích Thước Và Sai Cấu Trúc

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-protocol/src/combat.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/combat.rs#L269-L315) (`C2sPkChange`)
  - [`crates/jx2-protocol/src/opcode.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/opcode.rs#L117) (`C2sOpcode::PkChange`)
  - [`docs/tasks/FEAT-05/Task-05-05.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-05/Task-05-05.md)

#### Bằng chứng hợp ngữ tại `VA 0x00668a2a` (`_ZN16KProtocolProcess6C2S_PKEiPhi`)
```asm
; SO2GameSvrD_unpacked.bin @ 0x00668a2a
0x00668a5c: mov    rax, QWORD PTR [rbp-0x10] ; rax = pProtocol
0x00668a60: movzx  eax, BYTE PTR [rax+0x5]   ; +0x05: u8 sub_cmd (sau 4 byte header/param tại +0x01..+0x05)
; Nếu sub_cmd == 0 (Đổi trạng thái PK):
0x00668a97: mov    rax, QWORD PTR [rbp-0x10]
0x00668a9b: movzx  eax, BYTE PTR [rax+0x6]   ; +0x06: low nibble = pk_mode (& 0xf), high nibble = pk_flag (>> 4)
; Nếu sub_cmd == 6:
0x00668afc: mov    rax, QWORD PTR [rbp-0x10]
0x00668b00: mov    edx, DWORD PTR [rax+0xa]  ; +0x0a..+0x0e: u32 param2
0x00668b03: mov    rax, QWORD PTR [rbp-0x10]
0x00668b07: mov    eax, DWORD PTR [rax+0x6]  ; +0x06..+0x0a: u32 param1 (Tổng 14 bytes!)
```

#### Hiện trạng lỗi trong [`combat.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/combat.rs#L269-L315)
`C2sPkChange` đang được cài đặt cố định **5 byte** (`+0x00` opcode, `+0x01` `pk_mode`, `+0x02..+0x05` `reserved`). Khi gửi gói 5 byte này lên Server, lệnh `movzx eax, BYTE PTR [rax+0x5]` trên Server sẽ đọc **ra ngoài phạm vi gói tin** (offset 5 là byte thứ 6)!

---

### 3.4. `[CRITICAL / P0]` BUG-05-03: `C2S_SetQuickBar` (`0x29`) Sai Kích Thước Và Sai Bitfield Layout

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-protocol/src/combat.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/combat.rs#L322-L375) (`C2sSetQuickBar`)
  - [`crates/jx2-protocol/src/opcode.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/opcode.rs#L115) (`C2sOpcode::SetQuickBar`)
  - [`docs/tasks/FEAT-05/Task-05-05.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-05/Task-05-05.md)

#### Bằng chứng hợp ngữ tại `VA 0x006682d0` (`_ZN16KProtocolProcess15C2S_SetQuickBarEiPhi`)
```asm
; SO2GameSvrD_unpacked.bin @ 0x006685cc..0x00668615
0x006685cc: mov    rax, QWORD PTR [rbp-0x30] ; rax = pProtocol
0x006685d0: mov    eax, DWORD PTR [rax+0x1]  ; +0x01..+0x05: u32 packed_slot
0x006685d3: and    eax, 0x7                  ; bits 0..2: col (0..7)
0x006685da: mov    eax, DWORD PTR [rax+0x1]
0x006685dd: and    eax, 0x18
0x006685e0: sar    eax, 0x3                  ; bits 3..4: page (0..3)
0x006685e7: mov    eax, DWORD PTR [rax+0x1]
0x006685ea: and    eax, 0xe0
0x006685ef: sar    eax, 0x5                  ; bits 5..7: entry_type (0..7, 4 = skill)
0x006685f6: mov    eax, DWORD PTR [rax+0x1]
0x006685f9: sar    eax, 0x8
0x006685fc: and    eax, 0x3f                 ; bits 8..13: sub_param (0..63)
0x00668603: mov    rax, QWORD PTR [rbp-0x30]
0x00668607: mov    eax, DWORD PTR [rax+0x5]  ; +0x05..+0x09: i32 entry_id (-1 = item trên chuột, 0 = xóa, >0 = ID)
```

#### So sánh Bản Gốc vs Hiện Trạng Rust
- **Bản gốc (`9 bytes`):**
  - `+0x00`: `u8 opcode = 0x29`
  - `+0x01..+0x05`: `u32 packed_slot` (`col | (page << 3) | (entry_type << 5) | (sub_param << 8)`)
  - `+0x05..+0x09`: `i32 entry_id`
- **Hiện tại trong `combat.rs` (`6 bytes` — SAI):** `{ opcode: u8, slot_index: u8, entry_type: u8, entry_id: u16, page: u8 }`. Hoàn toàn không tương thích với cách giải nén bitfield của `SO2GameSvrD`.

---

### 3.5. `[CRITICAL / P0]` BUG-05-04: `C2S_Notify` (`0x26`) và `C2S_NotifyBig` (`0x55`) Bị Cài Đặt Nhầm Thành Gói Có `wLength` Thay Vì Gói Cố Định 6 Byte & 10 Byte

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-protocol/src/social.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/social.rs#L312-L390) (`C2sNotify`)
  - [`crates/jx2-protocol/src/opcode.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/opcode.rs#L112) (`C2sOpcode::Notify` & `C2sOpcode::NotifyBig` tại dòng 150)
  - [`docs/tasks/FEAT-05/Task-05-07.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-05/Task-05-07.md)

#### Bằng chứng hợp ngữ tại `VA 0x006648f8` (`C2S_Notify`) & `VA 0x00663e8e` (`C2S_NotifyBig`)

Quét toàn bộ 111 nhánh `switch (sub_opcode)` (`0..=0x6e`) trong `C2S_Notify` (`VA 0x006648f8..0x0066813f`) và 10 nhánh `switch (sub_opcode)` (`0..=9`) trong `C2S_NotifyBig` (`VA 0x00663e8e..0x006648f7`) cho thấy:

1. **`C2S_Notify` (`0x26`) là gói cố định 6 byte (`Fixed(6)`):**
   - `+0x00`: `u8 opcode = 0x26`
   - `+0x01`: `u8 sub_opcode` (`movzx eax, BYTE PTR [rax+0x1]` tại `0x00664926`)
   - `+0x02..+0x06`: `u32 param` (`DWORD PTR [rax+0x2]`, hoặc 2 trường `u16` tại `+0x02` và `+0x04`, hoặc 3 trường `u8` tại `+0x02`, `+0x03`, `+0x04`). Không có bất kỳ truy cập nào vượt quá offset `+0x05`!
2. **`C2S_NotifyBig` (`0x55`) là gói cố định 10 byte (`Fixed(10)`):**
   - `+0x00`: `u8 opcode = 0x55`
   - `+0x01`: `u8 sub_opcode` (`movzx eax, BYTE PTR [rax+0x1]` tại `0x00663ec0`)
   - `+0x02..+0x06`: `u32 param1` (`DWORD PTR [rax+0x2]`, hoặc `u8 + u8 + u16` tại `+0x02, +0x03, +0x04`)
   - `+0x06..+0x0A`: `u32 param2` (`DWORD PTR [rax+0x6]`).

#### Hiện trạng lỗi trong [`social.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/social.rs#L312-L390) & [`opcode.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/opcode.rs#L112)
Trong `social.rs`, `C2sNotify` đang ghi `u16 wLength` vào offset `+0x01..+0x03` và đẩy `sub_opcode` sang offset `+0x03`! Khi Server nhận gói tin này, nó đọc byte thấp của `wLength` tại `+0x01` làm `sub_opcode`, làm hỏng 100% toàn bộ 111 tính năng con của `C2S_Notify` và 10 tính năng con của `C2S_NotifyBig`!

---

### 3.6. `[CRITICAL / P0]` BUG-05-05: Nhóm Gói Giao Dịch `C2S_Trade*` (`0x34..=0x39`) Bị Gộp Sai Vào 1 Struct 6 Byte Đồng Nhất

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-protocol/src/item.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/item.rs#L220-L299) (`C2sTradePacket`)
  - [`crates/jx2-protocol/src/opcode.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/opcode.rs#L126-L131)
  - [`docs/tasks/FEAT-05/Task-05-06.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-05/Task-05-06.md)

#### Bằng chứng hợp ngữ trong `SO2GameSvrD_unpacked.bin`
Trong [`Task-05-06.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-05/Task-05-06.md), tài liệu cũ trích dẫn sai địa chỉ `VA 0x00669cb2..0x00669f24` (thực chất là các hàm Bang hội `ApplyCreateTong`..`ReleaseMasterPower`) và kết luận nhầm rằng cả 6 gói `0x34..=0x39` đều có cùng cấu trúc 6 byte `{ opcode: u8, param: u32 (+0x01), flag: u8 (+0x05) }`.

Khi giải mã `.rela.dyn`, địa chỉ thật của 6 hàm `C2S_Trade*` và các phương thức `KPlayerTrade` tương ứng là:

| Opcode | Tên hàm & VA thật | Phương thức `KPlayerTrade` | Cấu trúc thật trên Wire (`SO2GameSvrD`) | Lỗi trong `C2sTradePacket` hiện tại |
| :---: | :--- | :--- | :--- | :--- |
| `0x34` | `C2S_TradeApplyStart` (`0x006696be`) | `KPlayerTrade::ApplyStart` (`0x005426ea`) | `+0x00`: `0x34`<br/>`+0x01..+0x05`: `u32 target_npc_id` (**5 bytes**) | Dư 1 byte `flag` ở `+0x05` |
| `0x35` | `C2S_TradeReplyStart` (`0x00669716`) | `KPlayerTrade::ReplyStart` (`0x0054245e`) | `+0x00`: `0x35`<br/>`+0x01`: **`u8 accept_flag`** (`[rax+0x1]`)<br/>`+0x02..+0x06`: **`u32 target_npc_id`** (`[rax+0x2]`) (**6 bytes**) | **Ngược thứ tự trường**: `item.rs` đặt `param: u32` ở `+0x01` và `flag: u8` ở `+0x05`! |
| `0x36` | `C2S_TradePutItem` (`0x0066976e`) | `KPlayerTrade::PutItem` (`0x00541b7e`) | `+0x00`: `0x36`<br/>`+0x01`: `u8 room`<br/>`+0x02`: `u8 src_x`<br/>`+0x03`: `u8 src_y` (+ tọa độ đích) | Sai hoàn toàn kiểu dữ liệu tọa độ ô đồ |
| `0x37` | `C2S_TradeGetItem` (`0x006697c6`) | `KPlayerTrade::GetItem` (`0x00541e4c`) | `+0x00`: `0x37`<br/>`+0x01`: `u8 x`<br/>`+0x02`: `u8 y` (**3 bytes**) | Sai kích thước (6B vs 3B) & kiểu trường |
| `0x38` | `C2S_TradeMonySync` (`0x0066981e`) | `KPlayerTrade::SetTradeMoney` (`0x00541fb8`) | `+0x00`: `0x38`<br/>`+0x01..+0x05`: `i32 money` (**5 bytes**) | Dư 1 byte `flag` ở `+0x05` |
| `0x39` | `C2S_TradeStateChange` (`0x00669876`) | `KPlayerTrade::ChangeState` (`0x0054289c`) | `+0x00`: `0x39`<br/>`+0x01`: **`u8 state` (`0=UnLock, 1=Lock, 2=Confirm`)** (`[rax+0x1]`) | **Sai vị trí byte `state`**: `item.rs` đặt `flag` ở `+0x05` trong khi Server đọc tại `+0x01`! |

---

### 3.7. `[CRITICAL / P0]` BUG-05-06: `C2S_PlayerSelectResult` (`0x65`) Là Gói Độ Dài Động (`>= 18 bytes`), Không Phải Gói Cố Định 6 Byte

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-protocol/src/social.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/social.rs#L254-L309) (`C2sPlayerSelectResult`)
  - [`crates/jx2-protocol/src/opcode.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/opcode.rs#L163) (`C2sOpcode::PlayerSelectResult`)
  - [`docs/tasks/FEAT-05/Task-05-07.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-05/Task-05-07.md)

#### Bằng chứng hợp ngữ tại `VA 0x0066bd94` (`_ZN16KProtocolProcess22C2S_PlayerSelectResultEiPhi`)
Trong [`Task-05-07.md`](file:///d:/Games/Volam/RustClient/docs/tasks/FEAT-05/Task-05-07.md), tài liệu cũ tra nhầm sang `VA 0x0066daec`. Địa chỉ thật của `C2S_PlayerSelectResult` từ bảng `.rela.dyn` là `VA 0x0066bd94`:
```asm
; SO2GameSvrD_unpacked.bin @ 0x0066bd94 (_ZN16KProtocolProcess22C2S_PlayerSelectResultEiPhi)
0x0066bdd2: mov    rax, QWORD PTR [rbp-0x10] ; rax = pProtocol
0x0066bdd6: mov    eax, DWORD PTR [rax+0x1]  ; +0x01..+0x05: u32 wLength (kiểm tra >= 0x11)
0x0066bdd9: cmp    eax, 0x10
0x0066bddc: jbe    0x66be60                  ; Bỏ qua nếu wLength <= 16
0x0066bde2: mov    rax, QWORD PTR [rbp-0x10]
0x0066bde6: mov    edx, DWORD PTR [rax+0xd]  ; +0x0d..+0x11: u32 param3
0x0066bded: mov    ecx, DWORD PTR [rax+0x9]  ; +0x09..+0x0d: u32 param2
0x0066bdf4: mov    esi, DWORD PTR [rax+0x5]  ; +0x05..+0x09: u32 param1
...
0x0066be2b: movzx  ecx, BYTE PTR [rax+0x11]  ; +0x11: u8 select_index (lựa chọn menu)
0x0066be33: lea    rsi, [rax+0x12]           ; +0x12..: chuỗi callback / dữ liệu đính kèm
```
- **Hiện trạng lỗi:** `C2sPlayerSelectResult` trong `social.rs` đang cố định **6 byte** (`+0x01` `select_index`, `+0x02..+0x06` `dialog_context`). Khi gửi lên Server, điều kiện `cmp DWORD PTR [rax+0x1], 0x10` (`wLength > 16`) hoặc `CheckProtocolSize` sẽ loại bỏ hoàn toàn gói tin này!

---

### 3.8. `[CRITICAL / P0]` BUG-05-07: Gói Xuất Chiêu 31 Byte Của `S2C_NpcCommandSync` (`0x26`) Bị `ProtocolDispatcher` Từ Chối & `C2S_NpcCommandSync` (`0x23`) Thiếu Tham Số Kỹ Năng

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-protocol/src/opcode.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/opcode.rs#L407) (`S2cOpcode::NpcCommandSync` & `C2sOpcode::NpcCommandSync` tại dòng 109)
  - [`crates/jx2-protocol/src/npc.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/npc.rs#L353-L497) (`S2cNpcCommandSync` & `C2sNpcCommandSync`)
  - [`crates/jx2-protocol/src/dispatcher.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/dispatcher.rs#L171-L185) (`ProtocolDispatcher::decode_s2c`)

#### Phân tích chi tiết
1. **Chiều S2C (`0x26` — `S2C_NpcCommandSync` tại `VA 0x0064935a`):**
   - Trong `npc.rs`, `S2cNpcCommandSync::decode` đã được viết đúng để hỗ trợ cả 2 kích thước: **23 byte** (di chuyển thường, `wLength = 0x16`) và **31 byte** (xuất chiêu khi `cmd_kind == 3` hoặc `0x19`, `wLength = 0x1e`, kèm `skill_param4` và `skill_param5`).
   - **Tuy nhiên**, trong [`opcode.rs` dòng 407](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/opcode.rs#L407), `S2cOpcode::NpcCommandSync.length_spec()` lại khai báo cứng là `PacketLengthSpec::Fixed(23)`!
   - Vì `ProtocolDispatcher::decode_s2c` gọi `validate_s2c_frame(raw)` **trước khi** gọi `S2cNpcCommandSync::decode(raw)`, **100% gói xuất chiêu 31 byte từ Server gửi về đều bị `validate_s2c_frame` chặn lại và trả về lỗi `ProtocolError::LengthMismatch { opcode: 0x26, expected: 23, actual: 31 }`!**
2. **Chiều C2S (`0x23` — `C2S_NpcCommandSync` tại `VA 0x00663bd4`):**
   - Hợp ngữ tại `VA 0x00663d06..0x00663d1b` trong `C2S_NpcCommandSync` cho thấy khi `cmd_kind == 3` (xuất chiêu), Server đọc thêm 2 trường `u32` tại **`DWORD PTR [rax+0x12]` (`+0x12..+0x16`)** và **`DWORD PTR [rax+0x16]` (`+0x16..+0x1a`, tổng 26 byte)**.
   - Hiện tại `C2sNpcCommandSync` trong `npc.rs` chỉ có 22 byte (`0x00..0x16`, trong đó `+0x12..+0x16` bị bỏ trống làm `reserved`) và thiếu hoàn toàn 4 byte ở `+0x16..+0x1a`.

---

### 3.9. `[HIGH / P1]` BUG-05-08: Thiếu Byte `\0` Kết Thúc Chuỗi Trong `S2C_NpcNormalSync` (`0x24`) & `S2C_PlayerShowChat` (`0x28`)

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-protocol/src/npc.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/npc.rs#L261-L321) (`S2cNpcNormalSync::encode`)
  - [`crates/jx2-protocol/src/social.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/social.rs#L74-L169) (`S2cPlayerShowChat::encode` & `decode`)

#### Bằng chứng hợp ngữ trong `SO2GameSvrD_unpacked.bin`
1. **`S2C_NpcNormalSync` (`0x24`, `VA 0x006496e3..0x0064a032`):**
   - Server chép tên NPC vào offset `+0x12b` (`299`), tính `total_len = strlen(szName) + 0x12c` (`300 + strlen(szName)`) và `wLength = 299 + strlen(szName)` (luôn bao gồm byte `\0` kết thúc chuỗi ở cuối gói).
   - Trong `npc.rs`, `S2cNpcNormalSync::encode` không ghi byte `\0` (`total_len = 299 + name_bytes.len()`), dẫn đến việc nếu `name` rỗng thì gói tạo ra chỉ có 299 byte và bị chính `opcode.rs` (`min_size: 300`) từ chối!
2. **`S2C_PlayerShowChat` (`0x28`, `VA 0x00652256..0x0065232f`):**
   - Server chép nội dung chat vào offset `+0x0e` (`14`), đặt `wLength = 14 + strlen(szMsg)`, và gửi đi `total_len = wLength + 1 = 15 + strlen(szMsg)` (có byte `\0` ở cuối).
   - Trong `social.rs`:
     - `S2cPlayerShowChat::encode` thiếu byte `\0` ở cuối (`total_len = 14 + msg_bytes.len()`).
     - `S2cPlayerShowChat::decode` gọi `decode_tcvn3(msg_bytes)` thay vì `decode_tcvn3_fixed(msg_bytes)`. Khi nhận gói chat thật từ Server (có byte `0x00` ở cuối), chuỗi `String` giải mã ra sẽ bị dính ký tự `'\0'` (`U+0000`) ở cuối!

---

### 3.10. `[HIGH / P1]` BUG-05-09: `C2S_PlayerBuyCmd` (`0x27`) Và `C2S_Team` (`0x2A`) Bị Cắt Cụt Trường Dữ Liệu

- **Vị trí mã nguồn bị ảnh hưởng:**
  - [`crates/jx2-protocol/src/item.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/item.rs#L168-L216) (`C2sPlayerBuyCmd`)
  - [`crates/jx2-protocol/src/social.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/social.rs#L196-L249) (`C2sTeam`)

#### Bằng chứng hợp ngữ
1. **`C2S_PlayerBuyCmd` (`0x27`, `VA 0x00668140`):**
   ```asm
   0x00668172: movzx  edx, WORD PTR [rax+0x5] ; +0x05..+0x07: u16 count (2 bytes!)
   0x00668176: movzx  ecx, BYTE PTR [rax+0x4] ; +0x04: u8 buy_index (1 byte)
   ```
   - Hiện tại `C2sPlayerBuyCmd` trong `item.rs` chỉ dài 6 byte và đọc `count` như `u8` tại `+0x05`, thiếu mất byte cao tại `+0x06`.
2. **`C2S_Team` (`0x2A`, `VA 0x00668b88`):**
   ```asm
   0x00668bbc: movzx  eax, BYTE PTR [rax+0x1]  ; +0x01: u8 sub_cmd (0..=9)
   ...
   0x00668cee: mov    edx, DWORD PTR [rax+0x6] ; +0x06..+0x0a: u32 param2
   0x00668cf4: mov    ecx, DWORD PTR [rax+0x2] ; +0x02..+0x06: u32 param1
   ```
   - Hiện tại `C2sTeam` trong `social.rs` bị cắt còn **6 byte** (chỉ có `action` tại `+0x01` và `target_id` tại `+0x02..+0x06`), mất hoàn toàn trường `param2: u32` tại `+0x06..+0x0A` (tổng **10 byte**) dùng trong các nhánh `sub_cmd == 3` và `sub_cmd == 7`.

---

### 3.11. `[HIGH / P1]` BUG-05-10: Bảng Đối Chiếu Toàn Bộ 71 Handler C2S Đã Giải Mã `.rela.dyn` & Các Lệch Kích Thước Trong `opcode.rs`

Dưới đây là bảng ánh xạ chính xác các handler C2S trong `KProtocolProcess::KProtocolProcess()` (`VA 0x00663124..0x00663a70`) sau khi giải mã `.rela.dyn` và kiểm tra từng lệnh đọc bộ nhớ `[rax + offset]` trong thân hàm:

| Opcode | Tên hàm trong `.dynsym` | VA thật | Offset đọc thực tế trong Handler | Khai báo hiện tại trong `opcode.rs` | Đánh giá |
| :---: | :--- | :---: | :--- | :---: | :--- |
| `0x21` | `C2S_PlayerLeaveGame` | `0x00663ba4` | Không đọc thêm trường phụ | `Fixed(2)` | Cần xác nhận `g_nProtocolSize[2]` |
| `0x23` | `C2S_NpcCommandSync` | `0x00663bd4` | `+0x01..+0x16` (22B), đọc thêm `+0x12..+0x1A` (**26B**) khi `cmd == 3` | `Fixed(22)` | **SAI (`BUG-05-07`)**: Cần `26B` (hoặc hỗ trợ 22B/26B) |
| `0x24` | `C2S_ObjClientSyncAdd` | `0x00663d86` | `+0x01..+0x05` (`u32 obj_id` = **5B**) | `Fixed(6)` | Lệch (thực tế đọc 5B) |
| `0x25` | `C2S_PlayerMoveItem` | `0x00663dce` | `+0x01..+0x07` (`6 x u8` = **7B**) | `Fixed(6)` | **SAI**: Đọc tới `[rax+0x6]` (**7 bytes**) |
| `0x26` | `C2S_Notify` | `0x006648f8` | `+0x01` (`u8 sub`), `+0x02..+0x06` (`u32 param` = **6B**) | `VariableU16AtOffset1` | **SAI NGHIÊM TRỌNG (`BUG-05-04`)**: Là **`Fixed(6)`** |
| `0x27` | `C2S_PlayerBuyCmd` | `0x00668140` | `+0x04` (`u8 idx`), `+0x05..+0x07` (`u16 count` = **>=7B**) | `Fixed(6)` | **SAI (`BUG-05-09`)**: Đọc tới `+0x07` |
| `0x28` | `C2S_PlayerAddProperty` | `0x006681d8` | `+0x01..+0x0B` (`5 x i16` = **11B**) | `Fixed(10)` | **SAI NGHIÊM TRỌNG (`BUG-05-01`)**: Là **11 bytes** |
| `0x29` | `C2S_SetQuickBar` | `0x006682d0` | `+0x01..+0x05` (`u32`), `+0x05..+0x09` (`i32` = **9B**) | `Fixed(6)` | **SAI NGHIÊM TRỌNG (`BUG-05-03`)**: Là **`Fixed(9)`** |
| `0x2A` | `C2S_Team` | `0x00668b88` | `+0x01` (`u8`), `+0x02..+0x06` (`u32`), `+0x06..+0x0A` (`u32` = **10B**) | `Fixed(6)` | **SAI (`BUG-05-09`)**: Là **`Fixed(10)`** |
| `0x2B` | `C2S_PK` | `0x00668a2a` | `+0x05` (`u8 sub`), `+0x06..+0x0E` (tới **14B**) | `Fixed(5)` | **SAI NGHIÊM TRỌNG (`BUG-05-02`)** |
| `0x2E` | `C2S_PlayerSellItem` | `0x00668f60` | `+0x01..+0x05` (`u32 item_id` = **5B**) | `Fixed(6)` | Thực tế đọc 5B (`+0x01..+0x05`) |
| `0x2F` | `C2S_PlayerMakeItem` | `0x00668fac` | `+0x01..+0x05` (`u32 recipe_id` = **5B**) | `Fixed(6)` | Thực tế đọc 5B |
| `0x30` | `C2S_EnhanceItem` | `0x00669054` | `+0x01` (`u8 mode` = **2B**) | `Fixed(6)` | Thực tế đọc 2B |
| `0x31` | `C2S_CleanEnhance2Room` | `0x0066923a` | `+0x01` (`u8`), `+0x02..+0x04` (`i16` = **4B**) | `Fixed(6)` | Thực tế đọc 4B |
| `0x32` | `C2S_StoneEpurate` | `0x006694ca` | `+0x01..+0x05`, `+0x05..+0x09`, `+0x09..+0x0D` (`3 x u32` = **13B**) | `Fixed(6)` | **SAI**: Đọc **13 bytes** (`3 x u32`) |
| `0x33` | `C2S_StuffEpurate` | `0x00669520` | `+0x01`, `+0x02`, `+0x03` (`3 x i8` = **4B**) | `Fixed(6)` | Thực tế đọc 4B |
| `0x34` | `C2S_TradeApplyStart` | `0x006696be` | `+0x01..+0x05` (`u32 npc_id` = **5B**) | `Fixed(6)` | Xem `BUG-05-05` |
| `0x35` | `C2S_TradeReplyStart` | `0x00669716` | `+0x01` (`u8 flag`), `+0x02..+0x06` (`u32 npc_id` = **6B**) | `Fixed(6)` | **Ngược trường (`BUG-05-05`)** |
| `0x36` | `C2S_TradePutItem` | `0x0066976e` | `+0x01` (`u8`), `+0x02` (`u8`), `+0x03` (`u8`...) | `Fixed(6)` | **Sai cấu trúc (`BUG-05-05`)** |
| `0x37` | `C2S_TradeGetItem` | `0x006697c6` | `+0x01` (`u8 x`), `+0x02` (`u8 y` = **3B**) | `Fixed(6)` | **Sai cấu trúc (`BUG-05-05`)** |
| `0x38` | `C2S_TradeMonySync` | `0x0066981e` | `+0x01..+0x05` (`i32 money` = **5B**) | `Fixed(6)` | Xem `BUG-05-05` |
| `0x39` | `C2S_TradeStateChange` | `0x00669876` | `+0x01` (`u8 state` = **2B**) | `Fixed(6)` | **Sai vị trí trường (`BUG-05-05`)** |
| `0x55` | `C2S_NotifyBig` | `0x00663e8e` | `+0x01` (`u8 sub`), `+0x02..+0x06` (`u32`), `+0x06..+0x0A` (`u32` = **10B**) | `VariableU16AtOffset1` | **SAI NGHIÊM TRỌNG (`BUG-05-04`)**: Là **`Fixed(10)`** |
| `0x65` | `C2S_PlayerSelectResult` | `0x0066bd94` | `+0x01..+0x05` (`u32 len`), `+0x05..+0x11` (`3 x u32`), `+0x11` (`u8`), `+0x12..` (**>=18B**) | `Fixed(6)` | **SAI NGHIÊM TRỌNG (`BUG-05-06`)**: Là gói động |

*(Ghi chú: Để có 100% giá trị `g_nProtocolSize[1..=84]` cho những gói có padding ở cuối, chúng ta có thể đọc trực tiếp từ hàm gửi tương ứng phía Client trong `SO2Game.exe` / `engine.dll` hoặc trích xuất vùng nhớ runtime của `SO2GameSvrD`).*

---

### 3.12. `[HIGH / P1]` BUG-05-11: Thiếu Tầng Giao Thức Pre-Game (Login / Bishop / Role List / Enter World) & `KNewProtocolProcess`

- **Đối chiếu đặc tả [`docs/features/FEAT-05-PROTOCOL-DISPATCHER.md`](file:///d:/Games/Volam/RustClient/docs/features/FEAT-05-PROTOCOL-DISPATCHER.md):**
  - Mục `SUB-05.1`, `TASK-05-01` và `TASK-05-08` trong đặc tả gốc yêu cầu giải mã toàn bộ gói tin xác thực tài khoản và chọn nhân vật (`c2s_login`, `s2c_loginresult`, `s2c_rolelist`, `c2s_createrole`, `c2s_selectrole`, `s2c_enterworld`) cùng kịch bản `examples/live_login.rs`.
  - Tuy nhiên, `KProtocolProcess` (`0x20..=0x73`) chỉ là bộ xử lý **sau khi đã vào bản đồ trong game (In-Game World)**.
  - Toàn bộ luồng gói tin Pre-Game (đăng nhập Bishop/Gateway, lấy danh sách nhân vật, chọn nhân vật, đồng bộ vào map tại `VA 0x0067b924` -> `0x006487b8`) và hệ thống giao thức mở rộng `KNewProtocolProcess` (`VA 0x0065a5d0`) hiện đang bị bỏ trống hoàn toàn trong `crates/jx2-protocol`.

---

## 4. Đánh Giá Các Cải Tiến Kiến Trúc Rust Hiện Đại (Giữ Lại vs Sửa Đổi)

Theo đúng nguyên tắc của dự án: **tương thích 100% trên đường truyền (wire-identical), nhưng hiện đại hóa kiến trúc nội bộ để đạt hiệu năng và độ an toàn bộ nhớ cao nhất**:

### 4.1. Các cải tiến hiện đại trong `jx2-net` và `jx2-protocol` ĐÃ TỐT và NÊN GIỮ LẠI:
1. **Zero-copy Cursor (`CodecReader` / `CodecWriter` trong [`codec.rs`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/codec.rs)):**
   - Thay thế kiểu ép con trỏ C++ `reinterpret_cast<PACKET*>(buf)` (dễ lỗi alignment UB và buffer overread) bằng bộ đọc/ghi kiểm tra biên chặt chẽ, tốc độ tương đương con trỏ trần nhờ compiler inlining.
2. **Tách biệt I/O bất đồng bộ (`tokio`) với kênh Backpressure có giới hạn (`mpsc::channel`):**
   - Thay thế `WSAAsyncSelect` / vòng lặp socket khóa luồng render của Kingsoft 2005 bằng kiến trúc Actor không khóa (`SessionHandle` + `NetEvent`).
3. **Bộ đệm vòng `BytesMut` trong [`PacketFramer`](file:///d:/Games/Volam/RustClient/crates/jx2-net/src/codec/framer.rs):**
   - Xử lý phân mảnh TCP (partial header, coalesced frames) an toàn, hạn chế cấp phát heap lặp lại.
4. **Bảng nhảy hàm O(1) (`[Option<S2cHandlerFn>; 256]`) trong [`ProtocolDispatcher`](file:///d:/Games/Volam/RustClient/crates/jx2-protocol/src/dispatcher.rs):**
   - Giữ đúng tốc độ tra cứu mảng O(1) của `KProtocolProcess` nhưng an toàn kiểu dữ liệu tuyệt đối với `ParsedS2cPacket`.
5. **Chuyển đổi TCVN3 sang UTF-8 nội bộ ngay tại biên giải mã gói tin:**
   - Giúp toàn bộ tầng Game Logic và UI bên trên làm việc hoàn toàn với chuỗi `&str` / `String` UTF-8 chuẩn của Rust.

### 4.2. Các phần BẮT BUỘC PHẢI SỬA để giống 100% bản gốc trên đường truyền:
- Quy tắc đồng bộ cặp khóa `IdentifyKey` và `CipherKey` cùng thứ tự `Encrypt -> GenIdentify` (khi gửi) và `SaveIdentifyKey -> VerifyIdentify -> Decrypt` (khi nhận) (`BUG-04-01`).
- Thứ tự `send_key` (offset 12) và `recv_key` (offset 8) kèm Cipher Mode 1 (`RC4 "kvkaz"`) cho `EASYCRYPT_ACCOUNT_BEGIN` (`BUG-04-02`, `BUG-04-05`).
- Kết nối `HeartbeatTracker` vào luồng nhận/gửi thực tế của `NetworkSession` và dùng đúng gói Ping 5-byte của JX2 (`BUG-04-03`, `BUG-04-04`).
- Toàn bộ kích thước, offset, bitfield và byte `\0` của các gói tin C2S/S2C (`BUG-05-01` .. `BUG-05-10`) cùng nhóm gói tin Pre-Game Login/Role (`BUG-05-11`).

---

## 5. Đề Xuất Lộ Trình Khắc Phục (Remediation Plan)

Khi bạn phê duyệt triển khai sửa lỗi ở bước tiếp theo, chúng ta nên chia thành 2 đợt ngắn gọn, có bài kiểm thử đối chứng byte-for-byte với nhị phân gốc:

### Đợt 1: Chuẩn hóa `FEAT-04` (`crates/jx2-net`)
1. **Task-04-Fix-1 (Dual-Key & Cipher/Identify Modes):**
   - Nâng cấp `FramedReader` / `FramedWriter` để lưu tách biệt `identify_key` và `cipher_key`, thực thi đúng 100% luồng của `KG_SecuritySocketStream::Send` (`0x1000bd10`) và `Recv` (`0x1000be80`).
   - Bổ sung Cipher Mode `1` (RC4 `"kvkaz"` `0x10010ac0`/`0x10010e30`), Mode `2` (`0x10009220`), Mode `3` (`0x10009120`) và Identify Mode `0..=3`.
   - Sửa thứ tự `send_key` / `recv_key` trong `EasyCryptAccountBegin::parse` (`handshake.rs`).
   - Viết bài test roundtrip kết hợp đồng thời `Encryption + IdentifyCode` cho cả 4 chế độ.
2. **Task-04-Fix-2 (Session Heartbeat & Real JX2 Ping):**
   - Kết nối `HeartbeatTracker` giữa `reader_handle`, `heartbeat_handle` và `writer_handle` trong `session.rs` để cập nhật `record_activity` khi nhận gói, gửi Ping đúng định dạng 5-byte của JX2 và đo RTT thực tế.

### Đợt 2: Chuẩn hóa `FEAT-05` (`crates/jx2-protocol`)
1. **Task-05-Fix-1 (Sửa toàn bộ Struct C2S/S2C & `opcode.rs`):**
   - Sửa `C2sPlayerAddProperty` (`0x28`, 11B), `C2sPkChange` (`0x2B`), `C2sSetQuickBar` (`0x29`, 9B), `C2sNotify` (`0x26`, Fixed 6B), `C2sNotifyBig` (`0x55`, Fixed 10B), 6 gói `C2sTrade*` (`0x34..=0x39`), `C2sPlayerSelectResult` (`0x65`, variable >=18B), `C2sPlayerBuyCmd` (`0x27`, 7B), `C2sTeam` (`0x2A`, 10B).
   - Sửa `S2cOpcode::NpcCommandSync` (`0x26`) hỗ trợ cả 23B và 31B trong `opcode.rs`/`dispatcher.rs`; bổ sung `param4`, `param5` (26B) cho `C2sNpcCommandSync` (`0x23`).
   - Bổ sung byte `\0` kết thúc chuỗi và `decode_tcvn3_fixed` cho `S2cNpcNormalSync` (`0x24`) và `S2cPlayerShowChat` (`0x28`).
2. **Task-05-Fix-2 (Bổ sung Tầng Giao Thức Pre-Game Login / Role List / Enter World):**
   - Dịch ngược chi tiết cụm hàm Login/Role (`VA 0x0067b924`, `0x006487b8` và `SO2Game.exe` / `engine.dll`) và cài đặt đầy đủ các gói tin đăng nhập, danh sách nhân vật, tạo/chọn nhân vật và vào thế giới game.


---

## 6. ĐÍNH CHÍNH SAU RÀ SOÁT (2026-11-08)

> Ghi theo quy tắc "không sửa lặng lẽ": các kết luận dưới đây đã được kiểm chứng lại và
> **khác** so với nội dung audit phía trên.

### 6.1. BUG-04-05 — Mode 1 **không phải RC4**

Mục `2.5` nêu *"Mode 1 (RC4 `kvkaz`)"* là **sai**. Decompile lại `rainbow.dll`
(`SHA-256 48243611…69b7`) ngày 2026-11-08:

- `0x10010d20` = `MD5(keybuf)` → **bù bit** → hoán vị `(0,4)(1,3)(5,9)(6,8)(10,14)(11,13)`.
- `0x10010c50` = XOR payload với pad 16 byte lặp lại (không có RC4/KSA/PRGA).
- `0x10024cf0` / `0x10024cfc` = `"%x"` (hex thường), không phải `"%u"`.
- `0x10014ca0` = MD5 (hằng `0x67452301/0xEFCDAB89/0x98BADCFE/0x10325476`).

Chi tiết thuật toán + golden vector: [`docs/tasks/FEAT-04/Task-04-06.md`](../tasks/FEAT-04/Task-04-06.md) mục 6.

### 6.2. BUG-04-02 — code Rust vốn đã đúng

Mục `2.2` kết luận `EasyCryptAccountBegin::parse` bị đảo `send_key`/`recv_key`, nhưng code tại
thời điểm rà soát đã map `offset 8 → recv`, `offset 12 → send` khớp `_RecvSecurityKey`
(`0x1000afa0`). Không có thay đổi nào được thực hiện cho mục này.

### 6.3. Sai lệch số liệu nhỏ trong bảng tóm tắt

| Bug | Audit ghi | Thực tế tại thời điểm rà soát |
| :--- | :--- | :--- |
| BUG-05-01 | "10 byte thay vì 11" | `C2sPlayerAddProperty` đã là 11 byte; lỗi thật là layout |
| BUG-05-03 | "6 byte thay vì 9" | `C2sSetQuickBar` đã 9 byte; lỗi thật là bitfield sai |
| BUG-05-09 | "`C2sTeam` 6 byte" | `C2sTeam` đã 10 byte; chỉ `C2sPlayerBuyCmd` thiếu `u16 count` |
| BUG-04-04 | "Ping 5 byte `0xE6`" | Ping C2S dùng `0x20`; `0xE6` là Pong S2C |

### 6.4. Trạng thái sau khắc phục

| Hạng mục | Trạng thái |
| :--- | :--- |
| BUG-04-01/02/03 | Đã đúng |
| BUG-04-04 | Đã chuẩn hoá ping 5 byte; fallback 12 byte đã bị loại khỏi session |
| BUG-04-05 | Đã fix Mode 1 theo binary + wire `CipherMode`/`IdentifyMode` |
| BUG-05-01..11 | Đã fix; BUG-05-11 hoàn tất gồm cả game-server login portable |
