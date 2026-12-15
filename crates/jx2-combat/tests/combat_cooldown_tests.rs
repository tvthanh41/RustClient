use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_combat::{CombatCooldowns, SkillMutexTable};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), id));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn cooldown_deadline_and_linked_skill_share_readiness() {
    let ini = b"[SkillCDShare]\nSkillSet0=465,967\n";
    let mutex = SkillMutexTable::parse_ini(ini);

    assert_eq!(mutex.linked_cd_skills(465), &[967]);
    assert_eq!(mutex.linked_cd_skills(967), &[465]);
    assert_eq!(mutex.linked_cd_skills(26), &[] as &[u16]);

    let mut cooldowns = CombatCooldowns::default();
    assert_eq!(cooldowns.action_deadline(465), None);
    cooldowns.record_cooldown(465, 100, 0, 12, 0, 0);
    assert_eq!(cooldowns.action_deadline(465), Some(100));

    assert_eq!(cooldowns.remaining_ticks(465, 100, &mutex), 12);
    assert_eq!(cooldowns.cooldown_fraction(465, 100, &mutex), 1.0);

    assert_eq!(cooldowns.remaining_ticks(465, 106, &mutex), 6);
    assert_eq!(cooldowns.cooldown_fraction(465, 106, &mutex), 0.5);

    assert_eq!(cooldowns.remaining_ticks(465, 112, &mutex), 0);
    assert_eq!(cooldowns.cooldown_fraction(465, 112, &mutex), 0.0);

    // Linked skill 967 is blocked while 465 is on cooldown; unrelated skill 26 remains ready.
    assert_eq!(cooldowns.remaining_ticks(967, 106, &mutex), 6);
    assert_eq!(cooldowns.cooldown_fraction(967, 106, &mutex), 0.5);
    assert_eq!(cooldowns.remaining_ticks(26, 106, &mutex), 0);
    assert_eq!(cooldowns.cooldown_fraction(26, 106, &mutex), 0.0);

    // Arithmetic: trunc(base_delay * (100 + pct_modifier) / 100) + flat_adjust, clamped >= 0.
    // trunc(15 * (100 - 25) / 100) = trunc(1125 / 100) = 11; 11 + (-3) = 8.
    // With action_offset = 2, total duration from now_tick (200) to cooldown_deadline (210) is 10.
    cooldowns.clear();
    assert_eq!(cooldowns.action_deadline(465), None);
    cooldowns.record_cooldown(26, 200, 2, 15, -25, -3);
    assert_eq!(cooldowns.action_deadline(26), Some(202));
    assert_eq!(cooldowns.remaining_ticks(26, 200, &mutex), 10);
    assert_eq!(cooldowns.cooldown_fraction(26, 200, &mutex), 1.0);
    assert_eq!(cooldowns.remaining_ticks(26, 202, &mutex), 8);
    assert!((cooldowns.cooldown_fraction(26, 202, &mutex) - 0.8).abs() < 1e-6);
    assert_eq!(cooldowns.remaining_ticks(26, 205, &mutex), 5);
    assert_eq!(cooldowns.cooldown_fraction(26, 205, &mutex), 0.5);
    assert_eq!(cooldowns.remaining_ticks(26, 206, &mutex), 4);
    assert!((cooldowns.cooldown_fraction(26, 206, &mutex) - 0.4).abs() < 1e-6);
    assert_eq!(cooldowns.remaining_ticks(26, 210, &mutex), 0);
    assert_eq!(cooldowns.cooldown_fraction(26, 210, &mutex), 0.0);

    // Action-offset-only cooldown (action_offset > 0, delay == 0) sweeps over action_offset.
    cooldowns.record_cooldown(88, 300, 4, 0, 0, 0);
    assert_eq!(cooldowns.action_deadline(88), Some(304));
    assert_eq!(cooldowns.remaining_ticks(88, 300, &mutex), 4);
    assert_eq!(cooldowns.cooldown_fraction(88, 300, &mutex), 1.0);
    assert_eq!(cooldowns.remaining_ticks(88, 302, &mutex), 2);
    assert_eq!(cooldowns.cooldown_fraction(88, 302, &mutex), 0.5);
    assert_eq!(cooldowns.remaining_ticks(88, 304, &mutex), 0);
    assert_eq!(cooldowns.cooldown_fraction(88, 304, &mutex), 0.0);

    // Negative total delay clamps to 0 without panicking in cooldown_fraction.
    cooldowns.record_cooldown(77, 300, 0, 5, 0, -10);
    assert_eq!(cooldowns.action_deadline(77), Some(300));
    assert_eq!(cooldowns.remaining_ticks(77, 300, &mutex), 0);
    assert_eq!(cooldowns.cooldown_fraction(77, 300, &mutex), 0.0);
}

#[test]
fn skill_mutex_multi_set_dedup_and_from_vfs() {
    let ini = b"[SkillCDShare]\nSkillSet0=465,967\nSkillSet1=967,1001,465\n";
    let mutex = SkillMutexTable::parse_ini(ini);

    assert_eq!(mutex.linked_cd_skills(465), &[967, 1001]);
    assert_eq!(mutex.linked_cd_skills(967), &[465, 1001]);
    assert_eq!(mutex.linked_cd_skills(1001), &[967, 465]);

    // Missing skill_mutex.ini in VFS returns an empty table.
    let empty_dir = TempDirGuard::new("jx2_combat_mutex_empty");
    let empty_vfs = VirtualFileSystem::new(&empty_dir.path, FindFileMode::DiskFirst);
    let empty_table = SkillMutexTable::from_vfs(&empty_vfs).expect("missing file defaults cleanly");
    assert_eq!(empty_table.linked_cd_skills(465), &[] as &[u16]);

    // Existing \settings\skill\skill_mutex.ini in VFS is loaded and parsed.
    let vfs_dir = TempDirGuard::new("jx2_combat_mutex_vfs");
    let skill_dir = vfs_dir.path.join("settings").join("skill");
    fs::create_dir_all(&skill_dir).expect("create settings/skill dir");
    fs::write(
        skill_dir.join("skill_mutex.ini"),
        b"[SkillCDShare]\nSkillSet0=10,20\nSkillSet1=20,30\n",
    )
    .expect("write skill_mutex.ini");

    let vfs = VirtualFileSystem::new(&vfs_dir.path, FindFileMode::DiskFirst);
    let loaded = SkillMutexTable::from_vfs(&vfs).expect("load skill_mutex.ini from vfs");
    assert_eq!(loaded.linked_cd_skills(10), &[20]);
    assert_eq!(loaded.linked_cd_skills(20), &[10, 30]);
    assert_eq!(loaded.linked_cd_skills(30), &[20]);
}

