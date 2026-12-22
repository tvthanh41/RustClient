//! Giao thức Pre-Game của **Bishop** (`KG_BishopD`) — tầng đăng nhập/chọn nhân vật.
//!
//! Được dịch ngược từ `KG_BishopD` (ELF64, `sha256=3f4eda75…8f44`) và
//! `libKG_Angel.so` (`sha256=29c78401…99a2`):
//!
//! - Client kết nối **Bishop Player port** `[Player] OpenPort=32489` (không phải 5633;
//!   5633 là kênh GameServer → Bishop).
//! - Transport của Bishop player: header **4 byte** `u32 total_len` (little-endian).
//!   - C2S: `u32 total_len | u8 identify | plaintext payload`
//!   - S2C: `u32 total_len | plaintext payload` (không identify)
//!   - Handshake ban đầu: frame 2 byte `u16 total_len` + 42 byte ACCOUNT_BEGIN.
//! - Payload **không mã hoá** trên player port; chỉ identify code ở C2S.
//! - `C2B_PLAYER_LOGIN_INFO` = opcode `0x20`, payload **219 byte** (`0xDB`):
//!   - `+0x03`: `u32` = `0x00050000` (`BISHOP_LOGIN_REQUEST_FLAG`)
//!   - `+0x07`: `char Account[32]`
//!   - `+0x27`: `char Password[32]` = **uppercase MD5(password)**
//!   - `+0x47..+0x6B`: 36 byte machine/account info (client gốc điền)
//!   - `+0x6B`: `u32 GameServerVersion` (bản 2021: `309`)
//!   - `+0x6F`: `u32 BishopVersion` (= **2**)
//!   - `+0x73..+0x97`: 36 byte machine/session info
//!   - `+0x97`: `char MachineId[16]` (ví dụ `0050-56C0-0008`)
//!   - `+0xA7..+0xDB`: machine/tail (client gốc điền)
//! - `S2C_VERIFY_RESULT` cùng opcode `0x20`, cùng kích thước 219 byte:
//!   - `+0x03`: `u32 ResultCode` (`0x50001` = login thành công)
//!   - `+0x07`: `char Account[32]`
//!
//! Các opcode role/enter (0x21 create role & role list, 0x22 delete role, 0x23 enter game)
//! sẽ được bổ sung khi hoàn tất phần role list/enter-game.

use crate::error::ProtocolError;
use md5::{Digest, Md5};

/// Port Bishop dành cho client (section `[Player]` trong `bishop.ini`).
pub const BISHOP_PLAYER_PORT: u16 = 32489;

/// Port Bishop dành cho GameServer (section `[GameServer]`).
pub const BISHOP_GAME_SERVER_PORT: u16 = 5633;

/// `C2B_PLAYER_LOGIN_INFO` / `S2C_VERIFY_RESULT`.
pub const BISHOP_OPCODE_LOGIN: u8 = 0x20;

/// `S2C` role list (Bishop → client), theo `ProcessRoleList` (`FUN_00425f0e`).
pub const BISHOP_OPCODE_ROLE_LIST: u8 = 0x21;

/// Header của role-list body: opcode + wLength + 7 byte reserved + role_count.
pub const BISHOP_ROLE_LIST_HEADER_SIZE: usize = 11;

/// Mỗi role entry trong role list là 88 byte (tên 32 byte + stats/flags).
pub const BISHOP_ROLE_ENTRY_SIZE: usize = 88;

/// Tên nhân vật nằm ở đầu role entry.
pub const BISHOP_ROLE_NAME_SIZE: usize = 32;

/// Số nhân vật tối đa mỗi account (`ROLE_PER_ACCOUNT_SUPPORT`).
pub const BISHOP_MAX_ROLES: usize = 12;

/// `C2S` create role (client → Bishop), theo `OnPlayerRequest` (`FUN_00422b26`).
pub const BISHOP_OPCODE_CREATE_ROLE: u8 = 0x21;

/// `S2C` create-role result (quan sát pcap `role_ops.pcap`).
pub const BISHOP_OPCODE_CREATE_ROLE_RESULT: u8 = 0x22;

/// Create-role body: `opcode + 3 byte params + name + NUL`; tên bắt đầu tại `+4`.
pub const BISHOP_CREATE_ROLE_HEADER_SIZE: usize = 4;

/// Kích thước body create-role result từ pcap (39 byte), result `u16` tại `+0x25`.
pub const BISHOP_CREATE_ROLE_RESULT_SIZE: usize = 39;

/// `C2S` delete role.
pub const BISHOP_OPCODE_DELETE_ROLE: u8 = 0x22;

/// Fixed body size of `C2S 0x22` delete-role request (`0x81` bytes).
/// See `docs/evidence/role-select-wire-and-3d-preview.md` Addendum §1.
pub const BISHOP_DELETE_ROLE_BODY_SIZE: usize = 129;

/// Fixed body size of `S2C 0x22` delete-role result (`0x27` bytes).
/// See `docs/evidence/role-select-wire-and-3d-preview.md` Addendum §2.
pub const BISHOP_DELETE_ROLE_RESULT_SIZE: usize = 39;

/// `C2S` enter game / select role.
pub const BISHOP_OPCODE_ENTER_GAME: u8 = 0x23;

/// Bishop `S2C 0x8a` dynamic-password 2FA challenge (`z_unpacked.exe 0x622e26 -> 0x639ca0`).
/// See docs/evidence/startup-auth-cipher-and-network-resilience.md §2.1.
pub const BISHOP_S2C_DYNAMIC_PASSWORD: u8 = 0x8a;

/// Bishop `C2S 0x5d` dynamic-password resend request (1 byte).
pub const BISHOP_C2S_DYNAMIC_PASSWORD_RESEND: u8 = 0x5d;

/// Bishop `C2S 0x5e` dynamic-password submit request (33 bytes).
pub const BISHOP_C2S_DYNAMIC_PASSWORD_SUBMIT: u8 = 0x5e;

/// Fixed wire size of `S2C 0x8a` dynamic-password challenge.
pub const BISHOP_DYNAMIC_PASSWORD_CHALLENGE_SIZE: usize = 10;

/// Fixed wire size of `C2S 0x5e` dynamic-password submit packet.
pub const BISHOP_DYNAMIC_PASSWORD_SUBMIT_SIZE: usize = 33;

/// Phiên bản giao thức Bishop mà server 2021 chấp nhận (`ReadLoginInfoFromPlayer` check `== 2`).
pub const BISHOP_PROTOCOL_VERSION: u32 = 2;

/// `GameSvrVerion` trong `settings/gs_version.ini` của bản 2021.
pub const BISHOP_DEFAULT_GAME_SERVER_VERSION: u32 = 309;

/// Tổng kích thước gói login/verify (0xDB).
pub const BISHOP_LOGIN_PACKET_SIZE: usize = 0xDB;

