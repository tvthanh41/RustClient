use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::BytesMut;
use jx2_net::transport::{FramedReader, FramedWriter};
use jx2_net::{CipherMode, FramerMode, IdentifyMode};
use jx2_protocol::bishop::{
    encode_dynamic_password_resend, encode_dynamic_password_submit, BishopCreateRoleRequest,
    BishopCreateRoleResult, BishopDeleteRoleRequest, BishopDeleteRoleResult,
    BishopDynamicPasswordChallenge, BishopEnterGameInfo, BishopEnterGameRequest,
    BishopLoginRequest, BishopRoleEntry, BishopRoleList, BishopVerifyResult,
    BISHOP_LOGIN_ERR_ACCOUNT, BISHOP_LOGIN_ERR_ACCOUNT_NOT_FOUND, BISHOP_LOGIN_ERR_ACCOUNT_STATE,
    BISHOP_LOGIN_ERR_BISHOP_VERSION, BISHOP_LOGIN_ERR_BLACKLIST,
    BISHOP_LOGIN_ERR_GAME_VERSION_UNKNOWN, BISHOP_S2C_DYNAMIC_PASSWORD,
};
use jx2_protocol::ProtocolError;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;
use tokio::runtime::{Builder, Runtime};
use tokio::task::JoinHandle;

const BISHOP_FRAME_MAX_SIZE: usize = 65535;
const BISHOP_RESPONSE_TIMEOUT: Duration = Duration::from_secs(10);

/// Hostname or IP + port endpoint for Bishop/gateway connections (`connectings.ini` / `BISHOP_ADDR`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ServerEndpoint {
    pub host: String,
    pub port: u16,
}

impl ServerEndpoint {
    pub fn new(host: impl Into<String>, port: u16) -> Self {
        Self {
            host: host.into(),
            port,
        }
    }

    /// Accepts `IPv4:port`, `[IPv6]:port`, bare `IpAddr`, `hostname:port`, or bare `hostname`.
    pub fn parse(raw: &str, default_port: u16) -> Option<Self> {
        let raw = raw.trim();
        if raw.is_empty() || raw.chars().any(char::is_whitespace) {
            return None;
        }
        if let Ok(sock) = raw.parse::<SocketAddr>() {
            return Some(Self::from(sock));
        }
        if let Ok(ip) = raw.parse::<IpAddr>() {
            return Some(Self {
                host: ip.to_string(),
                port: default_port,
            });
        }
        match raw.rsplit_once(':') {
            Some((host, port)) if !host.is_empty() => Some(Self {
                host: host.to_string(),
                port: port.parse::<u16>().ok()?,
            }),
            Some(_) => None,
            None => Some(Self {
                host: raw.to_string(),
                port: default_port,
            }),
        }
    }
}

impl fmt::Display for ServerEndpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.host.contains(':') {
            write!(f, "[{}]:{}", self.host, self.port)
        } else {
            write!(f, "{}:{}", self.host, self.port)
        }
    }
}

impl From<SocketAddr> for ServerEndpoint {
    fn from(addr: SocketAddr) -> Self {
        Self {
            host: addr.ip().to_string(),
            port: addr.port(),
        }
    }
}

/// Outbound framing security mode for Bishop and GameServer links.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SessionSecurityMode {
    /// Legacy `rainbow.dll:0x100037ee` hardcodes `IdentifyMode = 1` (`verify = NULL`).
    #[default]
    IdentifyOnly,
    CipherAndIdentify,
}

/// Applies `security_mode`, restoring 4-byte framing after `enable_security` resets to 2-byte `WithIdentify`.
pub(crate) fn apply_writer_security(
    writer: &mut FramedWriter<OwnedWriteHalf>,
    send_key: u32,
    security_mode: SessionSecurityMode,
) {
    match security_mode {
        SessionSecurityMode::IdentifyOnly => writer.enable_identify_only(send_key),
        SessionSecurityMode::CipherAndIdentify => {
            writer.enable_security(send_key, CipherMode::Mode0, IdentifyMode::Both, send_key);
            writer.set_framer_mode(FramerMode::WithIdentify4);
        }
    }
}

