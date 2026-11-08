//! Phân tích `Script=` của widget thành hành động UI.
//!
//! Dữ liệu thật (`ui.pak`) có **64** dòng `Script=`, gần như toàn bộ là
//! `Open("help", "Tiêu đề")` — có cả dạng **nháy đơn** và có dấu cách trước `(`:
//! ```text
//! Script=Open("help", "Giao diện Bang hội")
//! Script=Open ('help', 'chỉ dẫn hàng ngày')
//! Script=AddBlackList("a", "b", 0)
//! ```
//! Task này chỉ **nhận diện** `Open(...)` để mở màn hình trợ giúp; mọi script khác
//! được chuyển nguyên văn thành [`ScriptAction::Run`] (FEAT-18 sẽ thực thi).

/// Hành động đọc được từ `Script=`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptAction {
    /// Mở màn hình trợ giúp: `Open("help", "Tiêu đề")`.
    OpenScreen {
        /// Tên màn hình (tham số 1).
        name: String,
        /// Tiêu đề (tham số 2, nếu có).
        title: Option<String>,
    },
    /// Script khác — chuyển nguyên văn cho tầng script.
    Run(String),
    /// Chuỗi rỗng hoặc không phải lời gọi hàm.
    Invalid(String),
}

impl ScriptAction {
    /// Hành động có mở màn hình hay không.
    pub fn is_open_screen(&self) -> bool {
        matches!(self, Self::OpenScreen { .. })
    }
}

/// Phân tích một giá trị `Script=`.
///
/// Chấp nhận: `Open("help", "Tiêu đề")`, `Open('help')`, `Open ("help", 'x')`,
/// `open("help")` (không phân biệt hoa thường), có `;` ở cuối.
pub fn parse_script(source: &str) -> ScriptAction {
    let raw = source.trim().trim_end_matches(';').trim();
    if raw.is_empty() {
        return ScriptAction::Invalid(String::new());
    }

    let Some(paren) = raw.find('(') else {
        return ScriptAction::Run(raw.to_string());
    };
    let head = raw[..paren].trim();
    if !head.eq_ignore_ascii_case("open") {
        return ScriptAction::Run(raw.to_string());
    }
    let Some(close) = raw.rfind(')') else {
        return ScriptAction::Invalid(raw.to_string());
    };
    if close < paren {
        return ScriptAction::Invalid(raw.to_string());
    }

    let args = match split_args(&raw[paren + 1..close]) {
        Ok(args) => args,
        Err(()) => return ScriptAction::Invalid(raw.to_string()),
    };
    if args.is_empty() || args[0].is_empty() {
        return ScriptAction::Invalid(raw.to_string());
    }

    ScriptAction::OpenScreen {
        name: args[0].clone(),
        title: args.get(1).filter(|title| !title.is_empty()).cloned(),
    }
}

/// Tách tham số, xử lý cả `"` và `'`, bỏ khoảng trắng ngoài.
fn split_args(text: &str) -> Result<Vec<String>, ()> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for ch in text.chars() {
        match quote {
            Some(active) => {
                if ch == active {
                    quote = None;
                } else {
                    current.push(ch);
                }
            }
            None => match ch {
                '"' | '\'' => quote = Some(ch),
                ',' => {
                    args.push(current.trim().to_string());
                    current.clear();
                }
                other => current.push(other),
            },
        }
    }
    if quote.is_some() {
        return Err(());
    }
    args.push(current.trim().to_string());
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_double_quoted_open() {
        assert_eq!(
            parse_script(r#"Open("help", "Giao diện Bang hội")"#),
            ScriptAction::OpenScreen {
                name: "help".to_string(),
                title: Some("Giao diện Bang hội".to_string()),
            }
        );
    }

    #[test]
    fn parses_single_quoted_and_spaces() {
        assert_eq!(
            parse_script("Open ('help', 'chỉ dẫn hàng ngày')"),
            ScriptAction::OpenScreen {
                name: "help".to_string(),
                title: Some("chỉ dẫn hàng ngày".to_string()),
            }
        );
        assert_eq!(
            parse_script("open(\"help\")"),
            ScriptAction::OpenScreen {
                name: "help".to_string(),
                title: None,
            }
        );
    }

    #[test]
    fn trailing_semicolon_is_ignored() {
        assert!(parse_script(r#"Open("help", "x");"#).is_open_screen());
    }

    #[test]
    fn other_scripts_pass_through() {
        assert_eq!(
            parse_script(r#"AddBlackList("a", "b", 0)"#),
            ScriptAction::Run(r#"AddBlackList("a", "b", 0)"#.to_string())
        );
    }

    #[test]
    fn malformed_never_panics() {
        assert_eq!(parse_script(""), ScriptAction::Invalid(String::new()));
        assert!(matches!(
            parse_script("Open(\"help\""),
            ScriptAction::Invalid(_)
        ));
        assert!(matches!(parse_script("Open()"), ScriptAction::Invalid(_)));
        assert!(matches!(parse_script("Open("), ScriptAction::Invalid(_)));
        assert!(matches!(
            parse_script("Open(\"a\" , )"),
            ScriptAction::OpenScreen { .. }
        ));
        assert_eq!(
            parse_script("DoSomething"),
            ScriptAction::Run("DoSomething".to_string())
        );
    }

    #[test]
    fn unterminated_quote_is_invalid() {
        assert!(matches!(
            parse_script("Open(\"help, \"x\")"),
            ScriptAction::Invalid(_)
        ));
    }
}
