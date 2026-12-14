use jx2_render::coords::RegionCoord;
use jx2_render::map_data::{
    parse_map_lt_region_index, MapList, ObstacleKind, ObstacleShape, RegionData, WorFile,
};
use jx2_vfs::{hash_bytes, PakArchive};
use std::path::Path;

const MAPS_PAK_PATH: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data\maps.pak";
const MAPS_S_PAK_PATH: &str = r"D:\Games\Volam\Dev2021\GameServer2021\data\maps_s.pak";

#[test]
fn test_read_real_map_list_and_quanzhou_wor() {
    if !Path::new(MAPS_PAK_PATH).exists() {
        eprintln!("Bỏ qua test vì không tìm thấy: {MAPS_PAK_PATH}");
        return;
    }

    let pak = PakArchive::open(MAPS_PAK_PATH).expect("Mở maps.pak thất bại");

    // 1. Đọc và phân tích \maps\map_list.ini
    let raw_map_list = pak
        .read_file(r"\maps\map_list.ini")
        .expect("Đọc map_list.ini thất bại");
    let map_list = MapList::parse(&raw_map_list).expect("Phân tích map_list.ini thất bại");

    assert!(!map_list.is_empty(), "map_list.ini không được rỗng");
    assert!(map_list.len() > 10, "map_list.ini phải có nhiều bản đồ");

    // Map 100: Tuyền Châu (江南区\泉州)
    let qz = map_list
        .get(100)
        .expect("Không tìm thấy Map 100 (Tuyền Châu)");
    assert_eq!(qz.id, 100);
    assert_eq!(qz.name_utf8, "Tuyền Châu");

    // 2. Đọc và phân tích \maps\江南区\泉州.wor
    let wor_path_bytes = qz.wor_file_path_bytes();
    let wor_hash = hash_bytes(&wor_path_bytes);
    let raw_wor = pak
        .read_file_by_hash(wor_hash)
        .expect("Đọc Tuyền Châu .wor thất bại");
    let wor = WorFile::parse(&raw_wor).expect("Phân tích .wor thất bại");

    assert_eq!(wor.rect_left, 76);
    assert_eq!(wor.rect_top, 85);
    assert_eq!(wor.rect_right, 105);
    assert_eq!(wor.rect_bottom, 102);
    assert_eq!(wor.region_width(), 30);
    assert_eq!(wor.region_height(), 18);
    assert_eq!(wor.total_regions(), 540);
    assert!(!wor.is_indoor);
    assert_eq!(wor.ambient_color, [255, 255, 255, 255]);

    // Kiểm tra vùng 80, 85 nằm trong bản đồ
    assert!(wor.contains_region(RegionCoord::new(80, 85)));
    assert!(wor.contains_region(RegionCoord::new(85, 88)));
    assert!(wor.contains_region(RegionCoord::new(90, 92)));

    // 3. Đọc và kiểm tra Region (80, 85)
    let r80_85_path = qz.region_c_path_bytes(80, 85);
    let r80_85_hash = hash_bytes(&r80_85_path);
    let raw_r80_85 = pak
        .read_file_by_hash(r80_85_hash)
        .expect("Đọc 080_Region_C.dat thất bại");
    let reg80_85 =
        RegionData::parse(RegionCoord::new(80, 85), &raw_r80_85).expect("Parse 80, 85 thất bại");

    assert!(!reg80_85.is_empty);
    assert_eq!(
        reg80_85.ground_tiles.len(),
        64,
        "Lưới 8x8 phải có đúng 64 ground tiles"
    );

    // 4. Đọc và kiểm tra Region (85, 88)
    let r85_88_path = qz.region_c_path_bytes(85, 88);
    let r85_88_hash = hash_bytes(&r85_88_path);
    let raw_r85_88 = pak
        .read_file_by_hash(r85_88_hash)
        .expect("Đọc 085_Region_C.dat thất bại");
    let reg85_88 =
        RegionData::parse(RegionCoord::new(85, 88), &raw_r85_88).expect("Parse 85, 88 thất bại");

    assert!(!reg85_88.is_empty);
    assert_eq!(reg85_88.ground_tiles.len(), 64);

    // 5. Đọc và kiểm tra Region (90, 92)
    let r90_92_path = qz.region_c_path_bytes(90, 92);
    let r90_92_hash = hash_bytes(&r90_92_path);
    let raw_r90_92 = pak
        .read_file_by_hash(r90_92_hash)
        .expect("Đọc 090_Region_C.dat thất bại");
    let reg90_92 =
        RegionData::parse(RegionCoord::new(90, 92), &raw_r90_92).expect("Parse 90, 92 thất bại");

    assert!(!reg90_92.is_empty);
    assert_eq!(reg90_92.ground_tiles.len(), 64);
    assert_eq!(
        reg90_92.ground_objects.len(),
        20,
        "Vùng 90, 92 có 20 ground overlay objects"
    );

    // Verify precomputed TileAtlasKey matches from_path_bytes for all parsed refs
    for tile in &reg90_92.ground_tiles {
        assert_eq!(
            tile.atlas_key,
            jx2_render::TileAtlasKey::from_path_bytes(&tile.spr_path_bytes, tile.frame_index)
        );
    }
    for obj in &reg90_92.ground_objects {
        assert_eq!(
            obj.atlas_key,
            jx2_render::TileAtlasKey::from_path_bytes(&obj.spr_path_bytes, obj.frame_index)
        );
    }
    for obj in &reg90_92.buildin_objects {
        assert_eq!(
            obj.atlas_key,
            jx2_render::TileAtlasKey::from_path_bytes(&obj.spr_path_bytes, obj.frame_index)
        );
    }
}