/// Configured Bishop/gateway realm entry presented by the login screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealmEntry {
    pub id: String,
    pub name: String,
    pub addr: ServerEndpoint,
}

/// A named server region parsed from `settings/connectings.ini` (`[List]` + `[Region_<i>]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealmRegion {
    pub index: usize,
    pub name: String,
    pub servers: Vec<RealmEntry>,
}

/// A recommended server entry from `[TopServers]` resolved against `RealmCatalog::regions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopServerEntry {
    pub region_index: usize,
    pub server_index: usize,
    pub entry: RealmEntry,
}

/// Hierarchical realm catalog containing regions and resolved `[TopServers]` entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RealmCatalog {
    pub regions: Vec<RealmRegion>,
    pub top_servers: Vec<TopServerEntry>,
}

impl RealmCatalog {
    pub const DEFAULT_REGION_NAME: &'static str = "Cụm máy chủ";

    /// Wraps a flat realm list in a single default region for backward compatibility.
    pub fn from_flat(realms: Vec<RealmEntry>) -> Self {
        if realms.is_empty() {
            return Self::default();
        }
        Self {
            regions: vec![RealmRegion {
                index: 0,
                name: Self::DEFAULT_REGION_NAME.to_string(),
                servers: realms,
            }],
            top_servers: Vec::new(),
        }
    }

    /// Returns all realms across all regions in catalog order.
    pub fn all_realms(&self) -> Vec<RealmEntry> {
        self.regions
            .iter()
            .flat_map(|region| region.servers.iter().cloned())
            .collect()
    }
}

/// Asynchronous pre-game events emitted by [`BishopSession`].
#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub enum BishopEvent {
    DynamicPasswordChallenge {
        attempt_id: u64,
        challenge: BishopDynamicPasswordChallenge,
    },
    AuthVerified {
        attempt_id: u64,
        result: BishopVerifyResult,
    },
    AuthFailed {
        attempt_id: u64,
        message: String,
        result_code: Option<u32>,
    },
    RoleList {
        attempt_id: u64,
        roles: Vec<BishopRoleEntry>,
    },
    RoleCreated {
        attempt_id: u64,
        name: String,
    },
    RoleCreateFailed {
        attempt_id: u64,
        message: String,
    },
    RoleDeleted {
        attempt_id: u64,
        role_name: String,
    },
    RoleDeleteFailed {
        attempt_id: u64,
        error_code: u8,
    },
    EnterGameInfo {
        attempt_id: u64,
        info: BishopEnterGameInfo,
    },
    EnterGameFailed {
        attempt_id: u64,
        message: String,
    },
}

struct BishopLink {
    reader: FramedReader<OwnedReadHalf>,
    writer: FramedWriter<OwnedWriteHalf>,
}

enum LinkSlot {
    Pending,
    Active(BishopLink),
    InFlight,
    Closed,
}

enum BishopRequestError {
    Decode(String),
    Transport(String),
}

enum AuthOutcome {
    Verified(BishopLink, Box<BishopVerifyResult>),
    DynamicPassword(BishopLink, BishopDynamicPasswordChallenge),
}

struct AuthFailure {
    message: String,
    result_code: Option<u32>,
}

/// Maps a Bishop verify result code (masked with `0xFF00_FFFF` per `z_unpacked.exe`
/// `KLoginLogic::ProcessAccountLoginResponse`) to its `\ui\Setting.ini` `[InfoString]` ID.
/// See `docs/evidence/login-server-select-and-connect-info.md` Addendum §4.
pub fn auth_error_info_string_id(result_code: Option<u32>) -> u32 {
    match result_code.map(|code| code & 0xFF00_FFFF) {
        Some(0x03) => 5,
        Some(0x04 | 0x0f) => 6,
        Some(0x0a) => 14,
        Some(0x0b) => 30,
        Some(0x14) => 12,
        None => 2,
        Some(_) => 42,
    }
}

/// Non-blocking Bishop authentication and role-entry session backed by a dedicated Tokio runtime.
pub struct BishopSession {
    runtime: Runtime,
    tx: Sender<BishopEvent>,
    rx: Receiver<BishopEvent>,
    active_attempt: u64,
    pending_dynamic_password_series: Option<String>,
    active_task: Option<JoinHandle<()>>,
    active_link: Option<Arc<Mutex<LinkSlot>>>,
    security_mode: SessionSecurityMode,
}

