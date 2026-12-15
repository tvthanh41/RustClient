//! Countdown dialog, anti-addiction, server gate, and big-notify alerts UI state (`FEAT-23`).

#[derive(Debug, Default)]
pub(crate) struct AlertsUiState;

impl crate::host::ParityScreenModule for AlertsUiState {}
