use std::collections::{BTreeMap, BTreeSet};

use crate::catalog::{GTaskConditionEntry, QuestCatalog, RandomTaskKind};
use crate::view::{
    AcceptableQuestView, QuestEntryView, QuestFamily, QuestLogView, QuestStatus, QuestStepProgress,
    QuestStepView, QuestTargetProgress, QuestTaskCanView,
};

// See docs/evidence/quest-log-screen-contract.md §4 and quest-markers-and-crossmap-seam.md §1.
const TASK_VALUE_SLOTS: u32 = 0x1_0000;
const MAIN_EVENT_MAX_ID: u16 = 2050;
const MAIN_EVENT_EXCLUDED_START: u16 = 301;
const MAIN_EVENT_EXCLUDED_END: u16 = 360;
const SUB_EVENT_WORD_START: u16 = 0x803;
const SUB_EVENT_WORD_END: u16 = 0x9f7;
const REPEATABLE_COUNT_ID: u16 = 300;
const REPEATABLE_BASES: [u16; 3] = [0x151, 0x155, 0x159];
const GTASK_SLOT_MIN: u32 = 1;
const GTASK_SLOT_MAX: u32 = 1023;
const GTASK_FINISHED_MAX_ID: u16 = 0x4d8;
const GTASK_FINISHED_BASE_SLOT: u16 = 3008;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskWriteResult {
    Applied { sync_to_server: bool },
    OutOfRange,
    AccessDenied,
    ClientModifyForbidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum TaskClearPeriod {
    Daily = 1,
    Weekly = 2,
    Monthly = 3,
}

/// Live player snapshot for evaluating all 14 `gtask_condition.txt` (`0x0f584165`) kinds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerConditionContext {
    pub level: i32,
    pub reborn_count: i32,
    pub meridian_level: i32,
    pub sex: i32,
    pub money: i64,
    pub exp: i64,
    pub jun_gong: i32,
    pub route_id: i32,
    pub item_counts: BTreeMap<(i32, i32, i32), i32>,
    pub kill_counts: BTreeMap<String, i32>,
}

