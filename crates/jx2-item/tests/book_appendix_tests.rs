use std::collections::BTreeSet;
use std::num::NonZeroU16;
use std::path::Path;

use jx2_data::load_tab_bytes_from_vfs;
use jx2_item::{
    format_addenda_description, resolve_book_appendices, AddendaEntry, BookAppendixCatalog,
    BookItemDetails, ItemCatalog, ItemInstance, ItemKey, RawItemDetails,
    ADDENDA_ATTRIBUTE_TAB_PATH, BOOK_LEVEL_UP_TAB_PATH,
};
use jx2_vfs::{FindFileMode, Vfs};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_book_vfs() -> Vfs {
    let client_root = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_root.exists(),
        "real client folder missing: {}",
        client_root.display()
    );
    let mut vfs = Vfs::new(client_root, FindFileMode::PakFirst);
    for pak in [
        "update_c.pak",
        "settings_c.pak",
        "settings.pak",
        "shiina.pak",
    ] {
        let p = client_root.join("data").join(pak);
        if p.exists() {
            vfs.load_package(p).expect("load pak");
        }
    }
    vfs
}

fn empty_entry(disc: &str) -> AddendaEntry {
    AddendaEntry {
        id: 1,
        addenda_type: 1,
        disc: disc.to_owned(),
        values: [0; 10],
        value_fixups: [0; 10],
        rates: [100; 10],
        rate_fixups: [0; 10],
        times: [0; 10],
        time_fixups: [0; 10],
    }
}