impl BishopSession {
    /// Creates a new [`BishopSession`] with a 2-thread Tokio worker runtime.
    pub fn new() -> std::io::Result<Self> {
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let (tx, rx) = mpsc::channel();
        Ok(Self {
            runtime,
            tx,
            rx,
            active_attempt: 0,
            pending_dynamic_password_series: None,
            active_task: None,
            active_link: None,
            security_mode: SessionSecurityMode::default(),
        })
    }

    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }

    /// Starts an asynchronous Bishop login attempt, superseding any active attempt or link.
    pub fn submit_login(
        &mut self,
        addr: ServerEndpoint,
        account: String,
        mut password: String,
    ) -> u64 {
        self.clear_active();
        self.active_attempt = self.active_attempt.wrapping_add(1);
        let attempt_id = self.active_attempt;

        let req = match BishopLoginRequest::new_2021(&account, &password) {
            Ok(req) => {
                password.clear();
                req
            }
            Err(err) => {
                password.clear();
                let _ = self.tx.send(BishopEvent::AuthFailed {
                    attempt_id,
                    message: err.to_string(),
                    result_code: None,
                });
                return attempt_id;
            }
        };

        let link_slot = Arc::new(Mutex::new(LinkSlot::Pending));
        self.active_link = Some(Arc::clone(&link_slot));
        let tx = self.tx.clone();
        let security_mode = self.security_mode;

        let task = self.runtime.spawn(async move {
            let outcome = authenticate(addr, req, security_mode).await;
            finish_auth(link_slot, outcome, attempt_id, tx).await;
        });

        self.active_task = Some(task);
        attempt_id
    }

    pub fn submit_dynamic_password(&mut self, mut code: String) -> bool {
        let payload = self
            .pending_dynamic_password_series
            .as_deref()
            .map(|series| encode_dynamic_password_submit(series, &code));
        code.clear();
        payload.is_some_and(|payload| self.request_dynamic_password(payload))
    }

    pub fn resend_dynamic_password(&mut self) -> bool {
        self.request_dynamic_password(encode_dynamic_password_resend())
    }

    fn request_dynamic_password<const N: usize>(&mut self, payload: [u8; N]) -> bool {
        if self.pending_dynamic_password_series.is_none() {
            return false;
        }
        let Ok((slot, link)) = self.take_active_link() else {
            return false;
        };
        self.pending_dynamic_password_series = None;
        let (attempt_id, tx) = (self.active_attempt, self.tx.clone());
        self.active_task = Some(self.runtime.spawn(async move {
            send_and_finish_2fa(slot, link, &payload, attempt_id, tx).await;
        }));
        true
    }

    fn take_active_link(&self) -> Result<(Arc<Mutex<LinkSlot>>, BishopLink), ProtocolError> {
        let link_slot = self
            .active_link
            .as_ref()
            .cloned()
            .ok_or(ProtocolError::InvalidField(
                "bishop session not authenticated",
            ))?;

        let mut guard = lock_slot(&link_slot);
        match &*guard {
            LinkSlot::Active(_) => {
                let LinkSlot::Active(link) = std::mem::replace(&mut *guard, LinkSlot::InFlight)
                else {
                    unreachable!();
                };
                drop(guard);
                Ok((link_slot, link))
            }
            LinkSlot::InFlight => Err(ProtocolError::InvalidField(
                "bishop request already in flight",
            )),
            LinkSlot::Pending | LinkSlot::Closed => Err(ProtocolError::InvalidField(
                "bishop session not authenticated",
            )),
        }
    }

    /// Sends `C2S 0x21` (`BishopCreateRoleRequest`) on the live authenticated Bishop stream.
    pub fn request_create_role(
        &mut self,
        name: String,
        body_type: u8,
    ) -> Result<u64, ProtocolError> {
        let req = BishopCreateRoleRequest::with_params(&name, [body_type, 0, 0])?;
        let (link_slot, mut link) = self.take_active_link()?;

        let attempt_id = self.active_attempt;
        let tx = self.tx.clone();
        let task = self.runtime.spawn(async move {
            match request_create(&mut link, req).await {
                Ok(result) => {
                    if restore_active_link(&link_slot, link) {
                        let event = if result.is_success() {
                            BishopEvent::RoleCreated { attempt_id, name }
                        } else {
                            BishopEvent::RoleCreateFailed {
                                attempt_id,
                                message: format!(
                                    "Bishop rejected role creation (code={})",
                                    result.result
                                ),
                            }
                        };
                        let _ = tx.send(event);
                    }
                }
                Err(BishopRequestError::Decode(message)) => {
                    if restore_active_link(&link_slot, link) {
                        let _ = tx.send(BishopEvent::RoleCreateFailed {
                            attempt_id,
                            message,
                        });
                    }
                }
                Err(BishopRequestError::Transport(message)) => {
                    if close_link_slot(&link_slot) {
                        let _ = tx.send(BishopEvent::RoleCreateFailed {
                            attempt_id,
                            message,
                        });
                    }
                }
            }
        });

        self.active_task = Some(task);
        Ok(attempt_id)
    }

    /// Sends `C2S 0x22` (`BishopDeleteRoleRequest`) on the live authenticated Bishop stream.
    pub fn delete_role(
        &mut self,
        account: &str,
        password: &str,
        role_name: &str,
    ) -> Result<u64, ProtocolError> {
        let req = BishopDeleteRoleRequest::new(account, password, role_name)?;
        let (link_slot, mut link) = self.take_active_link()?;

        let attempt_id = self.active_attempt;
        let role_name = role_name.to_string();
        let tx = self.tx.clone();
        let task = self.runtime.spawn(async move {
            match request_delete(&mut link, req).await {
                Ok(result) => {
                    if restore_active_link(&link_slot, link) {
                        let event = if result.succeeded {
                            BishopEvent::RoleDeleted {
                                attempt_id,
                                role_name,
                            }
                        } else {
                            BishopEvent::RoleDeleteFailed {
                                attempt_id,
                                error_code: result.error_code,
                            }
                        };
                        let _ = tx.send(event);
                    }
                }
                Err(BishopRequestError::Decode(_)) => {
                    if restore_active_link(&link_slot, link) {
                        let _ = tx.send(BishopEvent::RoleDeleteFailed {
                            attempt_id,
                            error_code: 0,
                        });
                    }
                }
                Err(BishopRequestError::Transport(_)) => {
                    if close_link_slot(&link_slot) {
                        let _ = tx.send(BishopEvent::RoleDeleteFailed {
                            attempt_id,
                            error_code: 0,
                        });
                    }
                }
            }
        });

        self.active_task = Some(task);
        Ok(attempt_id)
    }

    /// Sends `C2S 0x23` (`BishopEnterGameRequest`) on the live authenticated Bishop stream.
    pub fn request_enter_game(&mut self, role_name: String) -> Result<u64, ProtocolError> {
        let req = BishopEnterGameRequest::new(&role_name)?;
        let (link_slot, mut link) = self.take_active_link()?;

        let attempt_id = self.active_attempt;
        let tx = self.tx.clone();
        let task = self.runtime.spawn(async move {
            match request_enter(&mut link, req).await {
                Ok(info) => {
                    if restore_active_link(&link_slot, link) {
                        let _ = tx.send(BishopEvent::EnterGameInfo { attempt_id, info });
                    }
                }
                Err(BishopRequestError::Decode(message)) => {
                    if restore_active_link(&link_slot, link) {
                        let _ = tx.send(BishopEvent::EnterGameFailed {
                            attempt_id,
                            message,
                        });
                    }
                }
                Err(BishopRequestError::Transport(message)) => {
                    if close_link_slot(&link_slot) {
                        let _ = tx.send(BishopEvent::EnterGameFailed {
                            attempt_id,
                            message,
                        });
                    }
                }
            }
        });

        self.active_task = Some(task);
        Ok(attempt_id)
    }

    /// Drains pending events belonging to the active attempt, discarding stale ones.
    pub fn poll(&mut self) -> Vec<BishopEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.rx.try_recv() {
            let attempt_id = match &event {
                BishopEvent::AuthVerified { attempt_id, .. }
                | BishopEvent::DynamicPasswordChallenge { attempt_id, .. }
                | BishopEvent::AuthFailed { attempt_id, .. }
                | BishopEvent::RoleList { attempt_id, .. }
                | BishopEvent::RoleCreated { attempt_id, .. }
                | BishopEvent::RoleCreateFailed { attempt_id, .. }
                | BishopEvent::RoleDeleted { attempt_id, .. }
                | BishopEvent::RoleDeleteFailed { attempt_id, .. }
                | BishopEvent::EnterGameInfo { attempt_id, .. }
                | BishopEvent::EnterGameFailed { attempt_id, .. } => *attempt_id,
            };
            if attempt_id == self.active_attempt {
                match &event {
                    BishopEvent::DynamicPasswordChallenge { challenge, .. } => {
                        self.pending_dynamic_password_series = Some(challenge.series.clone())
                    }
                    BishopEvent::AuthVerified { .. } | BishopEvent::AuthFailed { .. } => {
                        self.pending_dynamic_password_series = None
                    }
                    _ => {}
                }
                events.push(event);
            }
        }
        events
    }

    /// Whether an authenticated Bishop stream is still available for role requests.
    pub fn has_live_link(&self) -> bool {
        self.active_link.as_ref().is_some_and(|slot| {
            matches!(*lock_slot(slot), LinkSlot::Active(_) | LinkSlot::InFlight)
        })
    }

    /// Cancels any active attempt and drops the live Bishop socket connection.
    pub fn disconnect(&mut self) {
        self.active_attempt = self.active_attempt.wrapping_add(1);
        self.clear_active();
    }

    fn clear_active(&mut self) {
        self.pending_dynamic_password_series = None;
        if let Some(task) = self.active_task.take() {
            task.abort();
        }
        if let Some(link_slot) = self.active_link.take() {
            let mut guard = lock_slot(&link_slot);
            let previous = std::mem::replace(&mut *guard, LinkSlot::Closed);
            drop(previous);
        }
    }
}

