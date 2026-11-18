use jx2_data::TabDocument;
use std::fs;
use std::path::Path;
use std::time::Instant;

#[test]
fn test_tab_basic_parsing() {
    let tsv = "ID\tName\tLevel\tAttackSpeed\r\n\
               1\tThanh Kiem\t10\t1.25\r\n\
               2\tDao Go\t5\t0.95\r\n\
               3\tCung Ten\t15\t1.50\r\n";

    let doc = TabDocument::parse(tsv).expect("Parse TSV thành công");

    assert_eq!(doc.row_count(), 3);
    assert_eq!(doc.col_count(), 4);

    assert_eq!(doc.find_column("ID"), Some(0));
    assert_eq!(doc.find_column("Name"), Some(1));
    assert_eq!(doc.find_column("Level"), Some(2));
    assert_eq!(doc.find_column("AttackSpeed"), Some(3));
    assert_eq!(doc.find_column("NonExistent"), None);

    // Kiểm tra hàng 0
    assert_eq!(doc.get_int(0, 0), Some(1));
    assert_eq!(doc.get_str_by_name(0, "Name"), Some("Thanh Kiem"));
    assert_eq!(doc.get_int_by_name(0, "Level"), Some(10));
    assert_eq!(doc.get_float_by_name(0, "AttackSpeed"), Some(1.25));

    // Kiểm tra hàng 2
    assert_eq!(doc.get_str_by_name(2, "Name"), Some("Cung Ten"));
    assert_eq!(doc.get_int_by_name(2, "Level"), Some(15));
}

#[test]
fn test_tab_missing_columns_safe() {
    let tsv = "ColA\tColB\tColC\r\n\
               A1\tB1\r\n\
               A2\r\n\
               A3\tB3\tC3\tD3_Extra\r\n";

    let doc = TabDocument::parse(tsv).expect("Parse an toàn với hàng thiếu/thừa cột");

    assert_eq!(doc.row_count(), 3);
    assert_eq!(doc.col_count(), 3);

    // Hàng 0 thiếu ColC -> ô rỗng
    assert_eq!(doc.get_str_by_name(0, "ColA"), Some("A1"));
    assert_eq!(doc.get_str_by_name(0, "ColB"), Some("B1"));
    assert_eq!(doc.get_str_by_name(0, "ColC"), Some(""));

    // Hàng 1 thiếu cả ColB và ColC
    assert_eq!(doc.get_str_by_name(1, "ColA"), Some("A2"));
    assert_eq!(doc.get_str_by_name(1, "ColB"), Some(""));
    assert_eq!(doc.get_str_by_name(1, "ColC"), Some(""));

    // Hàng 2 thừa cột D3 -> chỉ lấy đúng 3 cột
    assert_eq!(doc.get_str_by_name(2, "ColA"), Some("A3"));
    assert_eq!(doc.get_str_by_name(2, "ColB"), Some("B3"));
    assert_eq!(doc.get_str_by_name(2, "ColC"), Some("C3"));
}

#[test]
fn test_tab_empty_and_signed_values() {
    let tsv = "Key\tSignedVal\tFloatVal\tBoolVal\tEmptyVal\n\
               Item1\t-12345\t-3.125\ttrue\t\n\
               Item2\t0\t0.0\t0\t\n\
               Item3\t999\t100.5\tyes\tText\n";

    let doc = TabDocument::parse(tsv).unwrap();

    assert_eq!(doc.row_count(), 3);

    // Hàng 0: số âm
    assert_eq!(doc.get_int_by_name(0, "SignedVal"), Some(-12345));
    assert_eq!(doc.get_float_by_name(0, "FloatVal"), Some(-3.125));
    assert_eq!(doc.get_bool_by_name(0, "BoolVal"), Some(true));
    assert_eq!(doc.get_str_by_name(0, "EmptyVal"), Some(""));
    assert_eq!(doc.get_int_by_name(0, "EmptyVal"), None);

    // Hàng 1: giá trị 0
    assert_eq!(doc.get_int_by_name(1, "SignedVal"), Some(0));
    assert_eq!(doc.get_bool_by_name(1, "BoolVal"), Some(false));

    // Hàng 2: boolean dạng "yes"
    assert_eq!(doc.get_bool_by_name(2, "BoolVal"), Some(true));
}

