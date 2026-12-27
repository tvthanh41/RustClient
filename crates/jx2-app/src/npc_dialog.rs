use jx2_protocol::{
    C2sCommonInputString, C2sCountDownChoice, C2sNotifyBig, C2sNotifyEnvelope,
    C2sPlayerSelectResult, C2sRandomTaskCallBack, ClientPacket, S2cCommonInputPrompt,
    S2cCountDownDialog,
};

/// Maximum Euclidean MPS distance (`0 <= dist < 0x400`) to initiate `C2S 0x23 cmd = 4` (`Talk`).
/// See `docs/evidence/npc-dialogue-and-input-contract.md` §1 (`z_unpacked.exe` `0x004a29c0`).
pub const NPC_TALK_RANGE_MPS: i32 = 1024;

/// Returns `true` when the Euclidean MPS distance between `from_mps` and `to_mps` is strictly
/// less than [`NPC_TALK_RANGE_MPS`] (`1024` MPS).
#[must_use]
pub const fn is_within_npc_talk_range(from_mps: (i32, i32), to_mps: (i32, i32)) -> bool {
    let dx = to_mps.0 as i64 - from_mps.0 as i64;
    let dy = to_mps.1 as i64 - from_mps.1 as i64;
    let limit = NPC_TALK_RANGE_MPS as i64;
    let dist_sq = (dx as i128) * (dx as i128) + (dy as i128) * (dy as i128);
    dist_sq < (limit as i128) * (limit as i128)
}

/// Wire reply routing for an active branching `Say` dialogue (`KUiMsgSel`).
/// See `docs/evidence/npc-dialogue-and-input-contract.md` §3 and Addendum (2026-12-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SayReplyMode {
    /// Standard `S2C 0x28` (`msg_type = 1`) -> `C2S 0x55/0x01` (`C2sNotifyBig::say_select`).
    Standard { dialog_param: u32 },
    /// Client-side extended `Say` (`is_ext = 1`) -> `C2S 0x65` (`C2sPlayerSelectResult`).
    Extended {
        param1: u32,
        param2: u32,
        param3: u32,
    },
}

/// Read-only view of an active NPC dialogue (`KUiMsgSel` `Say` or `KUiInformation2` `Talk`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveNpcDialogView {
    Say {
        speaker_npc_id: Option<u32>,
        portrait_spr: Option<String>,
        question: String,
        options: Vec<String>,
        selected_index: usize,
        scroll_row: usize,
    },
    Talk {
        pages: Vec<String>,
        page_index: usize,
    },
}

/// Read-only view of a decoded `S2C 0x7c` countdown choice prompt (`KUiCountDown`, `CDC 0x7e`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountDownDialogView {
    pub duration_or_flag: u16,
    pub callback_id: u32,
    pub question: String,
    pub options: Vec<String>,
}

/// Read-only view of an active `S2C 0x6c` string/number input modal (`KUiGetString`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommonInputView {
    StringPrompt {
        title: String,
        min_len: usize,
        max_len: usize,
        callback_id: u32,
    },
    NumberPrompt {
        title: String,
        min_val: i32,
        max_val: i32,
        callback_id: u32,
    },
}