/// Giá trị `wLength` của gói login/verify (0xDA).
pub const BISHOP_LOGIN_BODY_LENGTH: u16 = 0xDA;

/// Kết quả đăng nhập thành công trong `S2C_VERIFY_RESULT` (client gốc gửi/nhận `0x50001`).
pub const BISHOP_LOGIN_SUCCESS: u32 = 0x50001;

/// Mã thành công cũ từ một nhánh `_SendVerifyResultToPlayer(..., 0xC8, ...)`.
pub const BISHOP_LOGIN_SUCCESS_LEGACY: u32 = 0xC8;

/// Giá trị `u32` tại `payload+0x03` mà client gốc gửi trong login request.
pub const BISHOP_LOGIN_REQUEST_FLAG: u32 = 0x0005_0000;

/// Lỗi: không xác định được version GameServer.
pub const BISHOP_LOGIN_ERR_GAME_VERSION_UNKNOWN: u32 = 0x50014;

/// Lỗi: Bishop protocol version không khớp.
pub const BISHOP_LOGIN_ERR_BISHOP_VERSION: u32 = 0x5000A;

/// Lỗi: tài khoản nằm trong black list.
pub const BISHOP_LOGIN_ERR_BLACKLIST: u32 = 0x50010;

/// Lỗi: tài khoản không tồn tại (quan sát `nobody_xyz` → `0x50002`).
pub const BISHOP_LOGIN_ERR_ACCOUNT_NOT_FOUND: u32 = 0x50002;

/// Lỗi: tài khoản đang ở trạng thái không cho login (quan sát `thanh1` → `0x50003`).
pub const BISHOP_LOGIN_ERR_ACCOUNT_STATE: u32 = 0x50003;

/// Lỗi tài khoản/mật khẩu (theo `_SendVerifyResultToPlayer(..., 0x50004, ...)`).
pub const BISHOP_LOGIN_ERR_ACCOUNT: u32 = 0x50004;

/// Header 3 byte dùng chung cho packet Bishop: `u8 opcode | u16 wLength`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BishopHeader {
    pub opcode: u8,
    pub w_length: u16,
}

impl BishopHeader {
    /// Kích thước header.
    pub const SIZE: usize = 3;

    /// Đọc header từ đầu buffer.
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() < Self::SIZE {
            return Err(ProtocolError::UnexpectedEof {
                expected: Self::SIZE,
                actual: bytes.len(),
            });
        }
        Ok(Self {
            opcode: bytes[0],
            w_length: u16::from_le_bytes([bytes[1], bytes[2]]),
        })
    }

    /// Serialize header.
    pub fn encode(&self) -> [u8; Self::SIZE] {
        let mut out = [0u8; Self::SIZE];
        out[0] = self.opcode;
        out[1..3].copy_from_slice(&self.w_length.to_le_bytes());
        out
    }

    /// Tổng kích thước gói = `wLength + 1`.
    pub const fn total_len(&self) -> usize {
        self.w_length as usize + 1
    }
}

fn fixed_field<const N: usize>(value: &str, name: &'static str) -> Result<[u8; N], ProtocolError> {
    let bytes = value.as_bytes();
    if bytes.len() > N {
        return Err(ProtocolError::InvalidField(name));
    }
    let mut out = [0u8; N];
    out[..bytes.len()].copy_from_slice(bytes);
    Ok(out)
}

/// Client gốc gửi MD5(password) dạng **hex uppercase** trong field `Password[32]`.
fn md5_upper_hex(value: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(value.as_bytes());
    format!("{:X}", hasher.finalize())
}

/// Gói `C2B_PLAYER_LOGIN_INFO` (opcode `0x20`, 219 byte).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BishopLoginRequest {
    /// Tài khoản (tối đa 32 byte, zero-padded).
    pub account: [u8; 32],
    /// `MD5(password)` dạng hex uppercase, 32 byte (`+0x27`).
    pub password: [u8; 32],
    /// Machine/session info 16 byte (`+0x97`).
    pub machine: [u8; 16],
    /// Version GameServer gửi ở `+0x6B` (mặc định 309).
    pub game_server_version: u32,
    /// Bishop protocol version tại `+0x6F` (phải là 2).
    pub bishop_version: u32,
}

impl BishopLoginRequest {
    /// Tạo gói login; `game_server_version` lấy từ `settings/gs_version.ini`.
    pub fn new(
        account: &str,
        password: &str,
        game_server_version: u32,
    ) -> Result<Self, ProtocolError> {
        let password_hash = md5_upper_hex(password);
        Ok(Self {
            account: fixed_field::<32>(account, "account")?,
            password: fixed_field::<32>(&password_hash, "password")?,
            machine: [0u8; 16],
            game_server_version,
            bishop_version: BISHOP_PROTOCOL_VERSION,
        })
    }

    /// Tạo gói login với version mặc định 2021 (`309`) và Bishop version 2.
    pub fn new_2021(account: &str, password: &str) -> Result<Self, ProtocolError> {
        Self::new(account, password, BISHOP_DEFAULT_GAME_SERVER_VERSION)
    }

    /// Serialize thành đúng 219 byte.
    pub fn encode(&self) -> [u8; BISHOP_LOGIN_PACKET_SIZE] {
        let mut buf = [0u8; BISHOP_LOGIN_PACKET_SIZE];
        buf[0] = BISHOP_OPCODE_LOGIN;
        buf[1..3].copy_from_slice(&BISHOP_LOGIN_BODY_LENGTH.to_le_bytes());
        buf[3..7].copy_from_slice(&BISHOP_LOGIN_REQUEST_FLAG.to_le_bytes());
        buf[7..39].copy_from_slice(&self.account);
        // Client gốc đặt MD5(password) uppercase tại +0x27 (ngay sau account).
        buf[0x27..0x47].copy_from_slice(&self.password);
        buf[0x6B..0x6F].copy_from_slice(&self.game_server_version.to_le_bytes());
        buf[0x6F..0x73].copy_from_slice(&self.bishop_version.to_le_bytes());
        buf[0x97..0xA7].copy_from_slice(&self.machine);
        buf
    }