#[test]
fn test_compare_client_server_region_obstacles() {
    if !Path::new(MAPS_PAK_PATH).exists() || !Path::new(MAPS_S_PAK_PATH).exists() {
        eprintln!("Bỏ qua test vì không tìm thấy file PAK");
        return;
    }

    let pak_c = PakArchive::open(MAPS_PAK_PATH).expect("Mở maps.pak thất bại");
    let pak_s = PakArchive::open(MAPS_S_PAK_PATH).expect("Mở maps_s.pak thất bại");

    let raw_map_list_s = pak_s
        .read_file(r"\maps\map_list.ini")
        .expect("Đọc map_list.ini s");
    let map_list_s = MapList::parse(&raw_map_list_s).expect("Phân tích map_list.ini s");
    let raw_c = pak_c.read_file(r"\maps\map_list.ini").unwrap();
    let ml_c = MapList::parse(&raw_c).unwrap();
    let qz = ml_c.get(100).unwrap();
    let qz_s = map_list_s.get(100);
    assert!(qz_s.is_some());

    let wor_path = qz.wor_file_path_bytes();
    assert!(pak_s.contains_hash(hash_bytes(&wor_path)));

    let mut c_count = 0;
    let mut s_count = 0;
    let mut common_regions = Vec::new();
    for rx in 76..=105 {
        for ry in 85..=102 {
            let p_c = qz.region_c_path_bytes(rx, ry);
            let p_s = qz.region_s_path_bytes(rx, ry);
            let has_c = pak_c.contains_hash(hash_bytes(&p_c));
            let has_s = pak_s.contains_hash(hash_bytes(&p_s));
            if has_c {
                c_count += 1;
            }
            if has_s {
                s_count += 1;
            }
            if has_c && has_s {
                common_regions.push((rx, ry));
            }
        }
    }
    assert_eq!(c_count, 404);
    assert_eq!(s_count, 301);
    assert_eq!(common_regions.len(), 301);

    // Verify 100% obstacle and trap match across common regions
    for &(rx, ry) in &common_regions[..20] {
        let path_c = qz.region_c_path_bytes(rx, ry);
        let path_s = qz.region_s_path_bytes(rx, ry);

        let data_c = pak_c
            .read_file_by_hash(hash_bytes(&path_c))
            .expect("Read client region");
        let data_s = pak_s
            .read_file_by_hash(hash_bytes(&path_s))
            .expect("Read server region");

        let reg_c =
            RegionData::parse(RegionCoord::new(rx, ry), &data_c).expect("Parse client region");
        let reg_s =
            RegionData::parse(RegionCoord::new(rx, ry), &data_s).expect("Parse server region");

        // Section 0 Obstacle Matrix 16x32 must match 100%
        for x in 0..16 {
            for y in 0..32 {
                assert_eq!(
                    reg_c.obstacles[x][y],
                    reg_s.obstacles[x][y],
                    "Obstacle mismatch at region ({rx}, {ry}) cell ({x}, {y}): client={}, server={}",
                    reg_c.obstacles[x][y],
                    reg_s.obstacles[x][y]
                );
            }
        }

        // Section 1 Trap Matrix must match 100%
        assert_eq!(
            reg_c.traps, reg_s.traps,
            "Traps mismatch at region ({rx}, {ry})"
        );
    }
}