impl CommonInputView {
    /// Builds a [`CommonInputView`] from a decoded `S2C 0x6c` (`S2cCommonInputPrompt`) packet.
    #[must_use]
    pub fn from_packet(pkt: &S2cCommonInputPrompt) -> Self {
        if pkt.is_number() {
            let min_val = pkt.min_len_or_val;
            let max_val = pkt.max_len_or_val.max(min_val);
            Self::NumberPrompt {
                title: pkt.title.clone(),
                min_val,
                max_val,
                callback_id: pkt.callback_id,
            }
        } else {
            let min_len = usize::try_from(pkt.min_len_or_val.max(0))
                .unwrap_or(0)
                .min(C2sCommonInputString::MAX_TEXT_BYTES);
            let raw_max = usize::try_from(pkt.max_len_or_val.max(0))
                .unwrap_or(C2sCommonInputString::MAX_TEXT_BYTES);
            let max_len = if raw_max == 0 {
                C2sCommonInputString::MAX_TEXT_BYTES
            } else {
                raw_max.min(C2sCommonInputString::MAX_TEXT_BYTES)
            }
            .max(min_len);
            Self::StringPrompt {
                title: pkt.title.clone(),
                min_len,
                max_len,
                callback_id: pkt.callback_id,
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ActiveNpcDialog {
    Say {
        speaker_npc_id: Option<u32>,
        portrait_spr: Option<String>,
        question: String,
        options: Vec<String>,
        selected_index: usize,
        scroll_row: usize,
        reply_mode: SayReplyMode,
    },
    Talk {
        speaker_npc_id: Option<u32>,
        portrait_spr: Option<String>,
        pages: Vec<String>,
        dw_param: u32,
        b_callback: u8,
        b_callback_sent: bool,
        page_index: usize,
    },
}

/// Session-owned NPC dialogue state (`KUiMsgSel`, `KUiInformation2`, and `KUiCountDown`).
#[derive(Debug, Default, Clone)]
pub struct NpcDialogState {
    active: Option<ActiveNpcDialog>,
    last_talk_npc_id: Option<u32>,
    countdown: Option<CountDownDialogView>,
    countdown_elapsed_ms: u64,
}

impl NpcDialogState {
    #[must_use]
    pub fn last_talk_npc_id(&self) -> Option<u32> {
        self.last_talk_npc_id
    }

    pub fn set_last_talk_npc_id(&mut self, npc_dw_id: Option<u32>) {
        self.last_talk_npc_id = npc_dw_id;
    }

    /// Opens a standard branching `Say` dialogue (`S2C 0x28` `msg_type = 1`).
    pub fn open_say_standard(
        &mut self,
        speaker_npc_id: Option<u32>,
        portrait_spr: Option<String>,
        dialog_param: u32,
        question: String,
        options: Vec<String>,
    ) {
        self.active = Some(ActiveNpcDialog::Say {
            speaker_npc_id,
            portrait_spr,
            question,
            options,
            selected_index: 0,
            scroll_row: 0,
            reply_mode: SayReplyMode::Standard { dialog_param },
        });
    }

    /// Opens an extended `Say` dialogue (`is_ext = 1`, emits `C2S 0x65` on confirmation).
    #[allow(clippy::too_many_arguments)]
    pub fn open_say_extended(
        &mut self,
        speaker_npc_id: Option<u32>,
        portrait_spr: Option<String>,
        param1: u32,
        param2: u32,
        param3: u32,
        question: String,
        options: Vec<String>,
    ) {
        self.active = Some(ActiveNpcDialog::Say {
            speaker_npc_id,
            portrait_spr,
            question,
            options,
            selected_index: 0,
            scroll_row: 0,
            reply_mode: SayReplyMode::Extended {
                param1,
                param2,
                param3,
            },
        });
    }

    /// Opens a sequential `Talk` page dialogue (`S2C 0x28` `msg_type = 0`).
    pub fn open_talk(&mut self, pages: Vec<String>) {
        self.open_talk_with_portrait(None, None, pages);
    }

    /// Opens a sequential `Talk` dialogue (`KUiInformation2`) with speaker portrait and zeroed callback metadata.
    pub fn open_talk_with_portrait(
        &mut self,
        speaker_npc_id: Option<u32>,
        portrait_spr: Option<String>,
        pages: Vec<String>,
    ) {
        self.open_talk_extended(speaker_npc_id, portrait_spr, pages, 0, 0);
    }

    /// Opens a sequential `Talk` dialogue (`S2C 0x28` `msg_type = 0`, `0x004be830`) with callback metadata.
    /// See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §2.
    pub fn open_talk_extended(
        &mut self,
        speaker_npc_id: Option<u32>,
        portrait_spr: Option<String>,
        pages: Vec<String>,
        dw_param: u32,
        b_callback: u8,
    ) {
        if pages.is_empty() {
            self.active = None;
        } else {
            self.active = Some(ActiveNpcDialog::Talk {
                speaker_npc_id,
                portrait_spr,
                pages,
                dw_param,
                b_callback,
                b_callback_sent: false,
                page_index: 0,
            });
        }
    }

    #[must_use]
    pub fn talk_portrait_spr(&self) -> Option<&str> {
        match self.active.as_ref() {
            Some(ActiveNpcDialog::Talk { portrait_spr, .. }) => portrait_spr.as_deref(),
            _ => None,
        }
    }

    #[must_use]
    pub fn talk_speaker_npc_id(&self) -> Option<u32> {
        match self.active.as_ref() {
            Some(ActiveNpcDialog::Talk { speaker_npc_id, .. }) => *speaker_npc_id,
            _ => None,
        }
    }

    /// Stores a decoded `S2C 0x7c` countdown choice prompt locally without misrouting to `C2S 0x65`.
    pub fn on_countdown_dialog(&mut self, pkt: &S2cCountDownDialog) {
        self.countdown = Some(CountDownDialogView {
            duration_or_flag: pkt.duration_or_flag,
            callback_id: pkt.callback_id,
            question: pkt.question.clone(),
            options: pkt.options.clone(),
        });
        self.countdown_elapsed_ms = 0;
    }

    #[must_use]
    pub fn countdown_view(&self) -> Option<&CountDownDialogView> {
        self.countdown.as_ref()
    }

    /// Returns remaining milliseconds for an active `S2C 0x7c` countdown dialog (`duration_or_flag` in seconds, `0x006558c0`).
    /// See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §6.
    #[must_use]
    pub fn remaining_ms(&self) -> Option<u64> {
        let view = self.countdown.as_ref()?;
        let total_ms = u64::from(view.duration_or_flag).saturating_mul(1000);
        Some(total_ms.saturating_sub(self.countdown_elapsed_ms))
    }

    /// Advances the active countdown timer; on expiry closes locally with 0 C2S bytes (`0x006555c0(0)`).
    pub fn tick_countdown(&mut self, dt_ms: u64) -> bool {
        let Some(view) = self.countdown.as_ref() else {
            return false;
        };
        let total_ms = u64::from(view.duration_or_flag).saturating_mul(1000);
        if total_ms == 0 {
            return false;
        }
        self.countdown_elapsed_ms = self.countdown_elapsed_ms.saturating_add(dt_ms);
        if self.countdown_elapsed_ms >= total_ms {
            self.countdown = None;
            self.countdown_elapsed_ms = 0;
            return true;
        }
        false
    }

    /// Confirms `FirstBtn` (`choice = 1`) or `BtnClose` (`choice = 0`) once, emitting 6-byte `C2S 0x53` (`0x0041b164`).
    pub fn confirm_countdown_choice(&mut self, choice: u8) -> Option<ClientPacket> {
        let view = self.countdown.take()?;
        self.countdown_elapsed_ms = 0;
        Some(ClientPacket::CountDownChoice(C2sCountDownChoice {
            choice,
            param: view.callback_id,
        }))
    }

    /// Cancels an active countdown dialog locally with zero C2S bytes.
    pub fn cancel_countdown_local(&mut self) {
        self.countdown = None;
        self.countdown_elapsed_ms = 0;
    }

    /// Builds `C2S 0x4a` (`RandomTaskCallBack`, Fixed 9 B) for repeatable task prompt callbacks.
    #[must_use]
    #[allow(dead_code)] // TODO(FEAT-23-STAGE2): wire into GameSession random task prompt reply
    pub fn build_random_task_callback(task_id: u32, param1: u32) -> ClientPacket {
        ClientPacket::RandomTaskCallBack(C2sRandomTaskCallBack::new(task_id, param1))
    }

    #[must_use]
    pub fn view(&self) -> Option<ActiveNpcDialogView> {
        match self.active.as_ref()? {
            ActiveNpcDialog::Say {
                speaker_npc_id,
                portrait_spr,
                question,
                options,
                selected_index,
                scroll_row,
                ..
            } => Some(ActiveNpcDialogView::Say {
                speaker_npc_id: *speaker_npc_id,
                portrait_spr: portrait_spr.clone(),
                question: question.clone(),
                options: options.clone(),
                selected_index: *selected_index,
                scroll_row: *scroll_row,
            }),
            ActiveNpcDialog::Talk {
                pages, page_index, ..
            } => Some(ActiveNpcDialogView::Talk {
                pages: pages.clone(),
                page_index: *page_index,
            }),
        }
    }

    /// Moves the highlighted option index for an active `Say` dialogue, clamping to `0..options.len()`.
    pub fn move_selection(&mut self, delta: isize) -> Option<usize> {
        let Some(ActiveNpcDialog::Say {
            options,
            selected_index,
            ..
        }) = self.active.as_mut()
        else {
            return None;
        };
        if options.is_empty() {
            return None;
        }
        let max_idx = options.len() - 1;
        *selected_index = selected_index.saturating_add_signed(delta).min(max_idx);
        Some(*selected_index)
    }

    /// Stores the first visible option row of an active `Say` dialogue, clamped to the last option.
    pub fn set_scroll_row(&mut self, row: usize) -> Option<usize> {
        let Some(ActiveNpcDialog::Say {
            options,
            scroll_row,
            ..
        }) = self.active.as_mut()
        else {
            return None;
        };
        let last = options.len().checked_sub(1)?;
        *scroll_row = row.min(last);
        Some(*scroll_row)
    }

    /// Confirms option `index` on an active `Say` dialogue, closing it and returning the reply packet.
    pub fn confirm_option(&mut self, index: usize) -> Option<ClientPacket> {
        let ActiveNpcDialog::Say {
            options,
            reply_mode,
            ..
        } = self.active.as_ref()?
        else {
            return None;
        };
        let selected_text = options.get(index)?;
        let packet = match *reply_mode {
            SayReplyMode::Standard { dialog_param } => {
                let select_index = u32::try_from(index).ok()?;
                ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::say_select(
                    select_index,
                    dialog_param,
                )))
            }
            SayReplyMode::Extended {
                param1,
                param2,
                param3,
            } => {
                let select_index = u8::try_from(index).ok()?;
                let mut payload = jx2_data::utf8_to_tcvn3(selected_text);
                payload.push(0);
                ClientPacket::PlayerSelectResult(C2sPlayerSelectResult::new(
                    select_index,
                    param1,
                    param2,
                    param3,
                    payload,
                ))
            }
        };
        self.active = None;
        Some(packet)
    }

    /// Advances an active `Talk` dialogue by one page, or closes on the final page.
    /// When `b_callback == 1`, emits one-shot 10-byte `C2S 0x55/0x01` (`param1 = 0`, `param2 = dw_param`,
    /// `0x00650900 -> OperationRequest(0x14) -> 0x004bf1e0`). Normal closes emit `None`.
    pub fn advance_talk_packet(&mut self) -> (bool, Option<ClientPacket>) {
        let mut callback_pkt = None;
        let should_close = match self.active.as_mut() {
            Some(ActiveNpcDialog::Talk {
                pages,
                dw_param,
                b_callback,
                b_callback_sent,
                page_index,
                ..
            }) => {
                if *page_index + 1 < pages.len() {
                    *page_index += 1;
                    return (true, None);
                }
                if *b_callback == 1 && !*b_callback_sent {
                    *b_callback_sent = true;
                    callback_pkt = Some(ClientPacket::Notify(C2sNotifyEnvelope::Big(
                        C2sNotifyBig::say_select(0, *dw_param),
                    )));
                }
                true
            }
            _ => false,
        };
        if should_close {
            self.active = None;
        }
        (false, callback_pkt)
    }

    /// Advances an active `Talk` dialogue by one page, or closes on the final page.
    pub fn advance_talk(&mut self) -> bool {
        self.advance_talk_packet().0
    }

    /// Closes active dialogue and countdown views locally with zero C2S packets (`0x0070c290`).
    pub fn close_local(&mut self) {
        self.active = None;
        self.cancel_countdown_local();
    }

    /// Clears all dialogue state including `last_talk_npc_id` (on map change, death, or role reset).
    pub fn clear_all(&mut self) {
        self.active = None;
        self.countdown = None;
        self.countdown_elapsed_ms = 0;
        self.last_talk_npc_id = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_timer_expiry_choice_and_local_cancel() {
        let mut state = NpcDialogState::default();
        let pkt = S2cCountDownDialog::new(
            5,
            0x1234_5678,
            "Accept challenge (%d)?",
            vec!["Yes".to_string(), "No".to_string()],
        );
        state.on_countdown_dialog(&pkt);
        assert_eq!(state.remaining_ms(), Some(5_000));

        assert!(!state.tick_countdown(2_000));
        assert_eq!(state.remaining_ms(), Some(3_000));

        // Expiry closes locally with 0 C2S bytes.
        assert!(state.tick_countdown(3_000));
        assert!(state.countdown_view().is_none());
        assert_eq!(state.remaining_ms(), None);
        assert_eq!(state.confirm_countdown_choice(1), None);

        // Explicit choice = 1 (FirstBtn) once.
        state.on_countdown_dialog(&pkt);
        let choice_pkt = state
            .confirm_countdown_choice(1)
            .expect("confirm emits C2S 0x53");
        assert_eq!(
            choice_pkt,
            ClientPacket::CountDownChoice(C2sCountDownChoice {
                choice: 1,
                param: 0x1234_5678,
            })
        );
        assert!(state.countdown_view().is_none());
        assert_eq!(state.confirm_countdown_choice(0), None);

        // Explicit choice = 0 (BtnClose) once.
        state.on_countdown_dialog(&pkt);
        let close_pkt = state
            .confirm_countdown_choice(0)
            .expect("close emits C2S 0x53");
        assert_eq!(
            close_pkt,
            ClientPacket::CountDownChoice(C2sCountDownChoice {
                choice: 0,
                param: 0x1234_5678,
            })
        );
        assert_eq!(state.confirm_countdown_choice(0), None);

        // duration_or_flag == 0 never auto-expires.
        let zero_pkt = S2cCountDownDialog::new(
            0,
            0x1234_5678,
            "Infinite?",
            vec!["Yes".to_string(), "No".to_string()],
        );
        state.on_countdown_dialog(&zero_pkt);
        assert!(!state.tick_countdown(10_000));
        assert!(state.countdown_view().is_some());

        // Local cancel clears with 0 packets.
        state.on_countdown_dialog(&pkt);
        state.cancel_countdown_local();
        assert!(state.countdown_view().is_none());
        assert_eq!(state.remaining_ms(), None);
    }

    #[test]
    fn talk_with_portrait_preserves_view_and_random_task_callback() {
        let mut state = NpcDialogState::default();
        state.open_talk_with_portrait(
            Some(99),
            Some(r"\spr\ui3\portrait\elder.spr".to_string()),
            vec!["Page 1".to_string(), "Page 2".to_string()],
        );
        assert_eq!(state.talk_speaker_npc_id(), Some(99));
        assert_eq!(
            state.talk_portrait_spr(),
            Some(r"\spr\ui3\portrait\elder.spr")
        );
        assert_eq!(
            state.view(),
            Some(ActiveNpcDialogView::Talk {
                pages: vec!["Page 1".to_string(), "Page 2".to_string()],
                page_index: 0,
            })
        );
        assert!(state.advance_talk());
        assert!(!state.advance_talk());
        assert_eq!(state.talk_portrait_spr(), None);

        let cb = NpcDialogState::build_random_task_callback(42, 7);
        assert_eq!(
            cb,
            ClientPacket::RandomTaskCallBack(C2sRandomTaskCallBack::new(42, 7))
        );
    }
}
