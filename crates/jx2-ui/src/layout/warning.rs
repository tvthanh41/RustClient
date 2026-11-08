//! Cảnh báo dữ liệu khi parse layout.
//!
//! Triết lý: **dữ liệu sai không làm panic**. Mọi bất thường được ghi thành cảnh
//! báo để tầng trên quyết định (giống `jx2_text::RichText` của FEAT-08).

use std::fmt;

use super::model::WndClass;

/// Một cảnh báo trong quá trình parse/resolve layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutWarning {
    /// `._WndType` rỗng.
    EmptyType { section: String },
    /// `._WndType` chứa cú pháp lạ (ví dụ `._WndType=Left=550`).
    MalformedType { section: String, raw: String },
    /// `._WndType` không thuộc danh sách lớp đã biết.
    UnknownType {
        section: String,
        raw: String,
        class: WndClass,
    },
    /// `._Parent` trỏ tới section không tồn tại.
    ParentNotFound { section: String, parent: String },
    /// `._Parent` tạo chu trình (A→B→A).
    ParentCycle { section: String },
    /// `._prototype` trỏ tới section không tồn tại.
    PrototypeNotFound { section: String, prototype: String },
    /// `._prototype` tạo chu trình.
    PrototypeCycle { section: String },
    /// Tên section trùng trong cùng file (giữ section đầu để tra cứu cha).
    DuplicateSection { name: String, line: u32 },
    /// Dòng có tên section rỗng `[]`.
    EmptySectionName { line: u32 },
    /// Dòng có `=` nhưng khoá rỗng.
    EmptyKey { line: u32 },
    /// Giá trị không đọc được theo kiểu mong đợi (dùng khi accessor được gọi).
    InvalidValue {
        section: String,
        key: String,
        value: String,
    },
}

impl LayoutWarning {
    /// Mức độ: `true` nếu cảnh báo cho thấy dữ liệu có thể hiển thị sai.
    pub fn is_severe(&self) -> bool {
        matches!(
            self,
            Self::ParentCycle { .. }
                | Self::PrototypeCycle { .. }
                | Self::UnknownType { .. }
                | Self::MalformedType { .. }
        )
    }
}

impl fmt::Display for LayoutWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyType { section } => {
                write!(f, "[{section}] ._WndType rỗng, dùng WndWindow mặc định")
            }
            Self::MalformedType { section, raw } => {
                write!(f, "[{section}] ._WndType không hợp lệ: {raw:?}")
            }
            Self::UnknownType {
                section,
                raw,
                class,
            } => {
                write!(
                    f,
                    "[{section}] ._WndType {raw:?} không nhận diện được (lưu là {class})"
                )
            }
            Self::ParentNotFound { section, parent } => {
                write!(f, "[{section}] ._Parent={parent:?} không tồn tại")
            }
            Self::ParentCycle { section } => {
                write!(f, "[{section}] ._Parent tạo chu trình, bỏ liên kết")
            }
            Self::PrototypeNotFound { section, prototype } => {
                write!(f, "[{section}] ._prototype={prototype:?} không tồn tại")
            }
            Self::PrototypeCycle { section } => {
                write!(f, "[{section}] ._prototype tạo chu trình, bỏ kế thừa")
            }
            Self::DuplicateSection { name, line } => {
                write!(f, "[{name}] trùng tên section tại dòng {line}")
            }
            Self::EmptySectionName { line } => write!(f, "dòng {line}: tên section rỗng"),
            Self::EmptyKey { line } => write!(f, "dòng {line}: khoá rỗng"),
            Self::InvalidValue {
                section,
                key,
                value,
            } => write!(f, "[{section}] {key}={value:?} không đúng kiểu"),
        }
    }
}
