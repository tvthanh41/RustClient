use jx2_render::coords::{RegionCoord, WorldMpsCoord};
use jx2_render::map_data::{MapList, ObstacleKind};
use jx2_render::region_grid::ActiveRegionGrid;
use jx2_vfs::{PakArchive, VirtualFileSystem};
use std::path::Path;
const MAPS_PAK_PATH: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data\maps.pak";

#[test]
fn test_real_active_region_grid_lifecycle() {
    if !Path::new(MAPS_PAK_PATH).exists() {
        eprintln!("Bỏ qua test vì không tìm thấy: {MAPS_PAK_PATH}");
        return;
    }

    let pak = PakArchive::open(MAPS_PAK_PATH).expect("Mở maps.pak thất bại");
    let raw_map_list = pak
        .read_file(r"\maps\map_list.ini")
        .expect("Đọc map_list.ini");
    let map_list = MapList::parse(&raw_map_list).expect("Phân tích map_list.ini");
    let qz = map_list.get(100).expect("Map 100 Tuyền Châu");

    // Khởi tạo VFS nạp gói maps.pak
    let mut vfs = VirtualFileSystem::default();
    vfs.add_package(pak);

    // 1. Mở bản đồ Tuyền Châu
    let mut grid = ActiveRegionGrid::open_map(&vfs, qz).expect("Mở ActiveRegionGrid thất bại");
    assert_eq!(grid.map_id(), 100);
    assert_eq!(grid.wor().region_width(), 30);
    assert_eq!(grid.wor().region_height(), 18);
    assert!(grid.center_region().is_none());
    assert!(grid.active_coords().is_empty());

    // 2. Cập nhật tâm nhìn tại vùng (90, 92)
    let focus_90_92 = WorldMpsCoord::new(90 * 512 + 100, 92 * 1024 + 200, 0);
    let diff1 = grid
        .update_focus(&vfs, focus_90_92)
        .expect("Cập nhật focus 90, 92 thất bại");

    assert_eq!(grid.center_region(), Some(RegionCoord::new(90, 92)));
    assert_eq!(
        grid.active_coords().len(),
        9,
        "Phải có đúng 9 vùng active quanh (90, 92)"
    );
    assert_eq!(diff1.entered.len(), 9);
    assert!(diff1.exited.is_empty());

    // Kiểm tra danh sách 9 vùng quanh (90, 92) được sắp xếp chuẩn back-to-front (ry asc, rx asc)
    let expected_coords = [
        RegionCoord::new(89, 91),
        RegionCoord::new(90, 91),
        RegionCoord::new(91, 91),
        RegionCoord::new(89, 92),
        RegionCoord::new(90, 92),
        RegionCoord::new(91, 92),
        RegionCoord::new(89, 93),
        RegionCoord::new(90, 93),
        RegionCoord::new(91, 93),
    ];
    assert_eq!(grid.active_coords(), &expected_coords);

    // Kiểm tra active_regions() trả về đúng 9 vùng đã nạp
    let active_regions_list: Vec<_> = grid.active_regions().collect();
    assert_eq!(active_regions_list.len(), 9);
    for (i, reg) in active_regions_list.iter().enumerate() {
        assert_eq!(reg.coord, expected_coords[i]);
    }

    // 3. Di chuyển tâm sang vùng lân cận (91, 92)
    let focus_91_92 = WorldMpsCoord::new(91 * 512 + 50, 92 * 1024 + 50, 0);
    let diff2 = grid
        .update_focus(&vfs, focus_91_92)
        .expect("Cập nhật focus 91, 92 thất bại");

    assert_eq!(grid.center_region(), Some(RegionCoord::new(91, 92)));
    assert_eq!(grid.active_coords().len(), 9);

    // 3 vùng cột rx = 89 vừa rời khỏi lưới
    let expected_exited = [
        RegionCoord::new(89, 91),
        RegionCoord::new(89, 92),
        RegionCoord::new(89, 93),
    ];
    for c in &expected_exited {
        assert!(
            diff2.exited.contains(c),
            "Vùng {:?} phải nằm trong exited",
            c
        );
    }
    assert_eq!(diff2.exited.len(), 3);

    // 3 vùng cột rx = 92 vừa bước vào lưới
    let expected_entered = [
        RegionCoord::new(92, 91),
        RegionCoord::new(92, 92),
        RegionCoord::new(92, 93),
    ];
    for c in &expected_entered {
        assert!(
            diff2.entered.contains(c),
            "Vùng {:?} phải nằm trong entered",
            c
        );
    }
    assert_eq!(diff2.entered.len(), 3);

    // Tổng số vùng trong cache = 9 ban đầu + 3 mới = 12 vùng
    assert_eq!(grid.loaded_count(), 12);

    // 4. Quay lại vùng (90, 92) -> tận dụng cache, không nạp lại
    let diff3 = grid
        .update_focus(&vfs, focus_90_92)
        .expect("Quay lại 90, 92");
    assert_eq!(grid.center_region(), Some(RegionCoord::new(90, 92)));
    assert_eq!(grid.loaded_count(), 12, "Cache phải giữ nguyên 12 vùng");
    assert_eq!(diff3.entered.len(), 3);
    assert_eq!(diff3.exited.len(), 3);

    // 5. Kiểm tra truy vấn va chạm vật cản xuyên biên
    let mps_in_bounds = WorldMpsCoord::new(90 * 512 + 16, 92 * 1024 + 16, 0);
    let obs = grid.get_obstacle_at_mps(mps_in_bounds);
    let reg_90_92 = grid.get_region(RegionCoord::new(90, 92)).unwrap();
    assert_eq!(obs, reg_90_92.get_obstacle_at_subcell(0, 0, 16, 16));

    // Ngoài biên bản đồ
    let mps_out_bounds = WorldMpsCoord::new(0, 0, 0);
    assert_eq!(
        grid.get_obstacle_at_mps(mps_out_bounds),
        ObstacleKind::Normal
    );
    assert_eq!(grid.get_raw_obstacle_at_mps(mps_out_bounds), 1);
    assert_eq!(grid.get_trap_at_mps(mps_out_bounds), None);
}
