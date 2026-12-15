//! In-game mailbox and attachment UI state (`FEAT-23`).

#[derive(Debug, Default)]
pub(crate) struct MailUiState;

impl crate::host::ParityScreenModule for MailUiState {}