    /// Đọc lại từ buffer (dùng cho test/server simulation).
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() < BISHOP_LOGIN_PACKET_SIZE {
            return Err(ProtocolError::UnexpectedEof {
                expected: BISHOP_LOGIN_PACKET_SIZE,
                actual: bytes.len(),
            });
        }
        let header = BishopHeader::decode(bytes)?;
        if header.opcode != BISHOP_OPCODE_LOGIN
            || header.w_length != BISHOP_LOGIN_BODY_LENGTH
            || header.total_len() != BISHOP_LOGIN_PACKET_SIZE
        {
            return Err(ProtocolError::LengthMismatch {
                opcode: header.opcode,
                expected: BISHOP_LOGIN_PACKET_SIZE,
                actual: header.total_len(),
            });
        }
        let mut account = [0u8; 32];
        account.copy_from_slice(&bytes[7..39]);
        let mut password = [0u8; 32];
        password.copy_from_slice(&bytes[0x27..0x47]);
        let mut machine = [0u8; 16];
        machine.copy_from_slice(&bytes[0x97..0xA7]);
        Ok(Self {
            account,
            password,
            machine,
            game_server_version: u32::from_le_bytes([
                bytes[0x6B],
                bytes[0x6C],
                bytes[0x6D],
                bytes[0x6E],
            ]),
            bishop_version: u32::from_le_bytes([
                bytes[0x6F],
                bytes[0x70],
                bytes[0x71],
                bytes[0x72],
            ]),
        })
    }
}

/// Gói `S2C_VERIFY_RESULT` (opcode `0x20`, 219 byte).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BishopVerifyResult {
    /// Mã kết quả tại `+0x03` (`0x50001` = thành công).
    pub result_code: u32,
    /// Tài khoản tại `+0x07`.
    pub account: [u8; 32],
    /// Version GameServer tại `+0x6B`.
    pub game_server_version: u32,
    /// Bishop version tại `+0x6F`.
    pub bishop_version: u32,
    /// Toàn bộ packet gốc (giữ các field chưa giải mã).
    pub raw: [u8; BISHOP_LOGIN_PACKET_SIZE],
}

impl BishopVerifyResult {
    /// Parse gói 219 byte.
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() < BISHOP_LOGIN_PACKET_SIZE {
            return Err(ProtocolError::UnexpectedEof {
                expected: BISHOP_LOGIN_PACKET_SIZE,
                actual: bytes.len(),
            });
        }
        let header = BishopHeader::decode(bytes)?;
        if header.opcode != BISHOP_OPCODE_LOGIN || header.w_length != BISHOP_LOGIN_BODY_LENGTH {
            return Err(ProtocolError::LengthMismatch {
                opcode: header.opcode,
                expected: BISHOP_LOGIN_PACKET_SIZE,
                actual: header.total_len(),
            });
        }
        let mut raw = [0u8; BISHOP_LOGIN_PACKET_SIZE];
        raw.copy_from_slice(&bytes[..BISHOP_LOGIN_PACKET_SIZE]);
        let mut account = [0u8; 32];
        account.copy_from_slice(&raw[7..39]);
        Ok(Self {
            result_code: u32::from_le_bytes([raw[3], raw[4], raw[5], raw[6]]),
            account,
            game_server_version: u32::from_le_bytes([raw[0x6B], raw[0x6C], raw[0x6D], raw[0x6E]]),
            bishop_version: u32::from_le_bytes([raw[0x6F], raw[0x70], raw[0x71], raw[0x72]]),
            raw,
        })
    }

    /// `true` nếu server trả `0x50001` (hoặc mã legacy `0xC8`).
    pub const fn is_success(&self) -> bool {
        self.result_code == BISHOP_LOGIN_SUCCESS || self.result_code == BISHOP_LOGIN_SUCCESS_LEGACY
    }

    /// Tài khoản dạng `&str` (bỏ NUL cuối), nếu là UTF-8/ASCII.
    pub fn account_str(&self) -> Option<&str> {
        let end = self.account.iter().position(|&b| b == 0).unwrap_or(32);
        std::str::from_utf8(&self.account[..end]).ok()
    }
}

/// Yêu cầu tạo nhân vật (`C2S 0x21`) — body không gồm transport header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BishopCreateRoleRequest {
    /// 3 byte params (pcap client gốc: `03 00 00` — sex/class/faction tuỳ UI).
    pub params: [u8; 3],
    /// Tên nhân vật (tối đa 31 byte + NUL).
    pub name: [u8; 32],
}

impl BishopCreateRoleRequest {
    /// Tạo request với params mặc định `[3, 0, 0]` như pcap `testabc`.
    pub fn new(name: &str) -> Result<Self, ProtocolError> {
        Self::with_params(name, [3, 0, 0])
    }

    /// Tạo request với params tuỳ chọn.
    pub fn with_params(name: &str, params: [u8; 3]) -> Result<Self, ProtocolError> {
        let bytes = name.as_bytes();
        if bytes.is_empty() || bytes.len() > 31 || bytes.contains(&0) {
            return Err(ProtocolError::InvalidField("create role name"));
        }
        let mut name_buf = [0u8; 32];
        name_buf[..bytes.len()].copy_from_slice(bytes);
        Ok(Self {
            params,
            name: name_buf,
        })
    }

    /// Serialize body: `[0x21, params(3), name, 0x00]`.
    pub fn encode_body(&self) -> Vec<u8> {
        let name_len = self
            .name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.name.len());
        let mut body = Vec::with_capacity(BISHOP_CREATE_ROLE_HEADER_SIZE + name_len + 1);
        body.push(BISHOP_OPCODE_CREATE_ROLE);
        body.extend_from_slice(&self.params);
        body.extend_from_slice(&self.name[..name_len]);
        body.push(0);
        body
    }
}

/// Kết quả tạo nhân vật (`S2C 0x22`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BishopCreateRoleResult {
    /// `1` = thành công (pcap client gốc).
    pub result: u16,
    /// Toàn bộ body 39 byte.
    pub raw: [u8; BISHOP_CREATE_ROLE_RESULT_SIZE],
}

impl BishopCreateRoleResult {
    /// Parse body create-role result.
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() < BISHOP_CREATE_ROLE_RESULT_SIZE {
            return Err(ProtocolError::UnexpectedEof {
                expected: BISHOP_CREATE_ROLE_RESULT_SIZE,
                actual: bytes.len(),
            });
        }
        if bytes[0] != BISHOP_OPCODE_CREATE_ROLE_RESULT {
            return Err(ProtocolError::InvalidField(
                "bishop create role result opcode",
            ));
        }
        let mut raw = [0u8; BISHOP_CREATE_ROLE_RESULT_SIZE];
        raw.copy_from_slice(&bytes[..BISHOP_CREATE_ROLE_RESULT_SIZE]);
        Ok(Self {
            result: u16::from_le_bytes([raw[0x25], raw[0x26]]),
            raw,
        })
    }

    /// `true` nếu server trả result = 1.
    pub const fn is_success(&self) -> bool {
        self.result == 1
    }
}

/// `C2S 0x22` delete-role request body (129 bytes, uppercase MD5 password).
/// See `docs/evidence/role-select-wire-and-3d-preview.md` Addendum §1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BishopDeleteRoleRequest {
    pub account: [u8; 32],
    pub password_md5: [u8; 64],
    pub role_name: [u8; 32],
}

