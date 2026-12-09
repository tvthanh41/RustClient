use jx2_protocol::{
    C2sCommonInputString, C2sNotifyBig, C2sNotifyEnvelope, C2sPlayerSelectResult, ClientPacket,
    S2cCommonInputPrompt, S2cCountDownDialog,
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
        pages: Vec<String>,
        page_index: usize,
    },
}

/// Session-owned NPC dialogue state (`KUiMsgSel`, `KUiInformation2`, and `KUiCountDown`).
#[derive(Debug, Default, Clone)]
pub struct NpcDialogState {
    active: Option<ActiveNpcDialog>,
    last_talk_npc_id: Option<u32>,
    countdown: Option<CountDownDialogView>,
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
        if pages.is_empty() {
            self.active = None;
        } else {
            self.active = Some(ActiveNpcDialog::Talk {
                pages,
                page_index: 0,
            });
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
    }

    #[must_use]
    pub fn countdown_view(&self) -> Option<&CountDownDialogView> {
        self.countdown.as_ref()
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
            ActiveNpcDialog::Talk { pages, page_index } => Some(ActiveNpcDialogView::Talk {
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

    /// Advances an active `Talk` dialogue by one page, or closes silently on the final page.
    ///
    /// Returns `true` if another page remains open, `false` if closed or not in `Talk`.
    pub fn advance_talk(&mut self) -> bool {
        let should_close = match self.active.as_mut() {
            Some(ActiveNpcDialog::Talk { pages, page_index }) => {
                if *page_index + 1 < pages.len() {
                    *page_index += 1;
                    return true;
                }
                true
            }
            _ => false,
        };
        if should_close {
            self.active = None;
        }
        false
    }

    /// Closes active dialogue and countdown views locally with zero C2S packets (`0x0070c290`).
    pub fn close_local(&mut self) {
        self.active = None;
        self.countdown = None;
    }

    /// Clears all dialogue state including `last_talk_npc_id` (on map change, death, or role reset).
    pub fn clear_all(&mut self) {
        self.active = None;
        self.countdown = None;
        self.last_talk_npc_id = None;
    }
}
