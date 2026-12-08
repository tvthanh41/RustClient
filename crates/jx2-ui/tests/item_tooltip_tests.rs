use jx2_ui::item_screen::{format_vietnamese_price, split_affix_rich_text};

#[test]
fn format_vietnamese_price_cases() {
    assert_eq!(format_vietnamese_price(40_000), "Giá: 4 vàng");
    assert_eq!(
        format_vietnamese_price(12_345),
        "Giá: 1 vàng 23 bạc 45 đồng"
    );
    assert_eq!(format_vietnamese_price(0), "Giá: 0 đồng");
    assert_eq!(format_vietnamese_price(100), "Giá: 1 bạc");
    assert_eq!(format_vietnamese_price(99), "Giá: 99 đồng");
    assert_eq!(format_vietnamese_price(10_005), "Giá: 1 vàng 5 đồng");
    assert_eq!(format_vietnamese_price(-10), "Giá: 0 đồng");
}

#[test]
fn split_affix_rich_text_splits_enter_and_colors() {
    let fallback = [130, 214, 165];
    let rows = split_affix_rich_text("<color=Blue2>Sinh lực +5<color><enter>Nội lực +3", fallback);
    assert_eq!(
        rows,
        vec![
            ("Sinh lực +5".to_string(), [76, 151, 255]),
            ("Nội lực +3".to_string(), fallback),
        ]
    );

    // Without an explicit `<color>` reset, `RichText` keeps `Blue2` across `<enter>`.
    let unclosed = split_affix_rich_text("<color=Blue2>Sinh lực +5<enter>Nội lực +3", fallback);
    assert_eq!(
        unclosed,
        vec![
            ("Sinh lực +5".to_string(), [76, 151, 255]),
            ("Nội lực +3".to_string(), [76, 151, 255]),
        ]
    );
}

#[test]
fn split_affix_rich_text_plain_uses_fallback() {
    let fallback = [156, 161, 170];
    assert_eq!(
        split_affix_rich_text("Thể lực +12", fallback),
        vec![("Thể lực +12".to_string(), fallback)]
    );
    assert!(split_affix_rich_text("   <enter>  ", fallback).is_empty());
}
