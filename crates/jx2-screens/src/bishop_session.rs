use std::net::SocketAddr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::BytesMut;
use jx2_net::transport::{FramedReader, FramedWriter};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopLoginRequest, BishopVerifyResult, BISHOP_LOGIN_ERR_ACCOUNT,
    BISHOP_LOGIN_ERR_ACCOUNT_NOT_FOUND, BISHOP_LOGIN_ERR_ACCOUNT_STATE,
    BISHOP_LOGIN_ERR_BISHOP_VERSION, BISHOP_LOGIN_ERR_BLACKLIST,
    BISHOP_LOGIN_ERR_GAME_VERSION_UNKNOWN,
};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;
use tokio::runtime::{Builder, Runtime};
use tokio::task::JoinHandle;

const BISHOP_FRAME_MAX_SIZE: usize = 65535;
const BISHOP_RESPONSE_TIMEOUT: Duration = Duration::from_secs(10);

/// Configured Bishop/gateway realm entry presented by the login screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealmEntry {
    pub id: String,
    pub name: String,
    pub addr: SocketAddr,
}

/// Asynchronous authentication events emitted by [`BishopSession`].
#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub enum BishopEvent {
    AuthVerified {
        attempt_id: u64,
        result: BishopVerifyResult,
    },
    AuthFailed {
        attempt_id: u64,
        message: String,
    },
}

struct BishopLink {
    // TODO(FEAT-15-11): Reused by role-list and enter-game requests on the same socket.
    #[allow(dead_code)]
    reader: FramedReader<OwnedReadHalf>,
    #[allow(dead_code)]
    writer: FramedWriter<OwnedWriteHalf>,
}

enum LinkSlot {
    Pending,
    // TODO(FEAT-15-11): Taken by role-list and enter-game handlers once implemented.
    Active(#[allow(dead_code)] BishopLink),
    Closed,
}

/// Non-blocking Bishop authentication session backed by a dedicated Tokio runtime.
pub struct BishopSession {
    runtime: Runtime,
    tx: Sender<BishopEvent>,
    rx: Receiver<BishopEvent>,
    active_attempt: u64,
    active_task: Option<JoinHandle<()>>,
    active_link: Option<Arc<Mutex<LinkSlot>>>,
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
            active_task: None,
            active_link: None,
        })
    }

    /// Starts an asynchronous Bishop login attempt, superseding any active attempt or link.
    pub fn submit_login(&mut self, addr: SocketAddr, account: String, mut password: String) -> u64 {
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
                });
                return attempt_id;
            }
        };

        let link_slot = Arc::new(Mutex::new(LinkSlot::Pending));
        self.active_link = Some(Arc::clone(&link_slot));
        let tx = self.tx.clone();

        let task = self.runtime.spawn(async move {
            match authenticate(addr, req).await {
                Ok((link, result)) => {
                    let stored = {
                        let mut guard = match link_slot.lock() {
                            Ok(guard) => guard,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        if matches!(*guard, LinkSlot::Pending) {
                            *guard = LinkSlot::Active(link);
                            true
                        } else {
                            false
                        }
                    };
                    if stored {
                        let _ = tx.send(BishopEvent::AuthVerified { attempt_id, result });
                    }
                }
                Err(message) => {
                    let should_notify = {
                        let guard = match link_slot.lock() {
                            Ok(guard) => guard,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        !matches!(*guard, LinkSlot::Closed)
                    };
                    if should_notify {
                        let _ = tx.send(BishopEvent::AuthFailed {
                            attempt_id,
                            message,
                        });
                    }
                }
            }
        });

        self.active_task = Some(task);
        attempt_id
    }

    /// Drains pending events belonging to the active attempt, discarding stale ones.
    pub fn poll(&mut self) -> Vec<BishopEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.rx.try_recv() {
            let attempt_id = match &event {
                BishopEvent::AuthVerified { attempt_id, .. }
                | BishopEvent::AuthFailed { attempt_id, .. } => *attempt_id,
            };
            if attempt_id == self.active_attempt {
                events.push(event);
            }
        }
        events
    }

    /// Cancels any active attempt and drops the live Bishop socket connection.
    pub fn disconnect(&mut self) {
        self.active_attempt = self.active_attempt.wrapping_add(1);
        self.clear_active();
    }

    fn clear_active(&mut self) {
        if let Some(task) = self.active_task.take() {
            task.abort();
        }
        if let Some(link_slot) = self.active_link.take() {
            let mut guard = match link_slot.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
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

async fn authenticate(
    addr: SocketAddr,
    req: BishopLoginRequest,
) -> Result<(BishopLink, BishopVerifyResult), String> {
    let stream = tokio::time::timeout(BISHOP_RESPONSE_TIMEOUT, TcpStream::connect(addr))
        .await
        .map_err(|_| format!("timed out connecting to Bishop {addr}"))?
        .map_err(|err| format!("failed to connect to Bishop {addr}: {err}"))?;
    let (read_half, write_half) = stream.into_split();

    let mut reader = FramedReader::new(read_half, FramerMode::Standard, BISHOP_FRAME_MAX_SIZE);
    let keys = tokio::time::timeout(BISHOP_RESPONSE_TIMEOUT, reader.read_handshake())
        .await
        .map_err(|_| "Bishop handshake timed out".to_string())?
        .map_err(|err| format!("Bishop handshake failed: {err}"))?;
    reader.set_framer_mode(FramerMode::Standard4);

    let mut writer = FramedWriter::new(write_half, FramerMode::WithIdentify4);
    writer.enable_identify_only(keys.send_key);

    writer
        .write_packet(BytesMut::from(&req.encode()[..]))
        .await
        .map_err(|err| format!("failed to send Bishop login: {err}"))?;

    let frame = tokio::time::timeout(BISHOP_RESPONSE_TIMEOUT, reader.read_packet())
        .await
        .map_err(|_| "Bishop authentication timed out".to_string())?
        .map_err(|err| format!("failed to read Bishop verify result: {err}"))?;

    let result = BishopVerifyResult::decode(&frame)
        .map_err(|err| format!("invalid Bishop verify result: {err}"))?;
    if !result.is_success() {
        return Err(describe_verify_failure(result.result_code));
    }

    Ok((BishopLink { reader, writer }, result))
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