impl BishopDeleteRoleRequest {
    pub fn new(account: &str, password: &str, role_name: &str) -> Result<Self, ProtocolError> {
        let account_bytes = account.as_bytes();
        if account_bytes.is_empty() || account_bytes.len() > 31 || account_bytes.contains(&0) {
            return Err(ProtocolError::InvalidField("delete role account"));
        }
        let role_bytes = role_name.as_bytes();
        if role_bytes.is_empty() || role_bytes.len() > 31 || role_bytes.contains(&0) {
            return Err(ProtocolError::InvalidField("delete role name"));
        }
        let mut account_buf = [0u8; 32];
        account_buf[..account_bytes.len()].copy_from_slice(account_bytes);

        let mut password_md5 = [0u8; 64];
        if !password.is_empty() {
            let digest = md5_upper_hex(password);
            password_md5[..digest.len()].copy_from_slice(digest.as_bytes());
        }

        let mut role_buf = [0u8; 32];
        role_buf[..role_bytes.len()].copy_from_slice(role_bytes);

        Ok(Self {
            account: account_buf,
            password_md5,
            role_name: role_buf,
        })
    }

    pub fn encode_body(&self) -> [u8; BISHOP_DELETE_ROLE_BODY_SIZE] {
        let mut body = [0u8; BISHOP_DELETE_ROLE_BODY_SIZE];
        body[0x00] = BISHOP_OPCODE_DELETE_ROLE;
        body[0x01..0x21].copy_from_slice(&self.account);
        body[0x21..0x61].copy_from_slice(&self.password_md5);
        body[0x61..0x81].copy_from_slice(&self.role_name);
        body
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() < BISHOP_DELETE_ROLE_BODY_SIZE {
            return Err(ProtocolError::UnexpectedEof {
                expected: BISHOP_DELETE_ROLE_BODY_SIZE,
                actual: bytes.len(),
            });
        }
        if bytes[0] != BISHOP_OPCODE_DELETE_ROLE {
            return Err(ProtocolError::InvalidField("bishop delete role opcode"));
        }
        let mut account = [0u8; 32];
        account.copy_from_slice(&bytes[0x01..0x21]);
        let mut password_md5 = [0u8; 64];
        password_md5.copy_from_slice(&bytes[0x21..0x61]);
        let mut role_name = [0u8; 32];
        role_name.copy_from_slice(&bytes[0x61..0x81]);
        Ok(Self {
            account,
            password_md5,
            role_name,
        })
    }
}

/// `S2C 0x22` delete-role result body (39 bytes).
/// See `docs/evidence/role-select-wire-and-3d-preview.md` Addendum §2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BishopDeleteRoleResult {
    pub succeeded: bool,
    pub error_code: u8,
}

impl BishopDeleteRoleResult {
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() < BISHOP_DELETE_ROLE_RESULT_SIZE {
            return Err(ProtocolError::UnexpectedEof {
                expected: BISHOP_DELETE_ROLE_RESULT_SIZE,
                actual: bytes.len(),
            });
        }
        if bytes[0] != BISHOP_OPCODE_DELETE_ROLE {
            return Err(ProtocolError::InvalidField(
                "bishop delete role result opcode",
            ));
        }
        Ok(Self {
            succeeded: bytes[0x25] != 0,
            error_code: bytes[0x26],
        })
    }
}

/// Yêu cầu vào game (`C2S 0x23`) — body 37 byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BishopEnterGameRequest {
    /// Tên nhân vật (32 byte, zero-padded).
    pub name: [u8; 32],
}

impl BishopEnterGameRequest {
    /// Tạo request chọn role theo tên.
    pub fn new(name: &str) -> Result<Self, ProtocolError> {
        let mut name_buf = [0u8; 32];
        let bytes = name.as_bytes();
        if bytes.len() > 32 {
            return Err(ProtocolError::InvalidField("enter game role name"));
        }
        name_buf[..bytes.len()].copy_from_slice(bytes);
        Ok(Self { name: name_buf })
    }

    /// Body: `[0x23, 0,0,0,0, 0x0D, name[32]]`.
    pub fn encode_body(&self) -> [u8; 37] {
        let mut body = [0u8; 37];
        body[0] = BISHOP_OPCODE_ENTER_GAME;
        body[4] = 0x0D;
        body[5..37].copy_from_slice(&self.name);
        body
    }
}

/// Thông tin vào game do Bishop trả về (`S2C 0x23`, body 59 byte).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BishopEnterGameInfo {
    pub role_name: [u8; 32],
    pub server_group: u32,
    pub player_index: u32,
    pub token: u32,
    pub mac: [u8; 6],
    pub game_ip: [u8; 4],
    pub game_port: u16,
    pub raw: [u8; 59],
}

impl BishopEnterGameInfo {
    /// Parse body 59 byte của `S2C 0x23`.
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() < 59 {
            return Err(ProtocolError::UnexpectedEof {
                expected: 59,
                actual: bytes.len(),
            });
        }
        if bytes[0] != BISHOP_OPCODE_ENTER_GAME {
            return Err(ProtocolError::InvalidField("bishop enter game opcode"));
        }
        let mut raw = [0u8; 59];
        raw.copy_from_slice(&bytes[..59]);
        let mut role_name = [0u8; 32];
        role_name.copy_from_slice(&raw[1..33]);
        let mut mac = [0u8; 6];
        mac.copy_from_slice(&raw[45..51]);
        let mut game_ip = [0u8; 4];
        game_ip.copy_from_slice(&raw[53..57]);
        Ok(Self {
            role_name,
            server_group: u32::from_le_bytes([raw[33], raw[34], raw[35], raw[36]]),
            player_index: u32::from_le_bytes([raw[37], raw[38], raw[39], raw[40]]),
            token: u32::from_le_bytes([raw[41], raw[42], raw[43], raw[44]]),
            mac,
            game_ip,
            game_port: u16::from_le_bytes([raw[57], raw[58]]),
            raw,
        })
    }

    /// Tên role dạng `&str`.
    pub fn role_name_str(&self) -> Option<&str> {
        let end = self.role_name.iter().position(|&b| b == 0).unwrap_or(32);
        std::str::from_utf8(&self.role_name[..end]).ok()
    }
}

/// Role flags bitmask: role is frozen (`Freeze0..2` shown; blocks enter).
/// See `docs/evidence/role-select-wire-and-3d-preview.md` §1.
pub const BISHOP_ROLE_FLAG_FROZEN: u8 = 0x01;

/// Role flags bitmask: role is pending deletion (`SelDeleteRoleTip` shown).
/// See `docs/evidence/role-select-wire-and-3d-preview.md` §1.
pub const BISHOP_ROLE_FLAG_PENDING_DELETE: u8 = 0x04;

