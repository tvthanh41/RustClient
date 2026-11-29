use crate::error::ProtocolError;
use bytes::{BufMut, Bytes, BytesMut};

/// Con trỏ đọc nhị phân an toàn không cấp phát (Zero-Copy Safe Binary Reader)
///
/// Hỗ trợ đọc các trường số nguyên Little-Endian ở các offset không căn chỉnh (#pragma pack(1)),
/// mảng byte cố định, và giải mã chuỗi TCVN3 sang UTF-8.
#[derive(Debug, Clone)]
pub struct PacketReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> PacketReader<'a> {
    /// Khởi tạo `PacketReader` từ một byte slice
    #[inline]
    pub const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Số byte còn lại chưa đọc trong buffer
    #[inline]
    pub const fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    /// Kiểm tra đã đọc hết toàn bộ buffer hay chưa
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    /// Vị trí con trỏ hiện tại (offset)
    #[inline]
    pub const fn position(&self) -> usize {
        self.pos
    }

    /// Thiết lập vị trí con trỏ
    pub fn set_position(&mut self, pos: usize) -> Result<(), ProtocolError> {
        if pos > self.data.len() {
            return Err(ProtocolError::UnexpectedEof {
                expected: pos,
                actual: self.data.len(),
            });
        }
        self.pos = pos;
        Ok(())
    }

    /// Lấy phần slice còn lại từ vị trí con trỏ hiện tại
    #[inline]
    pub fn remaining_slice(&self) -> &'a [u8] {
        &self.data[self.pos..]
    }

    /// Đọc một lượng `len` bytes và tiến con trỏ
    pub fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], ProtocolError> {
        if self.remaining() < len {
            return Err(ProtocolError::UnexpectedEof {
                expected: len,
                actual: self.remaining(),
            });
        }
        let slice = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(slice)
    }

    /// Đọc 1 byte `u8`
    #[inline]
    pub fn read_u8(&mut self) -> Result<u8, ProtocolError> {
        let bytes = self.read_bytes(1)?;
        Ok(bytes[0])
    }

    /// Đọc 1 byte `i8`
    #[inline]
    pub fn read_i8(&mut self) -> Result<i8, ProtocolError> {
        let bytes = self.read_bytes(1)?;
        Ok(bytes[0] as i8)
    }

    /// Đọc số nguyên `u16` Little-Endian (không căn chỉnh)
    #[inline]
    pub fn read_u16_le(&mut self) -> Result<u16, ProtocolError> {
        let bytes = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// Đọc số nguyên `i16` Little-Endian (không căn chỉnh)
    #[inline]
    pub fn read_i16_le(&mut self) -> Result<i16, ProtocolError> {
        let bytes = self.read_bytes(2)?;
        Ok(i16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// Đọc số nguyên `u32` Little-Endian (không căn chỉnh)
    #[inline]
    pub fn read_u32_le(&mut self) -> Result<u32, ProtocolError> {
        let bytes = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Đọc số nguyên `i32` Little-Endian (không căn chỉnh)
    #[inline]
    pub fn read_i32_le(&mut self) -> Result<i32, ProtocolError> {
        let bytes = self.read_bytes(4)?;
        Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Đọc số nguyên `u64` Little-Endian (không căn chỉnh)
    #[inline]
    pub fn read_u64_le(&mut self) -> Result<u64, ProtocolError> {
        let bytes = self.read_bytes(8)?;
        Ok(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    /// Đọc số nguyên `i64` Little-Endian (không căn chỉnh)
    #[inline]
    pub fn read_i64_le(&mut self) -> Result<i64, ProtocolError> {
        let bytes = self.read_bytes(8)?;
        Ok(i64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    /// Đọc số thực `f32` Little-Endian (không căn chỉnh)
    #[inline]
    pub fn read_f32_le(&mut self) -> Result<f32, ProtocolError> {
        let bytes = self.read_bytes(4)?;
        Ok(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Đọc mảng byte có kích thước cố định `[u8; N]`
    #[inline]
    pub fn read_fixed_array<const N: usize>(&mut self) -> Result<[u8; N], ProtocolError> {
        let bytes = self.read_bytes(N)?;
        let mut arr = [0u8; N];
        arr.copy_from_slice(bytes);
        Ok(arr)
    }

    /// Đọc chuỗi cố định `char[N]` dạng TCVN3 (null-terminated), giải mã sang UTF-8.
    ///
    /// Hàm đọc đúng `len` bytes từ luồng. Nếu có byte `0x00`, chuỗi sẽ được cắt
    /// tại byte `0x00` đầu tiên; nếu không có byte `0x00` (chuỗi lấp đầy `len` bytes),
    /// toàn bộ `len` bytes sẽ được giải mã an toàn mà không đọc tràn sang trường kế tiếp.
    pub fn read_fixed_tcvn3_str(&mut self, len: usize) -> Result<String, ProtocolError> {
        let bytes = self.read_bytes(len)?;
        let valid_bytes = match bytes.iter().position(|&b| b == 0) {
            Some(idx) => &bytes[..idx],
            None => bytes,
        };
        Ok(jx2_data::tcvn3_to_utf8(valid_bytes))
    }

    /// Đọc chuỗi biến thiên `len` bytes dạng TCVN3, giải mã sang UTF-8.
    pub fn read_variable_tcvn3_str(&mut self, len: usize) -> Result<String, ProtocolError> {
        self.read_fixed_tcvn3_str(len)
    }

    /// Đọc toàn bộ các byte còn lại trong packet dưới dạng chuỗi TCVN3.
    pub fn read_remaining_tcvn3_str(&mut self) -> Result<String, ProtocolError> {
        let rem = self.remaining();
        self.read_fixed_tcvn3_str(rem)
    }

    /// Đọc cặp tọa độ `(i32, i32)` Little-Endian
    #[inline]
    pub fn read_pos_i32(&mut self) -> Result<(i32, i32), ProtocolError> {
        let x = self.read_i32_le()?;
        let y = self.read_i32_le()?;
        Ok((x, y))
    }

    /// Đọc cặp tọa độ `(u16, u16)` Little-Endian
    #[inline]
    pub fn read_pos_u16(&mut self) -> Result<(u16, u16), ProtocolError> {
        let x = self.read_u16_le()?;
        let y = self.read_u16_le()?;
        Ok((x, y))
    }
}

/// Con trỏ ghi nhị phân an toàn (Safe Binary Packet Writer)
///
/// Hỗ trợ đóng gói các trường số nguyên Little-Endian (#pragma pack(1)),
/// chuỗi cố định/biến thiên TCVN3 và tự động cập nhật trường `wLength` của Kingsoft 2021.
#[derive(Debug, Default, Clone)]
pub struct PacketWriter {
    buf: BytesMut,
}

impl PacketWriter {
    /// Khởi tạo `PacketWriter` rỗng
    #[inline]
    pub fn new() -> Self {
        Self {
            buf: BytesMut::new(),
        }
    }

    /// Khởi tạo `PacketWriter` với dung lượng dự trữ ban đầu
    #[inline]
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            buf: BytesMut::with_capacity(cap),
        }
    }

    /// Chiều dài buffer hiện tại tính theo bytes
    #[inline]
    pub fn len(&self) -> usize {
        self.buf.len()
    }

    /// Kiểm tra buffer có rỗng hay không
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Lấy tham chiếu slice dữ liệu đã ghi
    #[inline]
    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    /// Ghi 1 byte `u8`
    #[inline]
    pub fn write_u8(&mut self, val: u8) {
        self.buf.put_u8(val);
    }

    /// Ghi 1 byte `i8`
    #[inline]
    pub fn write_i8(&mut self, val: i8) {
        self.buf.put_i8(val);
    }

    /// Ghi số nguyên `u16` Little-Endian
    #[inline]
    pub fn write_u16_le(&mut self, val: u16) {
        self.buf.put_u16_le(val);
    }

    /// Ghi số nguyên `i16` Little-Endian
    #[inline]
    pub fn write_i16_le(&mut self, val: i16) {
        self.buf.put_i16_le(val);
    }

    /// Ghi số nguyên `u32` Little-Endian
    #[inline]
    pub fn write_u32_le(&mut self, val: u32) {
        self.buf.put_u32_le(val);
    }

    /// Ghi số nguyên `i32` Little-Endian
    #[inline]
    pub fn write_i32_le(&mut self, val: i32) {
        self.buf.put_i32_le(val);
    }

    /// Ghi số nguyên `u64` Little-Endian
    #[inline]
    pub fn write_u64_le(&mut self, val: u64) {
        self.buf.put_u64_le(val);
    }

    /// Ghi số nguyên `i64` Little-Endian
    #[inline]
    pub fn write_i64_le(&mut self, val: i64) {
        self.buf.put_i64_le(val);
    }

    /// Ghi số thực `f32` Little-Endian
    #[inline]
    pub fn write_f32_le(&mut self, val: f32) {
        self.buf.put_f32_le(val);
    }

    /// Ghi mảng byte thô
    #[inline]
    pub fn write_bytes(&mut self, slice: &[u8]) {
        self.buf.put_slice(slice);
    }

    /// Ghi mảng byte cố định `[u8; N]`
    #[inline]
    pub fn write_fixed_array<const N: usize>(&mut self, arr: [u8; N]) {
        self.buf.put_slice(&arr);
    }

    /// Ghi cặp tọa độ `(i32, i32)` Little-Endian
    #[inline]
    pub fn write_pos_i32(&mut self, x: i32, y: i32) {
        self.write_i32_le(x);
        self.write_i32_le(y);
    }

    /// Ghi cặp tọa độ `(u16, u16)` Little-Endian
    #[inline]
    pub fn write_pos_u16(&mut self, x: u16, y: u16) {
        self.write_u16_le(x);
        self.write_u16_le(y);
    }

    /// Ghi chuỗi tiếng Việt cố định `char[field_len]` sang bảng mã TCVN3.
    ///
    /// Quy tắc đóng gói an toàn:
    /// 1. Chuỗi UTF-8 được mã hóa sang TCVN3.
    /// 2. Luôn chừa ít nhất 1 byte `0x00` kết thúc chuỗi ở cuối mảng (tối đa `field_len - 1` bytes ký tự).
    /// 3. Phần dư còn lại của trường luôn được điền toàn bộ byte `0x00` (Zero-Fill Padding)
    ///    để tránh rò rỉ vùng nhớ rác từ stack/heap như C++ cũ.
    pub fn write_fixed_tcvn3_str(&mut self, text: &str, field_len: usize) {
        if field_len == 0 {
            return;
        }
        let encoded = jx2_data::utf8_to_tcvn3(text);
        let max_content = field_len - 1;
        let copy_len = encoded.len().min(max_content);
        self.buf.put_slice(&encoded[..copy_len]);

        let pad_len = field_len - copy_len;
        self.buf.put_bytes(0, pad_len);
    }

    /// Ghi chuỗi tiếng Việt biến thiên (không có độ dài cố định) sang mã TCVN3.
    #[inline]
    pub fn write_variable_tcvn3_str(&mut self, text: &str) {
        let encoded = jx2_data::utf8_to_tcvn3(text);
        self.buf.put_slice(&encoded);
    }

    /// Ghi chuỗi tiếng Việt biến thiên kèm theo 1 byte `0x00` kết thúc chuỗi.
    #[inline]
    pub fn write_null_terminated_tcvn3_str(&mut self, text: &str) {
        self.write_variable_tcvn3_str(text);
        self.write_u8(0);
    }

    /// Tự động cập nhật trường `wLength` (u16 Little-Endian tại offset `1..=2`)
    /// theo chuẩn kích thước biến thiên của Kingsoft (`total_len = wLength + 1`).
    ///
    /// Sau khi ghi đè trường `wLength`, hàm trả về `BytesMut` hoàn chỉnh.
    pub fn finish_with_u16_len_at_offset1(mut self) -> Result<BytesMut, ProtocolError> {
        let total_len = self.buf.len();
        if total_len < 3 {
            return Err(ProtocolError::UnexpectedEof {
                expected: 3,
                actual: total_len,
            });
        }
        let w_len = (total_len - 1) as u16;
        self.buf[1..3].copy_from_slice(&w_len.to_le_bytes());
        Ok(self.buf)
    }

    /// Writes a 5-byte S2C variable-length header (`[opcode: u8][wLength: u32 LE]`),
    /// enforcing `total_len <= max_size` (where `wLength = total_len - 1`).
    pub(crate) fn write_s2c_variable_u32_header(
        &mut self,
        opcode: u8,
        total_len: usize,
        max_size: Option<usize>,
    ) -> Result<(), ProtocolError> {
        if let Some(max) = max_size {
            if total_len > max {
                return Err(ProtocolError::PacketTooLarge {
                    actual: total_len,
                    max,
                });
            }
        }
        let w_len = total_len
            .checked_sub(1)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or(ProtocolError::PacketTooLarge {
                actual: total_len,
                max: max_size.unwrap_or(u32::MAX as usize),
            })?;
        self.write_u8(opcode);
        self.write_u32_le(w_len);
        Ok(())
    }

    /// Chuyển đổi sang `BytesMut`
    #[inline]
    pub fn into_bytes_mut(self) -> BytesMut {
        self.buf
    }

    /// Đóng băng buffer thành kiểu dữ liệu bất biến `Bytes`
    #[inline]
    pub fn freeze(self) -> Bytes {
        self.buf.freeze()
    }
}

/// Trait mã hóa một cấu trúc gói tin sang luồng byte nhị phân
pub trait EncodePacket {
    /// Mã hóa nội dung gói tin vào `PacketWriter`
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError>;
}

/// Trait giải mã một gói tin từ luồng byte nhị phân
pub trait DecodePacket: Sized {
    /// Giải mã một gói tin từ `PacketReader`
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError>;
}

/// Trait đại diện cho gói tin game hoàn chỉnh có Opcode xác định
pub trait GamePacket: EncodePacket + DecodePacket {
    /// Opcode của gói tin
    fn opcode(&self) -> u8;
}

/// Validates and reads a 5-byte S2C `VariableU32AtOffset1` header (`[opcode: u8][wLength: u32 LE]`).
///
/// Matches the JX2 2021 client S2C framer (`z_unpacked.exe` `VA 0x0040eae0` -> `0x0040eb38`),
/// returning the declared `total_len = wLength + 1` once opcode, length bounds, and exact
/// buffer length have been checked.
pub(crate) fn read_s2c_variable_u32_header(
    reader: &mut PacketReader<'_>,
    expected_opcode: u8,
    min_size: usize,
    max_size: Option<usize>,
) -> Result<usize, ProtocolError> {
    read_variable_u32_header(reader, expected_opcode, min_size, max_size, false)
}

/// Validates and reads a 5-byte C2S `VariableU32AtOffset1` header (`[opcode: u8][wLength: u32 LE]`).
pub(crate) fn read_c2s_variable_u32_header(
    reader: &mut PacketReader<'_>,
    expected_opcode: u8,
    min_size: usize,
    max_size: usize,
) -> Result<usize, ProtocolError> {
    read_variable_u32_header(reader, expected_opcode, min_size, Some(max_size), true)
}

fn read_variable_u32_header(
    reader: &mut PacketReader<'_>,
    expected_opcode: u8,
    min_size: usize,
    max_size: Option<usize>,
    is_c2s: bool,
) -> Result<usize, ProtocolError> {
    let total_available = reader.remaining();
    let op = reader.read_u8()?;
    if op != expected_opcode {
        return Err(if is_c2s {
            ProtocolError::UnknownC2sOpcode(op)
        } else {
            ProtocolError::UnknownS2cOpcode(op)
        });
    }
    let w_len = reader.read_u32_le()? as usize;
    let total_len = w_len.checked_add(1).ok_or(ProtocolError::PacketTooLarge {
        actual: usize::MAX,
        max: max_size.unwrap_or(usize::MAX),
    })?;
    if total_len < min_size {
        return Err(ProtocolError::LengthMismatch {
            opcode: expected_opcode,
            expected: min_size,
            actual: total_len,
        });
    }
    if let Some(max) = max_size {
        if total_len > max {
            return Err(ProtocolError::PacketTooLarge {
                actual: total_len,
                max,
            });
        }
    }
    if total_available < total_len {
        return Err(ProtocolError::UnexpectedEof {
            expected: total_len - 5,
            actual: reader.remaining(),
        });
    }
    if total_available > total_len {
        return Err(ProtocolError::LengthMismatch {
            opcode: expected_opcode,
            expected: total_len,
            actual: total_available,
        });
    }
    Ok(total_len)
}