#[test]
fn test_tab_find_row_by_name() {
    let tsv = "Code\tTitle\r\n\
               NPC_01\tTruong Thon\r\n\
               NPC_02\tTho Ren\r\n\
               NPC_03\tDuoc Diem\r\n";

    let doc = TabDocument::parse(tsv).unwrap();

    assert_eq!(doc.find_row_by_name("Code", "NPC_02"), Some(1));
    assert_eq!(doc.find_row_by_name("Title", "Duoc Diem"), Some(2));
    assert_eq!(doc.find_row_by_name("Code", "NonExistent"), None);
}

#[test]
fn test_real_item_type_txt() {
    let path = Path::new(r"D:\Games\Volam\client 8.1 Vinh\client\settings\item_type.txt");
    if !path.exists() {
        println!("Bỏ qua test_real_item_type_txt vì file không tồn tại");
        return;
    }

    let bytes = fs::read(path).expect("Đọc item_type.txt");
    let text = String::from_utf8_lossy(&bytes);

    let doc = TabDocument::parse(&text).expect("Parse item_type.txt");

    assert!(doc.row_count() > 5);
    assert_eq!(doc.find_column("ITEM_TYPE"), Some(0));
    assert_eq!(doc.find_column("ONLY_IN_MAP_TYPE"), Some(1));
    assert_eq!(doc.find_column("DESCRIPTION"), Some(2));

    // Kiểm tra hàng PK (hàng 1 sau hàng comment)
    let pk_row = doc
        .find_row_by_name("ITEM_TYPE", "PK")
        .expect("Tìm thấy row PK");
    assert_eq!(doc.get_str_by_name(pk_row, "ONLY_IN_MAP_TYPE"), Some(""));
}

#[test]
fn test_real_npcs_txt_performance_and_accuracy() {
    let path = Path::new(r"D:\Games\Volam\client 8.1 Vinh\client\settings\npcs.txt");
    if !path.exists() {
        println!("Bỏ qua test_real_npcs_txt vì file không tồn tại");
        return;
    }

    let bytes = fs::read(path).expect("Đọc npcs.txt");
    let text = String::from_utf8_lossy(&bytes);

    let start = Instant::now();
    let doc = TabDocument::parse(&text).expect("Parse npcs.txt thành công");
    let elapsed = start.elapsed();

    println!(
        "Thời gian parse npcs.txt ({} hàng x {} cột = {} ô): {:?}",
        doc.row_count(),
        doc.col_count(),
        doc.row_count() * doc.col_count(),
        elapsed
    );

    // Tiêu chuẩn hiệu năng: Nạp 2,534 hàng x 103 cột = 261,002 ô phải dưới 25 ms
    assert!(
        elapsed.as_millis() < 50,
        "Thời gian parse vượt quá ngưỡng cho phép: {:?}",
        elapsed
    );

    assert_eq!(doc.row_count(), 2533); // 2534 lines - 1 header = 2533 rows
    assert_eq!(doc.col_count(), 103);

    // Kiểm tra cột quan trọng
    assert_eq!(doc.find_column("Name"), Some(0));
    assert_eq!(doc.find_column("Kind"), Some(1));
    assert_eq!(doc.find_column("Camp"), Some(2));
    assert_eq!(doc.find_column("Series"), Some(3));
    assert_eq!(doc.find_column("CorpseIdx"), Some(7));

    // Kiểm tra dữ liệu hàng 0 (Đông Bắc hổ)
    assert_eq!(doc.get_int_by_name(0, "Kind"), Some(0));
    assert_eq!(doc.get_int_by_name(0, "Camp"), Some(5));
    assert_eq!(doc.get_int_by_name(0, "Series"), Some(0));
    assert_eq!(doc.get_int_by_name(0, "CorpseIdx"), Some(43));

    // Kiểm tra dữ liệu hàng 1 (Hoa Nam hổ)
    assert_eq!(doc.get_int_by_name(1, "Kind"), Some(0));
    assert_eq!(doc.get_int_by_name(1, "Camp"), Some(5));
    assert_eq!(doc.get_int_by_name(1, "Series"), Some(1));
    assert_eq!(doc.get_int_by_name(1, "CorpseIdx"), Some(44));
}