/// Vietnamese route display names (`g_RouteNames[0..=32]`, `z_unpacked.exe 0x0096a2a8`).
/// See `docs/evidence/role-select-wire-and-3d-preview.md` §1.
pub const ROUTE_NAMES_VI: [&str; 33] = [
    "Vô môn phái",
    "Thiếu Lâm",
    "Thiếu Lâm Đao",
    "Thiếu Lâm Trượng",
    "Thiếu Lâm Quyền",
    "Đường Môn",
    "Đường Môn Châm",
    "Nga My",
    "Nga Mi Kiếm",
    "Nga Mi Đàn",
    "Cái Bang",
    "Cái Bang Quyền",
    "Cái Bang Bổng",
    "Võ Đang",
    "Võ Đang Kiếm",
    "Võ Đang Bút",
    "Dương Môn",
    "Dương Gia Thương",
    "Dương Gia Cung",
    "Ngũ Độc",
    "Ngũ Độc Tà Hiệp",
    "Ngũ Độc Cổ Sư",
    "Côn Lôn",
    "Côn Lôn",
    "Minh giáo",
    "Thánh Chiến",
    "Trận Binh",
    "Huyết Nhân",
    "Thúy Yên",
    "Vũ Tiên",
    "Linh Nữ",
    "Nhậm Hiệp",
    "Kiếm Tôn",
];

const ROUTE_TO_FACTION: [u8; 33] = [
    0, 1, 1, 1, 1, 5, 5, 3, 3, 3, 4, 4, 4, 2, 2, 2, 6, 6, 6, 7, 7, 7, 8, 8, 9, 9, 9, 9, 10, 10, 10,
    5, 8,
];

/// Returns the Vietnamese route name for `route` (`0..=32`), defaulting to `"Vô môn phái"`.
#[must_use]
pub const fn route_name(route: u8) -> &'static str {
    let idx = route as usize;
    if idx < ROUTE_NAMES_VI.len() {
        ROUTE_NAMES_VI[idx]
    } else {
        ROUTE_NAMES_VI[0]
    }
}

/// Maps a route id (`0..=32`) to its faction id (`0..=10`, `z_unpacked.exe 0x008fc978`).
#[must_use]
pub const fn route_to_faction(route: u8) -> u8 {
    let idx = route as usize;
    if idx < ROUTE_TO_FACTION.len() {
        ROUTE_TO_FACTION[idx]
    } else {
        0
    }
}

/// Một nhân vật trong `S2C` role list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BishopRoleEntry {
    /// Tên nhân vật (32 byte, zero-padded; TCVN3/ASCII).
    pub name: [u8; BISHOP_ROLE_NAME_SIZE],
    /// Toàn bộ 88 byte entry (level/stats/flags) để dùng cho bước enter game.
    pub raw: [u8; BISHOP_ROLE_ENTRY_SIZE],
}

impl BishopRoleEntry {
    /// Tên nhân vật dạng `&str` (bỏ NUL cuối), nếu là UTF-8/ASCII.
    pub fn name_str(&self) -> Option<&str> {
        let end = self
            .name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(BISHOP_ROLE_NAME_SIZE);
        std::str::from_utf8(&self.name[..end]).ok()
    }

    /// Derived sex (`1` = male for body types `0`/`1`, `2` = female for `2`/`3`), matching `RoleSex`.
    #[must_use]
    pub const fn sex(&self) -> u8 {
        match self.raw[0x20] {
            2 | 3 => 2,
            _ => 1,
        }
    }

    /// Body type (`0`=ManNormal, `1`=ManStrong, `2`=WomanSexy, `3`=WomanAmoretto) at `+0x20`.
    #[must_use]
    pub const fn body_type(&self) -> u8 {
        self.raw[0x20]
    }

    /// Character level (`u8`) at `+0x21`.
    #[must_use]
    pub const fn level(&self) -> u8 {
        self.raw[0x21]
    }

    /// Route id (`0..=32`) at `+0x22`.
    #[must_use]
    pub const fn route(&self) -> u8 {
        self.raw[0x22]
    }

    /// Raw status flags byte at `+0x23`.
    #[must_use]
    pub const fn flags(&self) -> u8 {
        self.raw[0x23]
    }

    /// Whether the role is frozen (`flags & 0x01 != 0`).
    #[must_use]
    pub const fn is_frozen(&self) -> bool {
        (self.flags() & BISHOP_ROLE_FLAG_FROZEN) != 0
    }

    /// Whether the role is pending deletion (`flags & 0x04 != 0`).
    #[must_use]
    pub const fn is_pending_delete(&self) -> bool {
        (self.flags() & BISHOP_ROLE_FLAG_PENDING_DELETE) != 0
    }

    /// Base head part row index (`u16` LE) at `+0x24..+0x26`.
    #[must_use]
    pub const fn head_res_id(&self) -> u16 {
        u16::from_le_bytes([self.raw[0x24], self.raw[0x25]])
    }

    /// Base body/armor part row index (`u16` LE) at `+0x26..+0x28`.
    #[must_use]
    pub const fn body_res_id(&self) -> u16 {
        u16::from_le_bytes([self.raw[0x26], self.raw[0x27]])
    }

    /// Base leg/pants part row index (`u16` LE) at `+0x28..+0x2A`.
    #[must_use]
    pub const fn leg_res_id(&self) -> u16 {
        u16::from_le_bytes([self.raw[0x28], self.raw[0x29]])
    }

    /// Outerwear head part row index (`u16` LE) at `+0x2A..+0x2C`.
    #[must_use]
    pub const fn coat_head_res_id(&self) -> u16 {
        u16::from_le_bytes([self.raw[0x2A], self.raw[0x2B]])
    }

    /// Outerwear body part row index (`u16` LE) at `+0x2C..+0x2E`.
    #[must_use]
    pub const fn coat_body_res_id(&self) -> u16 {
        u16::from_le_bytes([self.raw[0x2C], self.raw[0x2D]])
    }

    /// Outerwear leg part row index (`u16` LE) at `+0x2E..+0x30`.
    #[must_use]
    pub const fn coat_leg_res_id(&self) -> u16 {
        u16::from_le_bytes([self.raw[0x2E], self.raw[0x2F]])
    }

    /// Extra/weapon part row index (`u16` LE) at `+0x30..+0x32`.
    #[must_use]
    pub const fn weapon_res_id(&self) -> u16 {
        u16::from_le_bytes([self.raw[0x30], self.raw[0x31]])
    }

    /// Last login or scheduled delete UNIX timestamp (`u32` LE seconds) at `+0x54..+0x58`.
    #[must_use]
    pub const fn last_login_time(&self) -> u32 {
        u32::from_le_bytes([
            self.raw[0x54],
            self.raw[0x55],
            self.raw[0x56],
            self.raw[0x57],
        ])
    }
}

/// Gói `S2C` role list (`0x21`) — body sau transport frame 4 byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BishopRoleList {
    /// Danh sách nhân vật theo đúng thứ tự server gửi.
    pub roles: Vec<BishopRoleEntry>,
}

