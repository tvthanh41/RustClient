use std::collections::BTreeMap;

use jx2_data::utf8_to_tcvn3;
use jx2_protocol::{C2sMailOperation, ClientPacket, S2cMailOperation};

use crate::view::{
    MailActionError, MailActionRequest, MailAttachmentItemView, MailBodyView, MailBoxKind,
    MailPanelView, MailSummaryView,
};

pub const MAIL_C2S_SUB_SEND: u8 = 0;
pub const MAIL_C2S_SUB_REQUEST_LIST: u8 = 4;
pub const MAIL_C2S_SUB_REQUEST_ONE: u8 = 6;
pub const MAIL_C2S_SUB_TAKE_ATTACHMENT: u8 = 7;
pub const MAIL_C2S_SUB_DELETE_ONE: u8 = 9;

pub const MAIL_S2C_SUB_SEND_RESULT: u8 = 1;
pub const MAIL_S2C_SUB_MAIL_BODY: u8 = 2;
pub const MAIL_S2C_SUB_MAIL_LIST: u8 = 3;
pub const MAIL_S2C_SUB_NEW_MAIL_ANNOUNCE: u8 = 5;
pub const MAIL_S2C_SUB_TAKE_ATTACHMENT_RESULT: u8 = 8;
pub const MAIL_S2C_SUB_DELETE_MAIL_RESULT: u8 = 10;

pub const MAX_MAIL_RECIPIENT_TCVN3_BYTES: usize = 31;
pub const MAX_MAIL_TITLE_TCVN3_BYTES: usize = 64;
pub const MAX_MAIL_CONTENT_TCVN3_BYTES: usize = 1024;

/// `S2C 0xa6 sub 1` — result of sending a mail (`z_unpacked.exe 0x004edaee`).
// TODO(FEAT-17-12): feed S2cMailEvent::from_wire into MailStore via GameSession.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cMailSendResult {
    pub recipient: String,
    pub result: u32,
    pub mail_guid_lo: u32,
    pub mail_guid_hi: u32,
}

/// `S2C 0xa6 sub 2` — full mail body & attachments (`z_unpacked.exe 0x004eda5a`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cMailBody {
    pub guid: u64,
    pub sender: String,
    pub recipient: String,
    pub title: String,
    pub content: String,
    pub silver_copper: u64,
    pub attachment_taken: bool,
    pub attachments: Vec<MailAttachmentItemView>,
    pub cost_copper: u32,
}

/// One summary entry inside `S2C 0xa6 sub 3`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cMailListEntry {
    pub guid: u64,
    pub mailbox: MailBoxKind,
    pub sender: String,
    pub recipient: String,
    pub title: String,
    pub read: bool,
    pub has_attachment: bool,
    pub attachment_taken: bool,
    pub silver_copper: u64,
    pub left_seconds: u32,
    pub mail_type: u8,
}

/// `S2C 0xa6 sub 3` — mail header list (`z_unpacked.exe 0x004eda11`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cMailList {
    pub entries: Vec<S2cMailListEntry>,
    pub replace_mailbox: Option<MailBoxKind>,
}

/// `S2C 0xa6 sub 5` — new mail arrival notification (`z_unpacked.exe 0x004eda2d`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cNewMailAnnounce {
    pub sender: String,
}

/// `S2C 0xa6 sub 8` — attachment claim result (`z_unpacked.exe 0x004eda76`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTakeOutAttachmentResult {
    pub item_or_sender: String,
    pub result: u32,
    pub mail_guid_lo: u32,
    pub mail_guid_hi: u32,
}

/// `S2C 0xa6 sub 10` — mail delete result (`z_unpacked.exe 0x004edab2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cDeleteMailResult {
    pub info: String,
    pub result: u32,
    pub mail_guid_lo: u32,
    pub mail_guid_hi: u32,
}

/// Typed `S2C 0xa6`-shaped mail event consumed by [`MailStore`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S2cMailEvent {
    SendMailResult(S2cMailSendResult),
    MailBody(S2cMailBody),
    MailList(S2cMailList),
    NewMailAnnounce(S2cNewMailAnnounce),
    TakeOutAttachmentResult(S2cTakeOutAttachmentResult),
    DeleteMailResult(S2cDeleteMailResult),
}