fn book_item_with_fields(
    detail: u8,
    practice: u32,
    level: u8,
    affinities: [u8; 4],
    page_count: u8,
    book_skill_level: u8,
    slots: [u16; 4],
) -> ItemInstance {
    let mut fields = [0u8; 0x51];
    fields[0..4].copy_from_slice(&practice.to_le_bytes());
    fields[4] = level;
    fields[9..13].copy_from_slice(&affinities);
    fields[13] = page_count;
    fields[14] = book_skill_level;
    fields[0x1a..0x1c].copy_from_slice(&slots[0].to_le_bytes());
    fields[0x1c..0x1e].copy_from_slice(&slots[1].to_le_bytes());
    fields[0x1e..0x20].copy_from_slice(&slots[2].to_le_bytes());
    fields[0x20..0x22].copy_from_slice(&slots[3].to_le_bytes());
    ItemInstance::new(
        9001,
        ItemKey {
            genre: 0,
            detail,
            particular: 1,
        },
        None,
        None,
        Some(RawItemDetails {
            fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("book item instance")
}

#[test]
fn book_item_details_from_raw_decodes_all_fields() {
    let mut fields = [0u8; 0x51];
    fields[0..4].copy_from_slice(&1234u32.to_le_bytes());
    fields[4] = 0x80 | 55; // high bit masked off by & 0x7f
    fields[9..13].copy_from_slice(&[82, 74, 65, 91]);
    fields[13] = 4;
    fields[14] = 7;
    fields[0x1a..0x1c].copy_from_slice(&11u16.to_le_bytes());
    fields[0x1c..0x1e].copy_from_slice(&22u16.to_le_bytes());
    fields[0x1e..0x20].copy_from_slice(&33u16.to_le_bytes());
    fields[0x20..0x22].copy_from_slice(&44u16.to_le_bytes());

    let decoded = BookItemDetails::from_raw(&RawItemDetails {
        fields,
        custom_tail: Vec::new(),
    });
    assert_eq!(decoded.practice, 1234);
    assert_eq!(decoded.level, 55);
    assert_eq!(decoded.affinities, [82, 74, 65, 91]);
    assert_eq!(decoded.page_count, 4);
    assert_eq!(decoded.book_skill_level, 7);
    assert_eq!(decoded.socketed_jue_particulars, [11, 22, 33, 44]);
}

#[test]
fn format_addenda_description_covers_fixup_modes_0_to_4_and_bit_slices() {
    // Fixup 0..=4 on packed Value1 = (100 << 16) | 200 at pct = 50:
    // - mode 0: (6553800 * 50) / 100 = 3276900
    // - mode 1: 6553800 (unscaled)
    // - mode 2: (100 << 16) + ((200 * 50) / 100) = 6553600 + 100 = 6553700
    // - mode 3: (((100 << 16) * 50) / 100) + 200 = 3276800 + 200 = 3277000
    // - mode 4: 3276800 + 100 = 3276900
    let packed = (100i32 << 16) | 200i32;
    let expected = [
        (0, 3_276_900),
        (1, packed),
        (2, 6_553_700),
        (3, 3_277_000),
        (4, 3_276_900),
    ];
    for (fixup, want) in expected {
        let mut entry = empty_entry("V=[=Value1]");
        entry.values[0] = packed;
        entry.value_fixups[0] = fixup;
        assert_eq!(
            format_addenda_description(&entry, 50),
            format!("V={want}"),
            "fixup {fixup}"
        );
    }

    // Bit-slices `<` (hi16) and `>` (lo16) apply BEFORE Fixup (0x00610563..0x0061058b).
    let mut bit_entry = empty_entry("hi=[=Value1<], lo=[=Value1>]");
    bit_entry.values[0] = (120 << 16) | 40;
    bit_entry.value_fixups[0] = 0;
    assert_eq!(format_addenda_description(&bit_entry, 50), "hi=60, lo=20");

    // TimeFixup and RateFixup collapse any nonzero value to 1 (unscaled).
    let mut rt_entry = empty_entry("R=[=Rate1]%, T=[=Time1/18]s");
    rt_entry.rates[0] = 80;
    rt_entry.rate_fixups[0] = 3; // nonzero -> unscaled
    rt_entry.times[0] = 90;
    rt_entry.time_fixups[0] = 0; // 0 -> scaled: (90 * 50)/100 = 45, / 18 = 2
    assert_eq!(format_addenda_description(&rt_entry, 50), "R=80%, T=2s");

    // Division by <= 0 yields 0 (0x0061034e).
    let mut div0 = empty_entry("[=Value1/0] [=Value1/-3]");
    div0.values[0] = 500;
    assert_eq!(format_addenda_description(&div0, 100), "0 0");
}

#[test]
fn format_addenda_description_handles_all_20_corpus_token_patterns() {
    let mut entry = empty_entry(
        "[=Value1]|[=Rate1]|[=Value1/18]|[=Value2]|[=Value3]|[=Value5]|[=Time1/18]|[=Value4]|\
         [=Value2/18]|[=Value1>]|[=Value1-196608]|[=Rate2]|[=Rate3]|[=Time1]|[=Value2-589824]|\
         [=Value3/18]|[=Value1-8912896]|[=Value3*4]|[=Value1-2621440]|[=Value6]",
    );
    entry.values[0] = (150 << 16) | 40; // 9_830_440
    entry.value_fixups[0] = 2; // hi unscaled, lo scaled at 50% -> 9_830_400 + 20 = 9_830_420
    entry.values[1] = 589_824 + 36; // 589_860
    entry.value_fixups[1] = 1; // unscaled
    entry.values[2] = 72;
    entry.value_fixups[2] = 0; // at 50% -> 36
    entry.values[3] = 100;
    entry.value_fixups[3] = 0; // at 50% -> 50
    entry.values[4] = 200;
    entry.value_fixups[4] = 0; // at 50% -> 100
    entry.values[5] = 300;
    entry.value_fixups[5] = 0; // at 50% -> 150
    entry.rates[0] = 60;
    entry.rates[1] = 80;
    entry.rates[2] = 100;
    entry.times[0] = 180; // at 50% -> 90

    let formatted = format_addenda_description(&entry, 50);
    let parts: Vec<&str> = formatted.split('|').collect();
    assert_eq!(
        parts,
        vec![
            "9830420", // [=Value1]
            "30",      // [=Rate1]
            "546134",  // [=Value1/18]
            "589860",  // [=Value2]
            "36",      // [=Value3]
            "100",     // [=Value5]
            "5",       // [=Time1/18]
            "50",      // [=Value4]
            "32770",   // [=Value2/18]
            "20",      // [=Value1>] -> lo16(40) * 50 / 100 = 20
            "9633812", // [=Value1-196608]
            "40",      // [=Rate2]
            "50",      // [=Rate3]
            "90",      // [=Time1]
            "36",      // [=Value2-589824]
            "2",       // [=Value3/18]
            "917524",  // [=Value1-8912896]
            "144",     // [=Value3*4]
            "7208980", // [=Value1-2621440]
            "150",     // [=Value6]
        ]
    );
}

#[test]
fn resolve_book_appendices_stops_on_first_empty_or_invalid_slot() {
    let mut catalog = ItemCatalog::default();
    let mut jue_tsv = Vec::from(&b"Name\tGenre\tDetail\tParticular\tc4\tc5\tc6\tAddendaId\r\n"[..]);
    for p in 1..=4 {
        jue_tsv
            .extend_from_slice(format!("Jue{p}\t2\t6\t{p}\t0\t0\t0\t{}\r\n", 100 + p).as_bytes());
    }
    catalog.parse_table_bytes(&jue_tsv);

    let addenda_tsv = b"ID\tDisc\tType\tValue1\r\n\
        101\tA1=[=Value1]\t1\t100\r\n\
        102\tA2=[=Value1]\t2\t200\r\n\
        103\tA3=[=Value1]\t3\t300\r\n\
        104\tA4=[=Value1]\t4\t400\r\n";
    let appendix_catalog =
        BookAppendixCatalog::from_optional_bytes(Some(addenda_tsv), None).expect("parse addenda");

    // Slot 1 is 0 -> stops immediately after slot 0, skipping slots 2 and 3.
    let gapped = book_item_with_fields(0x6b, 10, 5, [80, 70, 60, 50], 4, 2, [1, 0, 3, 4]);
    let resolved_gapped = resolve_book_appendices(&gapped, &catalog, &appendix_catalog, 0);
    assert_eq!(resolved_gapped.len(), 1);
    assert_eq!(resolved_gapped[0].slot, 0);
    assert_eq!(resolved_gapped[0].description, "A1=80");

    // All 4 slots populated + bonus_0x18a = 20 pushes pct from [80, 70, 60, 50] to [100, 90, 80, 70].
    let full = book_item_with_fields(0x6b, 10, 5, [80, 70, 60, 50], 4, 2, [1, 2, 3, 4]);
    let resolved_full = resolve_book_appendices(&full, &catalog, &appendix_catalog, 20);
    assert_eq!(resolved_full.len(), 4);
    assert_eq!(resolved_full[0].description, "A1=100");
    assert_eq!(resolved_full[1].description, "A2=180");
    assert_eq!(resolved_full[2].description, "A3=240");
    assert_eq!(resolved_full[3].description, "A4=280");

    // Non-book items return empty.
    let weapon = ItemInstance::new(
        1,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        },
        None,
        NonZeroU16::new(1),
        None,
    )
    .unwrap();
    assert!(resolve_book_appendices(&weapon, &catalog, &appendix_catalog, 0).is_empty());
}

#[test]
fn book_level_up_table_parses_levels_0_mid_99_100_and_rejects_bad_headers() {
    let mut tsv = String::from("Label\t1\t5\n");
    for lv in 2..=99 {
        let p1 = lv * 10;
        let p5 = lv * 20;
        tsv.push_str(&format!("Lv{lv}\t{p1}\t{p5}\n"));
    }
    let catalog =
        BookAppendixCatalog::from_optional_bytes(None, Some(tsv.as_bytes())).expect("level up");
    assert_eq!(catalog.next_level_practice(1, 0), 0);
    assert_eq!(catalog.next_level_practice(1, 1), 20);
    assert_eq!(catalog.next_level_practice(1, 50), 510);
    assert_eq!(catalog.next_level_practice(5, 98), 1980);
    assert_eq!(catalog.next_level_practice(1, 99), 0);
    assert_eq!(catalog.next_level_practice(1, 100), 0);
    assert_eq!(catalog.next_level_practice(999, 10), i32::MAX);

    let bad_tsv = b"Label\t1\tnot_an_int\nLv2\t100\t200\n";
    assert!(BookAppendixCatalog::from_optional_bytes(None, Some(bad_tsv)).is_err());
}

#[test]
fn real_pak_corpus_loads_415_addenda_and_27_subbooks() {
    let vfs = real_book_vfs();
    let addenda_bytes =
        load_tab_bytes_from_vfs(&vfs, ADDENDA_ATTRIBUTE_TAB_PATH).expect("AddendaAttribute.txt");
    let level_up_bytes =
        load_tab_bytes_from_vfs(&vfs, BOOK_LEVEL_UP_TAB_PATH).expect("book_level_up.txt");

    // Verify no operator outside +, -, *, /, <, > across all 415 corpus rows.
    let addenda_str = String::from_utf8_lossy(&addenda_bytes);
    let mut token_count = 0usize;
    let mut observed_tokens = BTreeSet::new();
    for (idx, line) in addenda_str.lines().enumerate() {
        if idx == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if let Some(disc) = cols.get(1) {
            let mut rest = *disc;
            while let Some(open) = rest.find('[') {
                if let Some(close) = rest[open + 1..].find(']') {
                    let tok = &rest[open..=open + 1 + close];
                    observed_tokens.insert(tok.to_owned());
                    token_count += 1;
                    for ch in tok.chars() {
                        assert!(
                            ch.is_ascii_alphanumeric()
                                || matches!(
                                    ch,
                                    '[' | ']' | '=' | '+' | '-' | '*' | '/' | '<' | '>'
                                ),
                            "unexpected operator/char {ch:?} in token {tok:?}"
                        );
                    }
                    rest = &rest[open + 1 + close + 1..];
                } else {
                    break;
                }
            }
        }
    }
    assert!(token_count > 0);
    assert_eq!(observed_tokens.len(), 20);

    // Verify all book_level_up.txt column headers parse as integers.
    let header_line = String::from_utf8_lossy(&level_up_bytes)
        .lines()
        .next()
        .expect("header line")
        .to_owned();
    let header_cols: Vec<&str> = header_line.split('\t').collect();
    assert!(header_cols.len() > 100);
    for col in &header_cols[1..] {
        assert!(
            col.trim().parse::<i32>().is_ok(),
            "non-integer book_level_up header: {col:?}"
        );
    }

    let item_catalog = ItemCatalog::from_vfs(&vfs).expect("ItemCatalog");
    let book_catalog = BookAppendixCatalog::from_vfs(&vfs).expect("BookAppendixCatalog");
    assert_eq!(book_catalog.addenda_count(), 415);

    // Every jue.txt entry (1..=415) resolves to a valid AddendaEntry and formats cleanly.
    for p in 1..=415u16 {
        let tpl = item_catalog
            .get(ItemKey {
                genre: 2,
                detail: 6,
                particular: p,
            })
            .unwrap_or_else(|| panic!("missing jue (2, 6, {p})"));
        let addenda_id = tpl
            .addenda_id()
            .unwrap_or_else(|| panic!("missing AddendaId on jue {p}"));
        let entry = book_catalog
            .get_addenda(addenda_id)
            .unwrap_or_else(|| panic!("missing AddendaAttribute id={addenda_id} for jue {p}"));
        let formatted = format_addenda_description(entry, 80);
        assert!(
            !formatted.contains("[="),
            "unformatted [= token remained for addenda {addenda_id}: {formatted:?}"
        );
    }

    // Verify Sub-Books in book.txt: 27 total, 21 with non-empty col[29] article.
    let mut sub_books = 0usize;
    let mut sub_books_with_article = 0usize;
    for p in 1..=1000u16 {
        if let Some(tpl) = item_catalog.get(ItemKey {
            genre: 0,
            detail: 0x70,
            particular: p,
        }) {
            sub_books += 1;
            if tpl.sub_book_article().is_some() {
                sub_books_with_article += 1;
            }
        }
    }
    assert_eq!(sub_books, 27);
    assert_eq!(sub_books_with_article, 21);

    // Real book_level_up.txt checks for book particular 1:
    assert_eq!(book_catalog.next_level_practice(1, 0), 0);
    assert!(book_catalog.next_level_practice(1, 1) > 0);
    assert!(book_catalog.next_level_practice(1, 50) > 0);
    assert!(book_catalog.next_level_practice(1, 98) > 0);
    assert_eq!(book_catalog.next_level_practice(1, 99), 0);
    assert_eq!(book_catalog.next_level_practice(1, 100), 0);
}