impl BishopRoleList {
    /// Parse body role list (không gồm 4-byte transport length).
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() < BISHOP_ROLE_LIST_HEADER_SIZE {
            return Err(ProtocolError::UnexpectedEof {
                expected: BISHOP_ROLE_LIST_HEADER_SIZE,
                actual: bytes.len(),
            });
        }
        if bytes[0] != BISHOP_OPCODE_ROLE_LIST {
            return Err(ProtocolError::InvalidField("bishop role list opcode"));
        }
        let count = bytes[0x0A] as usize;
        if count > BISHOP_MAX_ROLES {
            return Err(ProtocolError::InvalidField("bishop role count"));
        }
        let required = BISHOP_ROLE_LIST_HEADER_SIZE + count * BISHOP_ROLE_ENTRY_SIZE;
        if bytes.len() < required {
            return Err(ProtocolError::UnexpectedEof {
                expected: required,
                actual: bytes.len(),
            });
        }

        let mut roles = Vec::with_capacity(count);
        for index in 0..count {
            let start = BISHOP_ROLE_LIST_HEADER_SIZE + index * BISHOP_ROLE_ENTRY_SIZE;
            let mut raw = [0u8; BISHOP_ROLE_ENTRY_SIZE];
            raw.copy_from_slice(&bytes[start..start + BISHOP_ROLE_ENTRY_SIZE]);
            let mut name = [0u8; BISHOP_ROLE_NAME_SIZE];
            name.copy_from_slice(&raw[..BISHOP_ROLE_NAME_SIZE]);
            roles.push(BishopRoleEntry { name, raw });
        }
        Ok(Self { roles })
    }
}

/// Decoded `S2C 0x8a` Bishop dynamic-password challenge (`10` bytes).
/// See docs/evidence/startup-auth-cipher-and-network-resilience.md §2.1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BishopDynamicPasswordChallenge {
    pub show_last_error: bool,
    pub try_times_left: u8,
    pub series: String,
}

impl BishopDynamicPasswordChallenge {
    /// Decodes an exact 10-byte `S2C 0x8a` challenge payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() != BISHOP_DYNAMIC_PASSWORD_CHALLENGE_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: bytes
                    .first()
                    .copied()
                    .unwrap_or(BISHOP_S2C_DYNAMIC_PASSWORD),
                expected: BISHOP_DYNAMIC_PASSWORD_CHALLENGE_SIZE,
                actual: bytes.len(),
            });
        }
        if bytes[0] != BISHOP_S2C_DYNAMIC_PASSWORD {
            return Err(ProtocolError::InvalidField(
                "bishop dynamic password opcode",
            ));
        }
        let series_slice = &bytes[7..10];
        let end = series_slice
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(series_slice.len());
        let series = String::from_utf8_lossy(&series_slice[..end]).into_owned();
        Ok(Self {
            show_last_error: bytes[1] != 0,
            try_times_left: bytes[2],
            series,
        })
    }
}

/// Encodes `C2S 0x5e` dynamic-password submit (`33` bytes: `[0x5e, "{series}{input}" zero-padded to 32 B]`).
/// See docs/evidence/startup-auth-cipher-and-network-resilience.md §2.1.
pub fn encode_dynamic_password_submit(
    series: &str,
    input: &str,
) -> [u8; BISHOP_DYNAMIC_PASSWORD_SUBMIT_SIZE] {
    let mut buf = [0u8; BISHOP_DYNAMIC_PASSWORD_SUBMIT_SIZE];
    buf[0] = BISHOP_C2S_DYNAMIC_PASSWORD_SUBMIT;
    let combined = format!("{series}{input}");
    let raw = combined.as_bytes();
    let copy_len = raw.len().min(BISHOP_DYNAMIC_PASSWORD_SUBMIT_SIZE - 1);
    buf[1..1 + copy_len].copy_from_slice(&raw[..copy_len]);
    buf
}