impl S2cMailEvent {
    /// Converts a decoded `S2C 0xa6` wire packet into a `MailStore` event where layout is verified.
    // TODO(FEAT-17-12): wire into `GameSession` and decode inner `0x455900`/`0x455b40` body/list records.
    #[must_use]
    pub fn from_wire(op: &S2cMailOperation) -> Option<Self> {
        match op {
            S2cMailOperation::SendResult {
                recipient,
                result,
                mail_guid_lo,
                mail_guid_hi,
            } => Some(Self::SendMailResult(S2cMailSendResult {
                recipient: recipient.clone(),
                result: *result,
                mail_guid_lo: *mail_guid_lo,
                mail_guid_hi: *mail_guid_hi,
            })),
            S2cMailOperation::NewMailAnnounce { sender } => {
                Some(Self::NewMailAnnounce(S2cNewMailAnnounce {
                    sender: sender.clone(),
                }))
            }
            S2cMailOperation::TakeOutAttachmentResult {
                item_or_sender,
                result,
                mail_guid_lo,
                mail_guid_hi,
            } => Some(Self::TakeOutAttachmentResult(S2cTakeOutAttachmentResult {
                item_or_sender: item_or_sender.clone(),
                result: *result,
                mail_guid_lo: *mail_guid_lo,
                mail_guid_hi: *mail_guid_hi,
            })),
            S2cMailOperation::DeleteMailResult {
                info,
                result,
                mail_guid_lo,
                mail_guid_hi,
            } => Some(Self::DeleteMailResult(S2cDeleteMailResult {
                info: info.clone(),
                result: *result,
                mail_guid_lo: *mail_guid_lo,
                mail_guid_hi: *mail_guid_hi,
            })),
            S2cMailOperation::MailBodyRaw { .. }
            | S2cMailOperation::MailListRaw { .. }
            | S2cMailOperation::NoOp { .. } => None,
        }
    }
}

/// Authoritative client store for inbox/outbox summaries, open mail bodies, attachments, and `C2S 0x69` intents.
#[derive(Debug, Clone, Default)]
pub struct MailStore {
    inbox: Vec<MailSummaryView>,
    outbox: Vec<MailSummaryView>,
    bodies: BTreeMap<u64, MailBodyView>,
    selected_guid: Option<u64>,
    new_mail_announced: bool,
    last_notice: Option<String>,
    epoch: u64,
}

