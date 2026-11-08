//! Probe tạm: xác nhận `looks_like_gbk_text` không còn nhận nhầm chuỗi TCVN3.

#[test]
fn probe_gbk_heuristic() {
    use jx2_text::encoding::looks_like_gbk_text;

    let cases = [
        // (chuỗi sau khi GBK giải mã, có phải tiếng Trung thật?)
        ("T\u{7332}        T\u{7332}", false),
        ("T\u{7332}", false),
        ("失去连接", true),
        ("取消", true),
        ("是", true),
        ("Hello world", false),
        ("", false),
        ("Nguyễn Hoàng", false),
    ];
    for (text, expected) in cases {
        let actual = looks_like_gbk_text(text);
        println!("{text:?} → {actual} (mong đợi {expected})");
        assert_eq!(actual, expected, "chuỗi {text:?}");
    }
}