/// Encodes `C2S 0x5d` dynamic-password resend (`1` byte: `[0x5d]`).
/// See docs/evidence/startup-auth-cipher-and-network-resilience.md §2.1.
pub const fn encode_dynamic_password_resend() -> [u8; 1] {
    [BISHOP_C2S_DYNAMIC_PASSWORD_RESEND]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_request_layout() {
        let req = BishopLoginRequest::new_2021("testacc", "testpass").unwrap();
        let bytes = req.encode();
        let expected_password = md5_upper_hex("testpass");
        assert_eq!(bytes.len(), BISHOP_LOGIN_PACKET_SIZE);
        assert_eq!(bytes[0], 0x20);
        assert_eq!(u16::from_le_bytes([bytes[1], bytes[2]]), 0xDA);
        assert_eq!(
            u32::from_le_bytes([bytes[3], bytes[4], bytes[5], bytes[6]]),
            BISHOP_LOGIN_REQUEST_FLAG
        );
        assert_eq!(&bytes[7..14], b"testacc");
        assert_eq!(&bytes[0x27..0x47], expected_password.as_bytes());
        assert_eq!(
            u32::from_le_bytes([bytes[0x6B], bytes[0x6C], bytes[0x6D], bytes[0x6E]]),
            309
        );
        assert_eq!(
            u32::from_le_bytes([bytes[0x6F], bytes[0x70], bytes[0x71], bytes[0x72]]),
            2
        );
        assert_eq!(BishopLoginRequest::decode(&bytes).unwrap(), req);
    }

    #[test]
    fn login_request_rejects_long_fields() {
        assert!(BishopLoginRequest::new_2021(&"a".repeat(33), "p").is_err());
        // password được hash thành 32 byte, nên plaintext dài vẫn hợp lệ.
        assert!(BishopLoginRequest::new_2021("a", &"p".repeat(100)).is_ok());
    }

    #[test]
    fn verify_result_success() {
        let mut bytes = [0u8; BISHOP_LOGIN_PACKET_SIZE];
        bytes[0] = 0x20;
        bytes[1..3].copy_from_slice(&0xDAu16.to_le_bytes());
        bytes[3..7].copy_from_slice(&BISHOP_LOGIN_SUCCESS.to_le_bytes());
        bytes[7..14].copy_from_slice(b"testacc");
        bytes[0x6B..0x6F].copy_from_slice(&309u32.to_le_bytes());
        bytes[0x6F..0x73].copy_from_slice(&2u32.to_le_bytes());
        let res = BishopVerifyResult::decode(&bytes).unwrap();
        assert!(res.is_success());
        assert_eq!(res.account_str(), Some("testacc"));
        assert_eq!(res.game_server_version, 309);
    }

    #[test]
    fn header_roundtrip() {
        let h = BishopHeader {
            opcode: 0x20,
            w_length: 0xDA,
        };
        assert_eq!(BishopHeader::decode(&h.encode()).unwrap(), h);
        assert_eq!(h.total_len(), 0xDB);
    }

    #[test]
    fn role_list_parses_pcap_fixture() {
        // Body 99 byte từ pcap `login_thanh_new.pcap` (1 role "test1234").
        let mut body = [0u8; 99];
        body[0] = 0x21;
        body[0x0A] = 1;
        body[0x0B..0x13].copy_from_slice(b"test1234");
        let list = BishopRoleList::decode(&body).unwrap();
        assert_eq!(list.roles.len(), 1);
        assert_eq!(list.roles[0].name_str(), Some("test1234"));
    }

    #[test]
    fn role_list_rejects_invalid_count() {
        let mut body = [0u8; 11];
        body[0] = 0x21;
        body[0x0A] = (BISHOP_MAX_ROLES + 1) as u8;
        assert!(BishopRoleList::decode(&body).is_err());
    }

    #[test]
    fn create_role_body_matches_pcap() {
        let req = BishopCreateRoleRequest::new("testabc").unwrap();
        let body = req.encode_body();
        assert_eq!(
            body,
            vec![0x21, 0x03, 0x00, 0x00, b't', b'e', b's', b't', b'a', b'b', b'c', 0x00]
        );
    }

    #[test]
    fn create_role_rejects_empty_and_embedded_nul() {
        assert!(matches!(
            BishopCreateRoleRequest::new(""),
            Err(ProtocolError::InvalidField(_))
        ));
        assert!(matches!(
            BishopCreateRoleRequest::new("ab\0c"),
            Err(ProtocolError::InvalidField(_))
        ));
    }

    #[test]
    fn create_role_result_parses_pcap() {
        let mut body = [0u8; BISHOP_CREATE_ROLE_RESULT_SIZE];
        body[0] = 0x22;
        body[0x25] = 1;
        let result = BishopCreateRoleResult::decode(&body).unwrap();
        assert!(result.is_success());
        assert_eq!(result.result, 1);
    }

    #[test]
    fn enter_game_request_matches_pcap() {
        let body = BishopEnterGameRequest::new("testabc")
            .unwrap()
            .encode_body();
        assert_eq!(body.len(), 37);
        assert_eq!(body[0], 0x23);
        assert_eq!(body[4], 0x0D);
        assert_eq!(&body[5..12], b"testabc");
    }

    #[test]
    fn enter_game_info_parses_pcap() {
        let mut body = [0u8; 59];
        body[0] = 0x23;
        body[1..8].copy_from_slice(b"testabc");
        body[33..37].copy_from_slice(&1u32.to_le_bytes());
        body[37..41].copy_from_slice(&8u32.to_le_bytes());
        body[41..45].copy_from_slice(&0x7D98_3643u32.to_le_bytes());
        body[45..51].copy_from_slice(&[0x00, 0x0C, 0x29, 0x35, 0xD5, 0x37]);
        body[53..57].copy_from_slice(&[192, 168, 45, 130]);
        body[57..59].copy_from_slice(&6666u16.to_le_bytes());
        let info = BishopEnterGameInfo::decode(&body).unwrap();
        assert_eq!(info.role_name_str(), Some("testabc"));
        assert_eq!(info.player_index, 8);
        assert_eq!(info.token, 0x7D98_3643);
        assert_eq!(info.game_ip, [192, 168, 45, 130]);
        assert_eq!(info.game_port, 6666);
    }

    #[test]
    fn role_entry_decodes_all_88_byte_wire_fields() {
        let mut body = vec![0u8; BISHOP_ROLE_LIST_HEADER_SIZE + BISHOP_ROLE_ENTRY_SIZE];
        body[0] = BISHOP_OPCODE_ROLE_LIST;
        body[0x0A] = 1;
        let base = BISHOP_ROLE_LIST_HEADER_SIZE;
        body[base..base + 6].copy_from_slice(b"cbtest");
        body[base + 0x20] = 2; // WomanSexy
        body[base + 0x21] = 89; // level
        body[base + 0x22] = 14; // Võ Đang Kiếm
        body[base + 0x23] = BISHOP_ROLE_FLAG_FROZEN | BISHOP_ROLE_FLAG_PENDING_DELETE;
        body[base + 0x24..base + 0x26].copy_from_slice(&101u16.to_le_bytes());
        body[base + 0x26..base + 0x28].copy_from_slice(&102u16.to_le_bytes());
        body[base + 0x28..base + 0x2A].copy_from_slice(&103u16.to_le_bytes());
        body[base + 0x2A..base + 0x2C].copy_from_slice(&201u16.to_le_bytes());
        body[base + 0x2C..base + 0x2E].copy_from_slice(&202u16.to_le_bytes());
        body[base + 0x2E..base + 0x30].copy_from_slice(&203u16.to_le_bytes());
        body[base + 0x30..base + 0x32].copy_from_slice(&301u16.to_le_bytes());
        body[base + 0x54..base + 0x58].copy_from_slice(&1_709_164_800u32.to_le_bytes());

        let list = BishopRoleList::decode(&body).unwrap();
        assert_eq!(list.roles.len(), 1);
        let entry = &list.roles[0];
        assert_eq!(entry.name_str(), Some("cbtest"));
        assert_eq!(entry.body_type(), 2);
        assert_eq!(entry.sex(), 2);
        assert_eq!(entry.level(), 89);
        assert_eq!(entry.route(), 14);
        assert_eq!(entry.flags(), 0x05);
        assert!(entry.is_frozen());
        assert!(entry.is_pending_delete());
        assert_eq!(entry.head_res_id(), 101);
        assert_eq!(entry.body_res_id(), 102);
        assert_eq!(entry.leg_res_id(), 103);
        assert_eq!(entry.coat_head_res_id(), 201);
        assert_eq!(entry.coat_body_res_id(), 202);
        assert_eq!(entry.coat_leg_res_id(), 203);
        assert_eq!(entry.weapon_res_id(), 301);
        assert_eq!(entry.last_login_time(), 1_709_164_800);
    }

    #[test]
    fn route_tables_match_legacy_evidence() {
        assert_eq!(ROUTE_NAMES_VI.len(), 33);
        assert_eq!(route_name(0), "Vô môn phái");
        assert_eq!(route_name(2), "Thiếu Lâm Đao");
        assert_eq!(route_name(14), "Võ Đang Kiếm");
        assert_eq!(route_name(31), "Nhậm Hiệp");
        assert_eq!(route_name(32), "Kiếm Tôn");
        assert_eq!(route_name(99), "Vô môn phái");

        assert_eq!(route_to_faction(0), 0);
        assert_eq!(route_to_faction(1), 1);
        assert_eq!(route_to_faction(5), 5);
        assert_eq!(route_to_faction(7), 3);
        assert_eq!(route_to_faction(10), 4);
        assert_eq!(route_to_faction(13), 2);
        assert_eq!(route_to_faction(16), 6);
        assert_eq!(route_to_faction(19), 7);
        assert_eq!(route_to_faction(22), 8);
        assert_eq!(route_to_faction(24), 9);
        assert_eq!(route_to_faction(28), 10);
        assert_eq!(route_to_faction(31), 5);
        assert_eq!(route_to_faction(32), 8);
        assert_eq!(route_to_faction(33), 0);
    }

    #[test]
    fn delete_role_request_encodes_129_byte_wire_layout_and_roundtrips() {
        let req = BishopDeleteRoleRequest::new("tester", "secret123", "ThanhLong").unwrap();
        let body = req.encode_body();
        assert_eq!(body.len(), BISHOP_DELETE_ROLE_BODY_SIZE);
        assert_eq!(body[0x00], BISHOP_OPCODE_DELETE_ROLE);
        assert_eq!(&body[0x01..0x07], b"tester");
        assert!(body[0x07..0x21].iter().all(|&b| b == 0));

        let expected_md5 = md5_upper_hex("secret123");
        assert_eq!(expected_md5.len(), 32);
        assert_eq!(&body[0x21..0x41], expected_md5.as_bytes());
        assert!(body[0x41..0x61].iter().all(|&b| b == 0));

        assert_eq!(&body[0x61..0x6A], b"ThanhLong");
        assert!(body[0x6A..0x81].iter().all(|&b| b == 0));

        assert_eq!(BishopDeleteRoleRequest::decode(&body).unwrap(), req);

        let empty_pw = BishopDeleteRoleRequest::new("tester", "", "ThanhLong").unwrap();
        let empty_body = empty_pw.encode_body();
        assert!(empty_body[0x21..0x61].iter().all(|&b| b == 0));
    }

    #[test]
    fn delete_role_request_rejects_invalid_fields() {
        assert!(BishopDeleteRoleRequest::new("", "pw", "role").is_err());
        assert!(BishopDeleteRoleRequest::new(&"a".repeat(32), "pw", "role").is_err());
        assert!(BishopDeleteRoleRequest::new("acct", "pw", "").is_err());
        assert!(BishopDeleteRoleRequest::new("acct", "pw", &"r".repeat(32)).is_err());
    }

    #[test]
    fn delete_role_result_decodes_39_byte_body() {
        let mut ok_body = [0u8; BISHOP_DELETE_ROLE_RESULT_SIZE];
        ok_body[0] = BISHOP_OPCODE_DELETE_ROLE;
        ok_body[0x25] = 1;
        ok_body[0x26] = 0;
        let ok = BishopDeleteRoleResult::decode(&ok_body).unwrap();
        assert!(ok.succeeded);
        assert_eq!(ok.error_code, 0);

        let mut locked_body = [0u8; BISHOP_DELETE_ROLE_RESULT_SIZE];
        locked_body[0] = BISHOP_OPCODE_DELETE_ROLE;
        locked_body[0x25] = 0;
        locked_body[0x26] = 2;
        let locked = BishopDeleteRoleResult::decode(&locked_body).unwrap();
        assert!(!locked.succeeded);
        assert_eq!(locked.error_code, 2);

        let mut bad_pw_body = [0u8; BISHOP_DELETE_ROLE_RESULT_SIZE];
        bad_pw_body[0] = BISHOP_OPCODE_DELETE_ROLE;
        bad_pw_body[0x25] = 0;
        bad_pw_body[0x26] = 1;
        let bad_pw = BishopDeleteRoleResult::decode(&bad_pw_body).unwrap();
        assert!(!bad_pw.succeeded);
        assert_eq!(bad_pw.error_code, 1);

        assert!(BishopDeleteRoleResult::decode(&ok_body[..38]).is_err());
        let mut wrong_op = ok_body;
        wrong_op[0] = 0x21;
        assert!(BishopDeleteRoleResult::decode(&wrong_op).is_err());
    }

    #[test]
    fn dynamic_password_challenge_decodes_10b_and_rejects_bad_framing() {
        let valid_nul = [BISHOP_S2C_DYNAMIC_PASSWORD, 1, 3, 0, 0, 0, 0, b'1', b'2', 0];
        let decoded = BishopDynamicPasswordChallenge::decode(&valid_nul).unwrap();
        assert!(decoded.show_last_error);
        assert_eq!(decoded.try_times_left, 3);
        assert_eq!(decoded.series, "12");

        let valid_full = [
            BISHOP_S2C_DYNAMIC_PASSWORD,
            0,
            0,
            0,
            0,
            0,
            0,
            b'A',
            b'B',
            b'C',
        ];
        let decoded_full = BishopDynamicPasswordChallenge::decode(&valid_full).unwrap();
        assert!(!decoded_full.show_last_error);
        assert_eq!(decoded_full.try_times_left, 0);
        assert_eq!(decoded_full.series, "ABC");

        assert_eq!(
            BishopDynamicPasswordChallenge::decode(&valid_nul[..9]),
            Err(ProtocolError::LengthMismatch {
                opcode: BISHOP_S2C_DYNAMIC_PASSWORD,
                expected: 10,
                actual: 9,
            })
        );
        let too_long = [0x8au8; 11];
        assert_eq!(
            BishopDynamicPasswordChallenge::decode(&too_long),
            Err(ProtocolError::LengthMismatch {
                opcode: BISHOP_S2C_DYNAMIC_PASSWORD,
                expected: 10,
                actual: 11,
            })
        );
        let mut wrong_op = valid_nul;
        wrong_op[0] = 0x8b;
        assert!(matches!(
            BishopDynamicPasswordChallenge::decode(&wrong_op),
            Err(ProtocolError::InvalidField(_))
        ));
    }

    #[test]
    fn dynamic_password_submit_and_resend_encode_exact_wire_bytes() {
        let pkt = encode_dynamic_password_submit("12", "3456");
        assert_eq!(pkt.len(), BISHOP_DYNAMIC_PASSWORD_SUBMIT_SIZE);
        assert_eq!(pkt[0], BISHOP_C2S_DYNAMIC_PASSWORD_SUBMIT);
        assert_eq!(&pkt[1..7], b"123456");
        assert!(pkt[7..33].iter().all(|&b| b == 0));

        let long_series = "S".repeat(20);
        let long_input = "9".repeat(25);
        let truncated = encode_dynamic_password_submit(&long_series, &long_input);
        assert_eq!(truncated[0], BISHOP_C2S_DYNAMIC_PASSWORD_SUBMIT);
        assert_eq!(&truncated[1..21], long_series.as_bytes());
        assert_eq!(&truncated[21..33], &long_input.as_bytes()[..12]);

        assert_eq!(encode_dynamic_password_resend(), [0x5d]);
    }
}