#[test]
fn cooldown_progress_uses_max_deadline_linked_skill_and_clear_skill_ids() {
    let mutex = SkillMutexTable::parse_ini(b"[SkillCDShare]\nSkillSet0=465,967,968\n");
    let mut cooldowns = CombatCooldowns::default();

    // Ready skills report progress 1.0.
    assert_eq!(cooldowns.cooldown_progress(465, 100, &mutex), 1.0);

    // Record shorter cooldown on self (465: 100..110) and longer cooldown on linked skill (968: 100..120).
    // Max deadline (968: 100..120) must govern both remaining_ticks and cooldown_progress for 465 and 967.
    cooldowns.record_cooldown(465, 100, 0, 10, 0, 0);
    cooldowns.record_cooldown(967, 100, 0, 5, 0, 0);
    cooldowns.record_cooldown(968, 100, 0, 20, 0, 0);

    assert_eq!(cooldowns.remaining_ticks(465, 105, &mutex), 15);
    assert!((cooldowns.cooldown_progress(465, 105, &mutex) - 0.25).abs() < 1e-6);
    assert!((cooldowns.cooldown_progress(967, 110, &mutex) - 0.5).abs() < 1e-6);
    assert_eq!(cooldowns.cooldown_progress(465, 120, &mutex), 1.0);

    // When now_tick < start_tick (action_offset > 0), progress returns 1.0.
    cooldowns.record_cooldown(50, 200, 4, 10, 0, 0);
    assert_eq!(cooldowns.cooldown_progress(50, 202, &mutex), 1.0);
    assert!((cooldowns.cooldown_progress(50, 209, &mutex) - 0.5).abs() < 1e-6);

    // clear_skill_ids removes only the targeted IDs.
    cooldowns.clear_skill_ids([968, 465]);
    assert_eq!(cooldowns.remaining_ticks(465, 105, &mutex), 0);
    assert_eq!(cooldowns.cooldown_progress(465, 105, &mutex), 1.0);
    assert_eq!(cooldowns.remaining_ticks(50, 205, &mutex), 9);
}

#[test]
fn equipment_cooldown_attr_0x16f_instant_reset_and_0x14d_to_0x152_aggregation() {
    use jx2_combat::{
        aggregate_equipment_cooldown_adjustments, should_instant_reset_cooldown,
        CooldownEquipmentModifiers,
    };

    let mutex = SkillMutexTable::default();
    let mut cooldowns = CombatCooldowns::default();

    // attr 0x16f: chance in 1..=100 resets immediately when roll < chance.
    assert!(!should_instant_reset_cooldown(0, 0));
    assert!(!should_instant_reset_cooldown(101, 0));
    assert!(should_instant_reset_cooldown(35, 34));
    assert!(!should_instant_reset_cooldown(35, 35));

    let mods_reset = CooldownEquipmentModifiers {
        instant_reset_chance: 50,
        ..Default::default()
    };
    assert!(cooldowns.record_cooldown_with_equipment(110, 0, 100, 5, 90, 0, 0, &mods_reset, 10));
    assert_eq!(cooldowns.remaining_ticks(110, 100, &mutex), 0);
    assert_eq!(cooldowns.action_deadline(110), Some(100));

    // attr 0x14d..0x152: first matching skill_id subtracts signed low-16-bit delta.
    let mut mods = CooldownEquipmentModifiers {
        instant_reset_chance: 20,
        global_pct_modifier: -10,
        global_flat_reduction: 2,
        style10_flat_reduction: 4,
        skill_timing_adjust: 3,
        ..Default::default()
    };
    // Slot 1 matches skill 110 with -12 ticks; slot 2 also matches 110 but must be ignored (first-match wins).
    mods.skill_cd_reduction_slots[1] = (110_u32 << 16) | 12_u32;
    mods.skill_cd_reduction_slots[2] = (110_u32 << 16) | 50_u32;
    // Extension slot matches skill 110 with +5 ticks.
    mods.skill_cd_extension_slots[0] = (110_u32 << 16) | 5_u32;

    let (eff_pct, eff_flat) = aggregate_equipment_cooldown_adjustments(110, 10, 0, 0, &mods);
    assert_eq!(eff_pct, -10);
    // -3 (timing_adjust) - 12 (0x14d..0x152) + 5 (0x1ee..0x1f2) - 2 (0x96) - 4 (0x7c for style1==10) = -16
    assert_eq!(eff_flat, -16);

    // Base delay 100 * (100 - 10) / 100 = 90, + (-16) = 74 ticks after action_offset 5 -> deadline 179.
    assert!(!cooldowns.record_cooldown_with_equipment(110, 10, 100, 5, 100, 0, 0, &mods, 25));
    assert_eq!(cooldowns.remaining_ticks(110, 100, &mutex), 79);
}