impl Drop for BishopSession {
    fn drop(&mut self) {
        self.clear_active();
    }
}

fn lock_slot(slot: &Mutex<LinkSlot>) -> std::sync::MutexGuard<'_, LinkSlot> {
    match slot.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn restore_active_link(link_slot: &Mutex<LinkSlot>, link: BishopLink) -> bool {
    let mut guard = lock_slot(link_slot);
    if matches!(*guard, LinkSlot::InFlight) {
        *guard = LinkSlot::Active(link);
        true
    } else {
        false
    }
}

fn close_link_slot(link_slot: &Mutex<LinkSlot>) -> bool {
    let mut guard = lock_slot(link_slot);
    if matches!(*guard, LinkSlot::Closed) {
        false
    } else {
        *guard = LinkSlot::Closed;
        true
    }
}

async fn authenticate(
    addr: ServerEndpoint,
    req: BishopLoginRequest,
    security_mode: SessionSecurityMode,
) -> Result<AuthOutcome, AuthFailure> {
    let stream = tokio::time::timeout(
        BISHOP_RESPONSE_TIMEOUT,
        TcpStream::connect((addr.host.as_str(), addr.port)),
    )
    .await
    .map_err(|_| transport_err(format!("timed out connecting to Bishop {addr}")))?
    .map_err(|err| transport_err(format!("failed to connect to Bishop {addr}: {err}")))?;
    let (read_half, write_half) = stream.into_split();

    let mut reader = FramedReader::new(read_half, FramerMode::Standard, BISHOP_FRAME_MAX_SIZE);
    let keys = tokio::time::timeout(BISHOP_RESPONSE_TIMEOUT, reader.read_handshake())
        .await
        .map_err(|_| transport_err("Bishop handshake timed out".to_string()))?
        .map_err(|err| transport_err(format!("Bishop handshake failed: {err}")))?;
    reader.set_framer_mode(FramerMode::Standard4);

    let mut writer = FramedWriter::new(write_half, FramerMode::WithIdentify4);
    apply_writer_security(&mut writer, keys.send_key, security_mode);

    writer
        .write_packet(BytesMut::from(&req.encode()[..]))
        .await
        .map_err(|err| transport_err(format!("failed to send Bishop login: {err}")))?;

    let frame = tokio::time::timeout(BISHOP_RESPONSE_TIMEOUT, reader.read_packet())
        .await
        .map_err(|_| transport_err("Bishop authentication timed out".to_string()))?
        .map_err(|err| transport_err(format!("failed to read Bishop verify result: {err}")))?;

    decode_auth(BishopLink { reader, writer }, &frame)
}