impl PlayerConditionContext {
    #[must_use]
    pub fn with_level(level: i32) -> Self {
        Self {
            level,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn item_count(&self, g: i32, d: i32, p: i32) -> i32 {
        self.item_counts.get(&(g, d, p)).copied().unwrap_or(0)
    }

    #[must_use]
    pub fn kill_count(&self, npc_name: &str) -> i32 {
        self.kill_counts.get(npc_name.trim()).copied().unwrap_or(0)
    }
}

fn compare_op(actual: i32, target: i32, op: &str) -> bool {
    match op.trim() {
        "1" => actual == target,
        "2" => actual != target,
        "" | "3" => actual >= target,
        "4" => actual > target,
        "5" => actual <= target,
        "6" => actual < target,
        _ => actual == target,
    }
}

/// Evaluates one `gtask_condition.txt` (`0x0f584165`, loader `0x004c0fc3`) row against `store` + `ctx`.
/// `Script` and `ExTask` return `false` (server-authoritative).
#[must_use]
pub fn evaluate_gtask_condition(
    cond: &GTaskConditionEntry,
    store: &QuestStore,
    ctx: &PlayerConditionContext,
) -> bool {
    match cond.kind.as_str() {
        "Lv" => {
            ctx.level >= cond.value_i32(0)
                && (cond.value_str(1).is_empty() || ctx.reborn_count >= cond.value_i32(1))
        }
        "Item" => {
            ctx.item_count(cond.value_i32(0), cond.value_i32(1), cond.value_i32(2))
                >= cond.value_i32(3)
        }
        "Killer" => {
            !cond.value_str(0).is_empty() && ctx.kill_count(cond.value_str(0)) >= cond.value_i32(1)
        }
        "Tv" => u16::try_from(cond.value_i32(0))
            .is_ok_and(|id| compare_op(store.task_value(id), cond.value_i32(1), cond.value_str(2))),
        "TaskID" => u16::try_from(cond.value_i32(0)).is_ok_and(|id| match cond.value_str(1) {
            "" | "1" => store.is_gtask_finished(id),
            "0" => !store.is_gtask_finished(id) && !store.is_gtask_active(id),
            _ => store.is_gtask_active(id),
        }),
        "Meridian" => compare_op(ctx.meridian_level, cond.value_i32(0), cond.value_str(1)),
        "Reborn" => compare_op(ctx.reborn_count, cond.value_i32(0), cond.value_str(1)),
        "Sex" => ctx.sex == cond.value_i32(0),
        "Money" => ctx.money >= cond.value_i64(0),
        "Exp" => ctx.exp >= cond.value_i64(0),
        "JunGong" => ctx.jun_gong >= cond.value_i32(0),
        "CheckPlayerRoute" => ctx.route_id == cond.value_i32(0),
        "Script" | "ExTask" => false,
        _ => false,
    }
}

#[derive(Debug, Clone)]
struct LiveProgressEntry {
    progress: QuestTargetProgress,
    seq: u64,
}

#[derive(Debug, Clone, Default)]
pub struct QuestStore {
    task_values: BTreeMap<u16, i32>,
    /// Active `(category, slot_id)` -> monotonic sequence number when activated.
    gtask_active: BTreeMap<(u16, u16), u64>,
    live_progress: BTreeMap<u32, LiveProgressEntry>,
    next_seq: u64,
}

impl QuestStore {
    pub fn set_task_value(&mut self, task_id: u32, value: i32) {
        if task_id >= TASK_VALUE_SLOTS {
            return;
        }
        let key = task_id as u16;
        if value == 0 {
            self.task_values.remove(&key);
        } else {
            self.task_values.insert(key, value);
        }
    }

    /// Enforces `\settings\player\taskid_status.txt` `AccessCode` and `ClientModify` rules.
    pub fn set_task_value_checked(
        &mut self,
        catalog: &QuestCatalog,
        task_id: u32,
        value: i32,
        access_code: i32,
        is_client_request: bool,
    ) -> TaskWriteResult {
        if task_id >= TASK_VALUE_SLOTS {
            return TaskWriteResult::OutOfRange;
        }
        let key = task_id as u16;
        match catalog.task_id_status(key) {
            Some(status) => {
                if status.access_code != access_code {
                    return TaskWriteResult::AccessDenied;
                }
                if is_client_request && status.client_modify == 0 {
                    return TaskWriteResult::ClientModifyForbidden;
                }
            }
            None => {
                if access_code != 0 {
                    return TaskWriteResult::AccessDenied;
                }
                if is_client_request {
                    return TaskWriteResult::ClientModifyForbidden;
                }
            }
        }
        self.set_task_value(task_id, value);
        TaskWriteResult::Applied {
            sync_to_server: is_client_request,
        }
    }

    /// Clears all non-zero task values whose `taskid_status.txt` `ClearFlag` matches `period`.
    pub fn clear_by_period(&mut self, catalog: &QuestCatalog, period: TaskClearPeriod) -> usize {
        let target_flag = period as i32;
        let to_clear: Vec<u16> = self
            .task_values
            .keys()
            .copied()
            .filter(|&id| {
                catalog
                    .task_id_status(id)
                    .is_some_and(|status| status.clear_flag == target_flag)
            })
            .collect();
        for id in &to_clear {
            self.task_values.remove(id);
        }
        to_clear.len()
    }

    /// Clears all non-zero task values whose `RecycleVersion` exceeds `current_version`.
    pub fn apply_recycle_version(&mut self, catalog: &QuestCatalog, current_version: i32) -> usize {
        let to_clear: Vec<u16> = self
            .task_values
            .keys()
            .copied()
            .filter(|&id| {
                catalog.task_id_status(id).is_some_and(|status| {
                    status.recycle_version > 0 && status.recycle_version > current_version
                })
            })
            .collect();
        for id in &to_clear {
            self.task_values.remove(id);
        }
        to_clear.len()
    }

    #[must_use]
    pub fn task_value(&self, task_id: u16) -> i32 {
        self.task_values.get(&task_id).copied().unwrap_or(0)
    }

    pub fn set_gtask_state(&mut self, category: u16, slot_id: u32, state_flag: u16) {
        if !(GTASK_SLOT_MIN..=GTASK_SLOT_MAX).contains(&slot_id) {
            return;
        }
        let key = (category, slot_id as u16);
        if state_flag != 0 {
            self.gtask_active.entry(key).or_insert_with(|| {
                self.next_seq = self.next_seq.saturating_add(1);
                self.next_seq
            });
        } else {
            self.gtask_active.remove(&key);
            if self.gtask_active.is_empty() {
                self.live_progress.clear();
            }
        }
    }

    /// Prunes live progress entries that no longer match any currently active GTask.
    pub fn prune_unmatched_progress(&mut self, catalog: &QuestCatalog) {
        self.live_progress.retain(|_, entry| {
            self.gtask_active
                .iter()
                .any(|(&(_, slot), &activated_seq)| {
                    entry.seq > activated_seq
                        && gtask_matches_progress(catalog, slot, &entry.progress.label)
                })
        });
    }

    #[must_use]
    pub fn is_gtask_active(&self, task_id: u16) -> bool {
        self.gtask_active.keys().any(|&(_, slot)| slot == task_id)
    }

    /// Updates live kill/collect progress from `S2C 0x98` or parsed `S2C 0x51` (`msg_id == 0x21`).
    pub fn update_target_progress(&mut self, label: &str, current: u16, target: u16) -> bool {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return false;
        }
        let clamped_current = if target > 0 {
            current.min(target)
        } else {
            current
        };
        let completed = target > 0 && clamped_current >= target;
        let normalized = trimmed.to_lowercase();
        let hash = jx2_vfs::hash_bytes(normalized.as_bytes());
        self.next_seq = self.next_seq.saturating_add(1);
        self.live_progress.insert(
            hash,
            LiveProgressEntry {
                progress: QuestTargetProgress {
                    label: trimmed.to_string(),
                    current: clamped_current,
                    target,
                    completed,
                },
                seq: self.next_seq,
            },
        );
        true
    }

    /// Parses `"<target> <cur>/<max>"` from `S2C 0x51` (`msg_id == 0x21`, `0x004eb470`).
    pub fn update_progress_text(&mut self, text: &str) -> bool {
        let trimmed = text.trim();
        let Some((label, ratio)) = trimmed.rsplit_once(char::is_whitespace) else {
            return false;
        };
        let Some((cur_str, max_str)) = ratio.split_once('/') else {
            return false;
        };
        let (Ok(cur), Ok(max)) = (cur_str.trim().parse::<u16>(), max_str.trim().parse::<u16>())
        else {
            return false;
        };
        self.update_target_progress(label, cur, max)
    }

    /// Tests GTask completion bitmask in `nSave[3008..=3047]` (`0x005475f0..0x0054769d`).
    #[must_use]
    pub fn is_gtask_finished(&self, gtask_id: u16) -> bool {
        if gtask_id == 0 || gtask_id > GTASK_FINISHED_MAX_ID {
            return false;
        }
        let quot = gtask_id / 31;
        let rem = gtask_id % 31;
        let (slot_off, bit) = if rem == 0 {
            (quot - 1, 30)
        } else {
            (quot, rem - 1)
        };
        let word = self.task_value(GTASK_FINISHED_BASE_SLOT + slot_off) as u32;
        ((word >> bit) & 1) != 0
    }

    pub fn clear(&mut self) {
        self.task_values.clear();
        self.gtask_active.clear();
        self.live_progress.clear();
        self.next_seq = 0;
    }

    #[must_use]
    pub fn project(&self, catalog: &QuestCatalog) -> QuestLogView {
        let mut entries = Vec::new();
        self.push_gtask_entries(catalog, &mut entries);
        self.push_main_event_entries(catalog, &mut entries);
        self.push_sub_event_entries(catalog, &mut entries);
        self.push_repeatable_entries(catalog, &mut entries);
        QuestLogView { entries }
    }

    /// Projects the `F11_left` category tree and `KUiTaskCan` acceptable / blocked quests.
    #[must_use]
    pub fn project_acceptable_quests(
        &self,
        catalog: &QuestCatalog,
        player_level: i32,
    ) -> QuestTaskCanView {
        self.project_acceptable_quests_with_context(
            catalog,
            &PlayerConditionContext::with_level(player_level),
        )
    }

    /// Projects `KUiTaskCan` quests by evaluating all `ex_conditions` against `ctx`.
    #[must_use]
    pub fn project_acceptable_quests_with_context(
        &self,
        catalog: &QuestCatalog,
        ctx: &PlayerConditionContext,
    ) -> QuestTaskCanView {
        let categories = catalog.f11_left_tree();
        let mut can_receive = Vec::new();
        let mut cannot_receive = Vec::new();

        let mut task_ids: BTreeSet<u16> = catalog.f11_right.keys().copied().collect();
        task_ids.extend(catalog.gtask_main.keys().copied());

        for task_id in task_ids {
            if self.is_gtask_active(task_id) || self.is_gtask_finished(task_id) {
                continue;
            }
            let detail = catalog.f11_right(task_id);
            let main = catalog.gtask_main(task_id);
            let mut required_level = detail.map(|d| d.level).unwrap_or(0);
            let mut all_conditions_met = true;
            if let Some(m) = main {
                for cond_id in &m.ex_conditions {
                    if let Some(cond) = catalog.gtask_condition(*cond_id) {
                        if cond.kind.eq_ignore_ascii_case("Lv") {
                            required_level = required_level.max(cond.value_i32(0));
                        }
                        if !evaluate_gtask_condition(cond, self, ctx) {
                            all_conditions_met = false;
                        }
                    }
                }
            }
            let level_blocked = required_level > 0 && ctx.level < required_level;
            let can_accept = !level_blocked && all_conditions_met;
            let name = main
                .filter(|m| !m.name.is_empty())
                .map(|m| m.name.clone())
                .or_else(|| {
                    catalog
                        .f11_left(detail.map(|d| d.mother_id).unwrap_or(0))
                        .map(|n| n.name.clone())
                })
                .unwrap_or_else(|| format!("GTask #{task_id}"));
            let entry = AcceptableQuestView {
                task_id,
                mother_id: detail.map(|d| d.mother_id).unwrap_or(0),
                name,
                from_npc: main.map(|m| m.from_npc.clone()).unwrap_or_default(),
                to_npc: main.map(|m| m.to_npc.clone()).unwrap_or_default(),
                level: required_level,
                target: detail.map(|d| d.target.clone()).unwrap_or_default(),
                description: catalog.gtask_description(task_id),
                prize_text: catalog.gtask_prize_summary(task_id),
                action_point: detail.and_then(|d| d.action_points.first().cloned()),
                can_accept,
                level_blocked,
            };
            if entry.can_accept {
                can_receive.push(entry);
            } else {
                cannot_receive.push(entry);
            }
        }

        QuestTaskCanView {
            categories,
            can_receive,
            cannot_receive,
        }
    }

    fn push_gtask_entries(&self, catalog: &QuestCatalog, entries: &mut Vec<QuestEntryView>) {
        for (&(cat, slot), &activated_seq) in &self.gtask_active {
            let main = catalog.gtask_main(slot);
            let title = main
                .filter(|m| !m.name.is_empty())
                .map(|m| m.name.clone())
                .unwrap_or_else(|| format!("TASK {cat}-{slot}"));
            let description = catalog.gtask_description(slot);
            let hint = catalog.gtask_hint(slot);
            let prize_text = catalog.gtask_prize_summary(slot);
            let action_point = catalog
                .f11_right(slot)
                .and_then(|detail| detail.action_points.first().cloned());
            let can_cancel = main.is_some_and(|m| m.can_cancel);
            let live_progress: Vec<QuestTargetProgress> = self
                .live_progress
                .values()
                .filter(|entry| {
                    entry.seq > activated_seq
                        && gtask_matches_progress(catalog, slot, &entry.progress.label)
                })
                .map(|entry| entry.progress.clone())
                .collect();
            let status = if live_progress.is_empty() {
                QuestStatus::Active
            } else if live_progress.iter().all(|p| p.completed) {
                QuestStatus::Completed
            } else {
                QuestStatus::InProgress
            };
            entries.push(QuestEntryView {
                steps: Vec::new(),
                family: QuestFamily::GTask,
                quest_id: (u32::from(cat) << 10) | u32::from(slot),
                task_value_id: None,
                title,
                description,
                hint,
                prize_text,
                action_point,
                can_cancel,
                live_progress,
                status,
                step: None,
            });
        }
    }

    fn push_main_event_entries(&self, catalog: &QuestCatalog, entries: &mut Vec<QuestEntryView>) {
        for (&id, &v) in self.task_values.range(0..=MAIN_EVENT_MAX_ID) {
            if v == 0 || (MAIN_EVENT_EXCLUDED_START..=MAIN_EVENT_EXCLUDED_END).contains(&id) {
                continue;
            }
            let (quest_id, title, description, hint, step, steps) =
                if let Some((task_id, current)) = catalog.legacy_task_step(id, v) {
                    let Some(def) = catalog.legacy_task_def(task_id) else {
                        continue;
                    };
                    let detail = catalog.legacy_task_detail(task_id);
                    let steps = detail
                        .filter(|_| current >= 0)
                        .map(|detail| {
                            detail
                                .steps
                                .range(0..=current)
                                .map(|(&index, text)| QuestStepView {
                                    index,
                                    text: text.clone(),
                                    is_current: index == current,
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    (
                        task_id,
                        def.name.clone(),
                        detail
                            .map(|detail| detail.brief.clone())
                            .unwrap_or_default(),
                        String::new(),
                        QuestStepProgress {
                            current,
                            finish: def.finish_step,
                        },
                        steps,
                    )
                } else {
                    let Some(def) = catalog.main_events.get(&id) else {
                        continue;
                    };
                    (
                        u32::from(id),
                        def.title.clone(),
                        catalog.main_event_desc(id).unwrap_or_default().to_string(),
                        catalog
                            .task_info(id, v)
                            .map(|entry| entry.task_info.clone())
                            .unwrap_or_default(),
                        QuestStepProgress {
                            current: v,
                            finish: def.finish_step,
                        },
                        Vec::new(),
                    )
                };
            let status = if step.finish > 0 && step.current == step.finish {
                QuestStatus::Completed
            } else {
                QuestStatus::InProgress
            };
            entries.push(QuestEntryView {
                family: QuestFamily::MainEvent,
                quest_id,
                task_value_id: Some(id),
                title,
                description,
                hint,
                prize_text: String::new(),
                action_point: None,
                can_cancel: false,
                live_progress: Vec::new(),
                status,
                step: Some(step),
                steps,
            });
        }
    }

    fn push_sub_event_entries(&self, catalog: &QuestCatalog, entries: &mut Vec<QuestEntryView>) {
        for (&w, &v) in self
            .task_values
            .range(SUB_EVENT_WORD_START..=SUB_EVENT_WORD_END)
        {
            if v == 0 {
                continue;
            }
            for j in (0..16u32).rev() {
                let state = ((v as u32) >> (j * 2)) & 0x3;
                if state == 0 {
                    continue;
                }
                let expanded =
                    ((u32::from(w) - u32::from(SUB_EVENT_WORD_START)) << 4) + (16 - j) + 0x802;
                let Some(sub) = catalog.sub_events.get(&expanded) else {
                    continue;
                };
                let description = if sub.event_id != 0 {
                    catalog
                        .main_event_desc(sub.event_id)
                        .unwrap_or_default()
                        .to_string()
                } else {
                    String::new()
                };
                entries.push(QuestEntryView {
                    steps: Vec::new(),
                    family: QuestFamily::SubEvent,
                    quest_id: expanded,
                    task_value_id: Some(w),
                    title: sub.description.clone(),
                    description,
                    hint: String::new(),
                    prize_text: String::new(),
                    action_point: None,
                    can_cancel: false,
                    live_progress: Vec::new(),
                    status: QuestStatus::Active,
                    step: None,
                });
            }
        }
    }

    fn push_repeatable_entries(&self, catalog: &QuestCatalog, entries: &mut Vec<QuestEntryView>) {
        let capacity = self.task_value(REPEATABLE_COUNT_ID).max(0) as usize
            + usize::from(self.task_value(0x159) != 0);
        let mut emitted = 0usize;
        for (n, &base) in REPEATABLE_BASES.iter().enumerate() {
            if emitted >= capacity {
                break;
            }
            let val0 = self.task_value(base);
            if val0 == 0 {
                continue;
            }
            let chain_id = u32::from(base);
            let (title, description, hint) = if let Some(chain) = catalog.repeatable_chain(chain_id)
            {
                (
                    chain.name.clone(),
                    chain.brief.clone(),
                    catalog
                        .repeatable_node_brief(chain_id, val0)
                        .unwrap_or_default()
                        .to_string(),
                )
            } else {
                let val1 = self.task_value(base + 1);
                let random_match = RandomTaskKind::from_type_id(val0).and_then(|kind| {
                    u32::try_from(val1)
                        .ok()
                        .and_then(|id| catalog.random_task(kind, id))
                });
                let event_match = match random_match {
                    Some(r) => r.event_id.and_then(|id| catalog.task_event(id)),
                    None => u32::try_from(val0)
                        .ok()
                        .and_then(|id| catalog.task_event(id)),
                };

                let title = random_match
                    .filter(|r| !r.title.is_empty())
                    .map(|r| r.title.clone())
                    .or_else(|| {
                        event_match
                            .filter(|e| !e.event_text.is_empty())
                            .map(|e| e.event_text.clone())
                    })
                    .unwrap_or_else(|| format!("Nhiệm vụ tuần hoàn #{}", n + 1));
                let description = random_match
                    .filter(|r| !r.task_text.is_empty())
                    .map(|r| r.task_text.clone())
                    .or_else(|| {
                        event_match
                            .filter(|e| !e.event_text.is_empty())
                            .map(|e| e.event_text.clone())
                    })
                    .unwrap_or_default();
                let hint = catalog
                    .task_info(base, val0)
                    .map(|entry| entry.task_info.clone())
                    .unwrap_or_default();
                (title, description, hint)
            };

            entries.push(QuestEntryView {
                steps: Vec::new(),
                family: QuestFamily::Repeatable,
                quest_id: chain_id,
                task_value_id: Some(base),
                title,
                description,
                hint,
                prize_text: String::new(),
                action_point: None,
                can_cancel: false,
                live_progress: Vec::new(),
                status: QuestStatus::Active,
                step: None,
            });
            emitted += 1;
        }
    }
}

fn gtask_matches_progress(catalog: &QuestCatalog, task_id: u16, label: &str) -> bool {
    let needle = label.trim().to_lowercase();
    if needle.is_empty() {
        return false;
    }
    let contains_needle = |haystack: &str| {
        let trimmed = haystack.trim();
        !trimmed.is_empty() && trimmed.to_lowercase().contains(&needle)
    };
    if let Some(main) = catalog.gtask_main(task_id) {
        for cond_id in &main.finish_conditions {
            if let Some(cond) = catalog.gtask_condition(*cond_id) {
                let target_indices: &[usize] = if cond.kind.eq_ignore_ascii_case("Killer") {
                    &[0, 5]
                } else if cond.kind.eq_ignore_ascii_case("Item") {
                    &[4, 5]
                } else {
                    &[5]
                };
                if target_indices
                    .iter()
                    .any(|&idx| contains_needle(&cond.values[idx]))
                {
                    return true;
                }
            }
        }
        if contains_needle(&main.name) {
            return true;
        }
    }
    if let Some(detail) = catalog.f11_right(task_id) {
        if contains_needle(&detail.target) || contains_needle(&detail.description) {
            return true;
        }
    }
    if let Some(dialog) = catalog.gtask_dialog(task_id) {
        if contains_needle(&dialog.description) {
            return true;
        }
    }
    false
}