impl MailStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn guid_to_parts(guid: u64) -> (u32, u32) {
        (guid as u32, (guid >> 32) as u32)
    }

    #[must_use]
    pub fn parts_to_guid(lo: u32, hi: u32) -> u64 {
        u64::from(lo) | (u64::from(hi) << 32)
    }

    pub fn clear(&mut self) {
        self.inbox.clear();
        self.outbox.clear();
        self.bodies.clear();
        self.selected_guid = None;
        self.new_mail_announced = false;
        self.last_notice = None;
        self.epoch = self.epoch.wrapping_add(1);
    }

    #[must_use]
    pub fn unread_count(&self) -> usize {
        self.inbox.iter().filter(|m| !m.read).count()
    }

    #[must_use]
    pub fn body(&self, guid: u64) -> Option<&MailBodyView> {
        self.bodies.get(&guid)
    }

    pub fn select_mail(&mut self, guid: Option<u64>) {
        self.selected_guid = guid;
        self.epoch = self.epoch.wrapping_add(1);
    }

    pub fn apply_mail_event(&mut self, event: &S2cMailEvent) {
        match event {
            S2cMailEvent::SendMailResult(res) => self.apply_send_mail_result(res),
            S2cMailEvent::MailBody(body) => self.apply_mail_body(body),
            S2cMailEvent::MailList(list) => self.apply_mail_list(list),
            S2cMailEvent::NewMailAnnounce(announce) => self.apply_new_mail_announce(announce),
            S2cMailEvent::TakeOutAttachmentResult(res) => {
                self.apply_take_out_attachment_result(res)
            }
            S2cMailEvent::DeleteMailResult(res) => self.apply_delete_mail_result(res),
        }
    }

    /// `S2C 0xa6 sub 1` (`SendMailResult`).
    pub fn apply_send_mail_result(&mut self, res: &S2cMailSendResult) {
        let guid = Self::parts_to_guid(res.mail_guid_lo, res.mail_guid_hi);
        if res.result == 0 {
            if guid != 0 && !self.outbox.iter().any(|m| m.guid == guid) {
                self.outbox.push(MailSummaryView {
                    guid,
                    guid_lo: res.mail_guid_lo,
                    guid_hi: res.mail_guid_hi,
                    mailbox: MailBoxKind::Outbox,
                    sender: String::new(),
                    recipient: res.recipient.clone(),
                    title: format!("Mail -> {}", res.recipient),
                    read: true,
                    has_attachment: false,
                    attachment_taken: true,
                    silver_copper: 0,
                    left_seconds: 0,
                    mail_type: 0,
                });
            }
            self.last_notice = Some(format!("Mail sent to {}", res.recipient));
        } else {
            self.last_notice = Some(format!(
                "SendMail to {} failed (code {})",
                res.recipient, res.result
            ));
        }
        self.epoch = self.epoch.wrapping_add(1);
    }

    /// `S2C 0xa6 sub 2` (`MailBody`).
    pub fn apply_mail_body(&mut self, body: &S2cMailBody) {
        let view = MailBodyView {
            guid: body.guid,
            sender: body.sender.clone(),
            recipient: body.recipient.clone(),
            title: body.title.clone(),
            content: body.content.clone(),
            silver_copper: body.silver_copper,
            attachment_taken: body.attachment_taken,
            attachments: body.attachments.clone(),
            cost_copper: body.cost_copper,
        };
        self.bodies.insert(body.guid, view);
        self.selected_guid = Some(body.guid);
        for entry in self.inbox.iter_mut().chain(self.outbox.iter_mut()) {
            if entry.guid == body.guid {
                entry.read = true;
                entry.attachment_taken = body.attachment_taken;
                entry.silver_copper = body.silver_copper;
            }
        }
        if self.unread_count() == 0 {
            self.new_mail_announced = false;
        }
        self.epoch = self.epoch.wrapping_add(1);
    }

    /// `S2C 0xa6 sub 3` (`MailList`).
    pub fn apply_mail_list(&mut self, list: &S2cMailList) {
        match list.replace_mailbox {
            Some(MailBoxKind::Inbox) => self.inbox.clear(),
            Some(MailBoxKind::Outbox) => self.outbox.clear(),
            None => {}
        }
        for entry in &list.entries {
            let (guid_lo, guid_hi) = Self::guid_to_parts(entry.guid);
            let summary = MailSummaryView {
                guid: entry.guid,
                guid_lo,
                guid_hi,
                mailbox: entry.mailbox,
                sender: entry.sender.clone(),
                recipient: entry.recipient.clone(),
                title: entry.title.clone(),
                read: entry.read,
                has_attachment: entry.has_attachment,
                attachment_taken: entry.attachment_taken,
                silver_copper: entry.silver_copper,
                left_seconds: entry.left_seconds,
                mail_type: entry.mail_type,
            };
            let target = match entry.mailbox {
                MailBoxKind::Inbox => &mut self.inbox,
                MailBoxKind::Outbox => &mut self.outbox,
            };
            if let Some(existing) = target.iter_mut().find(|m| m.guid == summary.guid) {
                *existing = summary;
            } else {
                target.push(summary);
            }
        }
        if self.unread_count() == 0 {
            self.new_mail_announced = false;
        }
        self.epoch = self.epoch.wrapping_add(1);
    }

    /// `S2C 0xa6 sub 5` (`NewMailAnnounce`).
    pub fn apply_new_mail_announce(&mut self, announce: &S2cNewMailAnnounce) {
        self.new_mail_announced = true;
        self.last_notice = if announce.sender.trim().is_empty() {
            Some("New mail arrived".to_owned())
        } else {
            Some(format!("New mail from {}", announce.sender))
        };
        self.epoch = self.epoch.wrapping_add(1);
    }

    /// `S2C 0xa6 sub 8` (`TakeOutAttachmentResult`).
    pub fn apply_take_out_attachment_result(&mut self, res: &S2cTakeOutAttachmentResult) {
        let guid = Self::parts_to_guid(res.mail_guid_lo, res.mail_guid_hi);
        if res.result == 0 {
            for entry in self.inbox.iter_mut().chain(self.outbox.iter_mut()) {
                if entry.guid == guid {
                    entry.attachment_taken = true;
                    entry.silver_copper = 0;
                }
            }
            if let Some(body) = self.bodies.get_mut(&guid) {
                body.attachment_taken = true;
                body.silver_copper = 0;
                body.attachments.clear();
            }
            self.last_notice = Some(format!("Claimed attachment ({})", res.item_or_sender));
        } else {
            self.last_notice = Some(format!("Claim attachment failed (code {})", res.result));
        }
        self.epoch = self.epoch.wrapping_add(1);
    }

    /// `S2C 0xa6 sub 10` (`DeleteMailResult`).
    pub fn apply_delete_mail_result(&mut self, res: &S2cDeleteMailResult) {
        let guid = Self::parts_to_guid(res.mail_guid_lo, res.mail_guid_hi);
        if res.result == 0 {
            self.inbox.retain(|m| m.guid != guid);
            self.outbox.retain(|m| m.guid != guid);
            self.bodies.remove(&guid);
            if self.selected_guid == Some(guid) {
                self.selected_guid = None;
            }
            if self.unread_count() == 0 {
                self.new_mail_announced = false;
            }
            self.last_notice = Some(format!("Deleted mail #{guid}"));
        } else {
            self.last_notice = Some(format!("Delete mail failed (code {})", res.result));
        }
        self.epoch = self.epoch.wrapping_add(1);
    }

    #[must_use]
    pub fn view(&self) -> MailPanelView {
        let open_body = self
            .selected_guid
            .and_then(|guid| self.bodies.get(&guid).cloned());
        MailPanelView {
            inbox: self.inbox.clone(),
            outbox: self.outbox.clone(),
            selected_guid: self.selected_guid,
            open_body,
            unread_count: self.unread_count(),
            new_mail_announced: self.new_mail_announced,
            last_notice: self.last_notice.clone(),
            epoch: self.epoch,
        }
    }

    /// Validates a [`MailActionRequest`] against local mail state and builds a `C2S 0x69` (`C2sMailOperation`).
    pub fn prepare_action(
        &mut self,
        req: &MailActionRequest,
        actor_name: &str,
    ) -> Result<C2sMailOperation, MailActionError> {
        match req {
            MailActionRequest::RequestList { last_guid } => {
                self.last_notice = Some("Requested mail list (C2S 0x69 sub 4)".to_owned());
                self.epoch = self.epoch.wrapping_add(1);
                Ok(Self::build_request_mail_list(*last_guid, actor_name))
            }
            MailActionRequest::ReadMail { guid } => {
                if *guid == 0 {
                    return Err(MailActionError::InvalidGuid);
                }
                self.selected_guid = Some(*guid);
                self.last_notice = Some(format!("Requested mail #{guid} (C2S 0x69 sub 6)"));
                self.epoch = self.epoch.wrapping_add(1);
                Ok(Self::build_request_one_mail(*guid, actor_name))
            }
            MailActionRequest::TakeOutAttachment { guid } => {
                if *guid == 0 {
                    return Err(MailActionError::InvalidGuid);
                }
                if let Some(summary) = self
                    .inbox
                    .iter()
                    .chain(self.outbox.iter())
                    .find(|m| m.guid == *guid)
                {
                    if summary.attachment_taken {
                        return Err(MailActionError::AttachmentAlreadyTaken);
                    }
                    if !summary.has_attachment && summary.silver_copper == 0 {
                        return Err(MailActionError::NoAttachment);
                    }
                }
                self.last_notice = Some(format!("Claiming attachment #{guid} (C2S 0x69 sub 7)"));
                self.epoch = self.epoch.wrapping_add(1);
                Ok(Self::build_take_out_attachment(*guid, actor_name))
            }
            MailActionRequest::DeleteMail { guid } => {
                if *guid == 0 {
                    return Err(MailActionError::InvalidGuid);
                }
                self.last_notice = Some(format!("Deleting mail #{guid} (C2S 0x69 sub 9)"));
                self.epoch = self.epoch.wrapping_add(1);
                Ok(Self::build_delete_one_mail(*guid, actor_name))
            }
            MailActionRequest::SendMail {
                recipient,
                title,
                content,
                copper,
            } => {
                let op = Self::build_send_mail(recipient, title, content, *copper)?;
                self.last_notice = Some(format!(
                    "Sending mail to {} (C2S 0x69 sub 0)",
                    recipient.trim()
                ));
                self.epoch = self.epoch.wrapping_add(1);
                Ok(op)
            }
        }
    }

    pub fn prepare_client_packet(
        &mut self,
        req: &MailActionRequest,
        actor_name: &str,
    ) -> Result<ClientPacket, MailActionError> {
        let op = self.prepare_action(req, actor_name)?;
        Ok(ClientPacket::MailOperation(Box::new(op)))
    }

    #[must_use]
    pub fn build_request_mail_list(last_guid: u64, target_name: &str) -> C2sMailOperation {
        let (param1, param2) = Self::guid_to_parts(last_guid);
        C2sMailOperation::Action {
            sub_cmd: MAIL_C2S_SUB_REQUEST_LIST,
            target_name: target_name.to_owned(),
            param1,
            param2,
        }
    }

    #[must_use]
    pub fn build_request_one_mail(guid: u64, target_name: &str) -> C2sMailOperation {
        let (param1, param2) = Self::guid_to_parts(guid);
        C2sMailOperation::Action {
            sub_cmd: MAIL_C2S_SUB_REQUEST_ONE,
            target_name: target_name.to_owned(),
            param1,
            param2,
        }
    }

    #[must_use]
    pub fn build_take_out_attachment(guid: u64, target_name: &str) -> C2sMailOperation {
        let (param1, param2) = Self::guid_to_parts(guid);
        C2sMailOperation::Action {
            sub_cmd: MAIL_C2S_SUB_TAKE_ATTACHMENT,
            target_name: target_name.to_owned(),
            param1,
            param2,
        }
    }

    #[must_use]
    pub fn build_delete_one_mail(guid: u64, target_name: &str) -> C2sMailOperation {
        let (param1, param2) = Self::guid_to_parts(guid);
        C2sMailOperation::Action {
            sub_cmd: MAIL_C2S_SUB_DELETE_ONE,
            target_name: target_name.to_owned(),
            param1,
            param2,
        }
    }

    pub fn build_send_mail(
        recipient: &str,
        title: &str,
        content: &str,
        copper: u64,
    ) -> Result<C2sMailOperation, MailActionError> {
        let trimmed_recipient = recipient.trim();
        if trimmed_recipient.is_empty() {
            return Err(MailActionError::EmptyRecipient);
        }
        let recip_bytes = utf8_to_tcvn3(trimmed_recipient);
        if recip_bytes.len() > MAX_MAIL_RECIPIENT_TCVN3_BYTES {
            return Err(MailActionError::RecipientTooLong {
                max_bytes: MAX_MAIL_RECIPIENT_TCVN3_BYTES,
            });
        }
        let trimmed_title = title.trim();
        if trimmed_title.is_empty() {
            return Err(MailActionError::EmptyTitle);
        }
        let title_bytes = utf8_to_tcvn3(trimmed_title);
        if title_bytes.len() > MAX_MAIL_TITLE_TCVN3_BYTES {
            return Err(MailActionError::TitleTooLong {
                max_bytes: MAX_MAIL_TITLE_TCVN3_BYTES,
            });
        }
        let content_bytes = utf8_to_tcvn3(content);
        if content_bytes.len() > MAX_MAIL_CONTENT_TCVN3_BYTES {
            return Err(MailActionError::ContentTooLong {
                max_bytes: MAX_MAIL_CONTENT_TCVN3_BYTES,
            });
        }

        // Leading u32 LE total size + 32-byte recipient + 64-byte title + u64 LE copper + u16 LE content_len + TCVN3 body.
        let total_len = 4 + 32 + 64 + 8 + 2 + content_bytes.len();
        let mut data = Vec::with_capacity(total_len);
        data.extend_from_slice(&(total_len as u32).to_le_bytes());
        let mut recip_slot = [0u8; 32];
        recip_slot[..recip_bytes.len()].copy_from_slice(&recip_bytes);
        data.extend_from_slice(&recip_slot);

        let mut title_slot = [0u8; 64];
        title_slot[..title_bytes.len()].copy_from_slice(&title_bytes);
        data.extend_from_slice(&title_slot);

        data.extend_from_slice(&copper.to_le_bytes());
        data.extend_from_slice(&(content_bytes.len() as u16).to_le_bytes());
        data.extend_from_slice(&content_bytes);

        Ok(C2sMailOperation::SendRaw { data })
    }
}