fn transport_err(message: String) -> AuthFailure {
    AuthFailure {
        message,
        result_code: None,
    }
}

fn decode_auth(link: BishopLink, frame: &[u8]) -> Result<AuthOutcome, AuthFailure> {
    if frame.first().copied() == Some(BISHOP_S2C_DYNAMIC_PASSWORD) {
        let challenge = BishopDynamicPasswordChallenge::decode(frame)
            .map_err(|err| transport_err(format!("invalid Bishop challenge: {err}")))?;
        return Ok(AuthOutcome::DynamicPassword(link, challenge));
    }
    let result = BishopVerifyResult::decode(frame)
        .map_err(|err| transport_err(format!("invalid Bishop verify result: {err}")))?;
    if !result.is_success() {
        return Err(AuthFailure {
            message: describe_verify_failure(result.result_code),
            result_code: Some(result.result_code),
        });
    }

    Ok(AuthOutcome::Verified(link, Box::new(result)))
}

async fn send_and_finish_2fa(
    slot: Arc<Mutex<LinkSlot>>,
    mut link: BishopLink,
    payload: &[u8],
    attempt_id: u64,
    tx: Sender<BishopEvent>,
) {
    let response = tokio::time::timeout(BISHOP_RESPONSE_TIMEOUT, async {
        link.writer
            .write_packet(BytesMut::from(payload))
            .await
            .map_err(|err| transport_err(format!("Bishop challenge send failed: {err}")))?;
        link.reader
            .read_packet()
            .await
            .map_err(|err| transport_err(format!("Bishop challenge read failed: {err}")))
    })
    .await;
    let outcome = match response {
        Ok(Ok(frame)) => decode_auth(link, &frame),
        Ok(Err(err)) => Err(err),
        Err(_) => Err(transport_err("Bishop challenge timed out".into())),
    };
    finish_auth(slot, outcome, attempt_id, tx).await;
}

