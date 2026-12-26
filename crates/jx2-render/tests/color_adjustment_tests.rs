use jx2_render::{ColorAdjustmentTable, StatusTintKind};

#[test]
fn color_adjustment_parse_ini_divides_by_256_and_maps_all_seven_kinds() {
    let ini = b"\
[ColorAdjustment]
; comment line
// slash comment
None=256,256,256
Palsy=0,128,0
Fetter=128,128,0
Poison=0,64,128
MoveSlow=0,0,128
AttackSlow=128,0,128
OverLap=64,128,192
Ignored=1,2,3
Bad=10,20
";

    let table = ColorAdjustmentTable::parse_ini(ini);

    assert_eq!(table.tint_rgba(StatusTintKind::None), [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(table.tint_rgba(StatusTintKind::Palsy), [0.0, 0.5, 0.0, 1.0]);
    assert_eq!(
        table.tint_rgba(StatusTintKind::Fetter),
        [0.5, 0.5, 0.0, 1.0]
    );
    assert_eq!(
        table.tint_rgba(StatusTintKind::Poison),
        [0.0, 0.25, 0.5, 1.0]
    );
    assert_eq!(
        table.tint_rgba(StatusTintKind::MoveSlow),
        [0.0, 0.0, 0.5, 1.0]
    );
    assert_eq!(
        table.tint_rgba(StatusTintKind::AttackSlow),
        [0.5, 0.0, 0.5, 1.0]
    );
    assert_eq!(
        table.tint_rgba(StatusTintKind::OverLap),
        [0.25, 0.5, 0.75, 1.0]
    );
}