#[test]
fn test_real_quanzhou_obstacle_bitmask_decoding() {
    if !Path::new(MAPS_PAK_PATH).exists() {
        eprintln!("Skipping test because PAK not found: {MAPS_PAK_PATH}");
        return;
    }

    let pak = PakArchive::open(MAPS_PAK_PATH).expect("open maps.pak");
    let raw_map_list = pak
        .read_file(r"\maps\map_list.ini")
        .expect("read map_list.ini");
    let map_list = MapList::parse(&raw_map_list).expect("parse map_list.ini");
    let qz = map_list.get(100).expect("Map 100 (Quanzhou)");

    let raw_wor = pak
        .read_file_by_hash(hash_bytes(&qz.wor_file_path_bytes()))
        .expect("read Quanzhou .wor");
    let wor = WorFile::parse(&raw_wor).expect("parse Quanzhou .wor");

    let mut non_zero_cells = 0usize;
    let mut triangle_checked = false;

    for rx in wor.rect_left..=wor.rect_right {
        for ry in wor.rect_top..=wor.rect_bottom {
            let path = qz.region_c_path_bytes(rx, ry);
            let h = hash_bytes(&path);
            if !pak.contains_hash(h) {
                continue;
            }
            let raw_reg = pak.read_file_by_hash(h).expect("read Region_C.dat");
            let reg =
                RegionData::parse(RegionCoord::new(rx, ry), &raw_reg).expect("parse Region_C");

            for x in 0..16 {
                for y in 0..32 {
                    let raw = reg.obstacles[x][y];
                    if raw == 0 {
                        continue;
                    }
                    non_zero_cells += 1;

                    let n_kind = (raw >> 4) & 0x0F;
                    assert!(
                        n_kind <= 5,
                        "Unexpected nKind={n_kind} (raw=0x{raw:08x}) at ({rx},{ry}) cell ({x},{y})"
                    );

                    let kind = ObstacleKind::from_raw(raw);
                    assert!(
                        !matches!(kind, ObstacleKind::Other(_)),
                        "Unexpected ObstacleKind::Other for raw=0x{raw:08x} at ({rx},{ry}) cell ({x},{y})"
                    );

                    if (2..=5).contains(&n_kind) {
                        let shape = ObstacleShape::from_raw(raw);
                        let (blocked_corner, open_corner) = match shape {
                            ObstacleShape::LeftTop => ((0, 0), (31, 31)),
                            ObstacleShape::RightTop => ((31, 0), (0, 31)),
                            ObstacleShape::LeftBottom => ((0, 31), (31, 0)),
                            ObstacleShape::RightBottom => ((31, 31), (0, 0)),
                            ObstacleShape::Full => unreachable!(),
                        };

                        assert_eq!(
                            reg.get_obstacle_at_subcell(x, y, blocked_corner.0, blocked_corner.1),
                            kind
                        );
                        assert_eq!(
                            reg.get_obstacle_at_subcell(x, y, open_corner.0, open_corner.1),
                            ObstacleKind::None
                        );
                        triangle_checked = true;
                    }
                }
            }
        }
    }

    assert!(
        non_zero_cells > 0,
        "Expected non-zero obstacle cells in Map 100"
    );
    assert!(
        triangle_checked,
        "Expected at least one triangle obstacle cell (nKind 2..=5) in Map 100"
    );
}

#[test]
fn test_read_real_map_116_lt_region_index() {
    if !Path::new(MAPS_PAK_PATH).exists() {
        eprintln!("Skipping test because PAK not found: {MAPS_PAK_PATH}");
        return;
    }

    let pak = PakArchive::open(MAPS_PAK_PATH).expect("open maps.pak");
    let raw_map_list = pak
        .read_file(r"\maps\map_list.ini")
        .expect("read map_list.ini");
    let map_list = MapList::parse(&raw_map_list).expect("parse map_list.ini");
    let map_116 = map_list.get(116).expect("Map 116");

    let raw_wor = pak
        .read_file_by_hash(hash_bytes(&map_116.wor_file_path_bytes()))
        .expect("read Map 116 .wor");
    let wor = WorFile::parse(&raw_wor).expect("parse Map 116 .wor");
    assert_eq!(wor.rect_left, 98);

    let raw_ini = pak
        .read_file_by_hash(hash_bytes(&map_116.ini_file_path_bytes()))
        .expect("read Map 116 .ini");
    assert_eq!(parse_map_lt_region_index(&raw_ini), Some((96, 92)));
}