async fn finish_auth(
    slot: Arc<Mutex<LinkSlot>>,
    outcome: Result<AuthOutcome, AuthFailure>,
    attempt_id: u64,
    tx: Sender<BishopEvent>,
) {
    {
        let mut guard = lock_slot(&slot);
        match *guard {
            LinkSlot::Pending => *guard = LinkSlot::InFlight,
            LinkSlot::InFlight => {}
            _ => return,
        }
    }
    let failure = match outcome {
        Ok(AuthOutcome::DynamicPassword(link, challenge)) => {
            if restore_active_link(&slot, link) {
                let _ = tx.send(BishopEvent::DynamicPasswordChallenge {
                    attempt_id,
                    challenge,
                });
            }
            return;
        }
        Ok(AuthOutcome::Verified(mut link, result)) => {
            let _ = tx.send(BishopEvent::AuthVerified {
                attempt_id,
                result: *result,
            });
            match read_role_list(&mut link.reader).await {
                Ok(list) => {
                    if restore_active_link(&slot, link) {
                        let _ = tx.send(BishopEvent::RoleList {
                            attempt_id,
                            roles: list.roles,
                        });
                    }
                    return;
                }
                Err(message) => transport_err(message),
            }
        }
        Err(failure) => failure,
    };
    if close_link_slot(&slot) {
        let _ = tx.send(BishopEvent::AuthFailed {
            attempt_id,
            message: failure.message,
            result_code: failure.result_code,
        });
    }
}

async fn read_role_list(
    reader: &mut FramedReader<OwnedReadHalf>,
) -> Result<BishopRoleList, String> {
    let frame = tokio::time::timeout(BISHOP_RESPONSE_TIMEOUT, reader.read_packet())
        .await
        .map_err(|_| "Bishop role list timed out".to_string())?
        .map_err(|err| format!("failed to read Bishop role list: {err}"))?;

    BishopRoleList::decode(&frame).map_err(|err| format!("invalid Bishop role list: {err}"))
}

async fn request_create(
    link: &mut BishopLink,
    req: BishopCreateRoleRequest,
) -> Result<BishopCreateRoleResult, BishopRequestError> {
    tokio::time::timeout(
        BISHOP_RESPONSE_TIMEOUT,
        link.writer
            .write_packet(BytesMut::from(&req.encode_body()[..])),
    )
    .await
    .map_err(|_| BishopRequestError::Transport("Bishop create role send timed out".to_string()))?
    .map_err(|err| {
        BishopRequestError::Transport(format!("failed to send Bishop create role: {err}"))
    })?;

    let frame = tokio::time::timeout(BISHOP_RESPONSE_TIMEOUT, link.reader.read_packet())
        .await
        .map_err(|_| {
            BishopRequestError::Transport("Bishop create role response timed out".to_string())
        })?
        .map_err(|err| {
            BishopRequestError::Transport(format!(
                "failed to read Bishop create role result: {err}"
            ))
        })?;

    BishopCreateRoleResult::decode(&frame).map_err(|err| {
        BishopRequestError::Decode(format!("invalid Bishop create role result: {err}"))
    })
}

async fn request_delete(
    link: &mut BishopLink,
    req: BishopDeleteRoleRequest,
) -> Result<BishopDeleteRoleResult, BishopRequestError> {
    tokio::time::timeout(
        BISHOP_RESPONSE_TIMEOUT,
        link.writer
            .write_packet(BytesMut::from(&req.encode_body()[..])),
    )
    .await
    .map_err(|_| BishopRequestError::Transport("Bishop delete role send timed out".to_string()))?
    .map_err(|err| {
        BishopRequestError::Transport(format!("failed to send Bishop delete role: {err}"))
    })?;

    let frame = tokio::time::timeout(BISHOP_RESPONSE_TIMEOUT, link.reader.read_packet())
        .await
        .map_err(|_| {
            BishopRequestError::Transport("Bishop delete role response timed out".to_string())
        })?
        .map_err(|err| {
            BishopRequestError::Transport(format!(
                "failed to read Bishop delete role result: {err}"
            ))
        })?;

    BishopDeleteRoleResult::decode(&frame).map_err(|err| {
        BishopRequestError::Decode(format!("invalid Bishop delete role result: {err}"))
    })
}

async fn request_enter(
    link: &mut BishopLink,
    req: BishopEnterGameRequest,
) -> Result<BishopEnterGameInfo, BishopRequestError> {
    tokio::time::timeout(
        BISHOP_RESPONSE_TIMEOUT,
        link.writer
            .write_packet(BytesMut::from(&req.encode_body()[..])),
    )
    .await
    .map_err(|_| BishopRequestError::Transport("Bishop enter game send timed out".to_string()))?
    .map_err(|err| {
        BishopRequestError::Transport(format!("failed to send Bishop enter game: {err}"))
    })?;

    let frame = tokio::time::timeout(BISHOP_RESPONSE_TIMEOUT, link.reader.read_packet())
        .await
        .map_err(|_| {
            BishopRequestError::Transport("Bishop enter game response timed out".to_string())
        })?
        .map_err(|err| {
            BishopRequestError::Transport(format!("failed to read Bishop enter game info: {err}"))
        })?;

    BishopEnterGameInfo::decode(&frame)
        .map_err(|err| BishopRequestError::Decode(format!("invalid Bishop enter game info: {err}")))
}

fn describe_verify_failure(code: u32) -> String {
    let reason = match code {
        BISHOP_LOGIN_ERR_ACCOUNT_NOT_FOUND => "account not found",
        BISHOP_LOGIN_ERR_ACCOUNT_STATE => "invalid password or account state",
        BISHOP_LOGIN_ERR_ACCOUNT => "account is already online or locked",
        BISHOP_LOGIN_ERR_BISHOP_VERSION => "Bishop protocol version mismatch",
        BISHOP_LOGIN_ERR_BLACKLIST => "account is blacklisted",
        BISHOP_LOGIN_ERR_GAME_VERSION_UNKNOWN => "unknown game server version",
        _ => "authentication rejected",
    };
    format!("Bishop rejected login (0x{code:X}: {reason})")
}
