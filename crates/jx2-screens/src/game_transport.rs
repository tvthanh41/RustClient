use std::net::{Ipv4Addr, SocketAddr};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use bytes::BytesMut;
use jx2_net::transport::{FramedReader, FramedWriter, TransportError};
use jx2_net::FramerMode;
use jx2_protocol::bishop::BishopEnterGameInfo;
use jx2_protocol::game_login::GameServerLoginRequest;
use jx2_protocol::ProtocolError;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tokio::task::JoinHandle;

use crate::bishop_session::{apply_writer_security, SessionSecurityMode};

const GAME_FRAME_MAX_SIZE: usize = 65535;
const GAME_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// Default receive-idle timeout aligned with the 3s `SyncTime` keepalive (`host.rs:12000-12021`).
pub const DEFAULT_GAME_RECV_IDLE_TIMEOUT: Duration = Duration::from_secs(15);
const SYNC_WORLD_OPCODE: u8 = 0x22;

/// Asynchronous events emitted by [`GameServerTransport`].
#[derive(Debug, Clone)]
pub enum GameTransportEvent {
    Connected {
        attempt_id: u64,
        initial_frame: Vec<u8>,
    },
    Frame {
        attempt_id: u64,
        payload: Vec<u8>,
    },
    Failed {
        attempt_id: u64,
        message: String,
    },
    Disconnected {
        attempt_id: u64,
        reason: String,
    },
}

/// Async 2021 GameServer transport (`Standard` handshake -> `Standard4`/`WithIdentify4` identify-only).
pub struct GameServerTransport {
    tx: Sender<GameTransportEvent>,
    rx: Receiver<GameTransportEvent>,
    active_attempt: u64,
    connected: bool,
    outbound_tx: Option<UnboundedSender<Vec<u8>>>,
    active_task: Option<JoinHandle<()>>,
    security_mode: SessionSecurityMode,
    recv_idle_timeout: Duration,
}

impl GameServerTransport {
    /// Creates an idle GameServer transport with no active connection.
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            active_attempt: 0,
            connected: false,
            outbound_tx: None,
            active_task: None,
            security_mode: SessionSecurityMode::default(),
            recv_idle_timeout: DEFAULT_GAME_RECV_IDLE_TIMEOUT,
        }
    }

    /// Returns `true` only while the current attempt has yielded `Connected` and not yet failed or disconnected.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    #[cfg(test)]
    pub(crate) fn connected_for_test() -> Self {
        let mut transport = Self::new();
        transport.connected = true;
        transport
    }

    /// Overrides the receive-idle timeout used by subsequent [`Self::connect`] attempts.
    pub fn set_recv_idle_timeout(&mut self, timeout: Duration) {
        self.recv_idle_timeout = timeout;
    }

    /// Returns the configured receive-idle timeout.
    pub fn recv_idle_timeout(&self) -> Duration {
        self.recv_idle_timeout
    }

    /// Validates `info`, cancels any prior attempt, and starts a 2021 GameServer handshake on `runtime`.
    pub fn connect(
        &mut self,
        runtime: &Runtime,
        info: &BishopEnterGameInfo,
    ) -> Result<u64, ProtocolError> {
        let login = GameServerLoginRequest::from_enter_info(info);
        login.validate()?;
        let login_body = login.encode_body();

        self.disconnect();
        let attempt_id = self.active_attempt;
        let addr = SocketAddr::from((Ipv4Addr::from(info.game_ip), info.game_port));
        tracing::info!(attempt_id, %addr, "GameServer connecting");
        let (out_tx, out_rx) = unbounded_channel::<Vec<u8>>();
        self.outbound_tx = Some(out_tx);

        let tx = self.tx.clone();
        let security_mode = self.security_mode;
        let recv_idle_timeout = self.recv_idle_timeout;
        self.active_task = Some(runtime.spawn(async move {
            run_game_connection(
                addr,
                login_body,
                security_mode,
                recv_idle_timeout,
                attempt_id,
                tx,
                out_rx,
            )
            .await;
        }));

        Ok(attempt_id)
    }

    /// Enqueues a raw GameServer payload when connected.
    pub fn send_frame(&self, payload: Vec<u8>) -> bool {
        self.connected
            && self
                .outbound_tx
                .as_ref()
                .is_some_and(|tx| tx.send(payload).is_ok())
    }

    /// Drains pending transport events, discarding stale attempts and updating connection state.
    pub fn poll(&mut self) -> Vec<GameTransportEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.rx.try_recv() {
            let attempt_id = match &event {
                GameTransportEvent::Connected { attempt_id, .. }
                | GameTransportEvent::Frame { attempt_id, .. }
                | GameTransportEvent::Failed { attempt_id, .. }
                | GameTransportEvent::Disconnected { attempt_id, .. } => *attempt_id,
            };
            if attempt_id != self.active_attempt {
                continue;
            }
            match &event {
                GameTransportEvent::Connected { .. } => {
                    self.connected = true;
                }
                GameTransportEvent::Failed { .. } | GameTransportEvent::Disconnected { .. } => {
                    self.connected = false;
                    self.outbound_tx = None;
                }
                GameTransportEvent::Frame { .. } => {}
            }
            events.push(event);
        }
        events
    }

    /// Invalidates the active attempt, closes the outbound channel, and aborts any running task.
    pub fn disconnect(&mut self) {
        self.active_attempt = self.active_attempt.wrapping_add(1);
        self.connected = false;
        self.outbound_tx = None;
        if let Some(handle) = self.active_task.take() {
            handle.abort();
        }
    }
}

impl Default for GameServerTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for GameServerTransport {
    fn drop(&mut self) {
        self.disconnect();
    }
}

async fn run_game_connection(
    addr: SocketAddr,
    login_body: [u8; jx2_protocol::game_login::GAME_LOGIN_BODY_SIZE],
    security_mode: SessionSecurityMode,
    recv_idle_timeout: Duration,
    attempt_id: u64,
    tx: Sender<GameTransportEvent>,
    mut out_rx: UnboundedReceiver<Vec<u8>>,
) {
    let handshake = tokio::time::timeout(
        GAME_HANDSHAKE_TIMEOUT,
        perform_handshake(addr, &login_body, security_mode),
    )
    .await;

    let (mut reader, mut writer, first) = match handshake {
        Ok(Ok(parts)) => parts,
        Ok(Err(message)) => {
            let _ = tx.send(GameTransportEvent::Failed {
                attempt_id,
                message,
            });
            return;
        }
        Err(_) => {
            let _ = tx.send(GameTransportEvent::Failed {
                attempt_id,
                message: "game server handshake timed out".to_string(),
            });
            return;
        }
    };

    if first.first().copied() != Some(SYNC_WORLD_OPCODE) {
        let _ = tx.send(GameTransportEvent::Failed {
            attempt_id,
            message: format!("unexpected first packet: {:?}", first.first()),
        });
        return;
    }

    if tx
        .send(GameTransportEvent::Connected {
            attempt_id,
            initial_frame: first,
        })
        .is_err()
    {
        return;
    }

    let mut recv_deadline = tokio::time::Instant::now() + recv_idle_timeout;
    let reason = loop {
        tokio::select! {
            read_res = tokio::time::timeout_at(recv_deadline, reader.read_packet()) => {
                match read_res {
                    Ok(Ok(frame)) => {
                        recv_deadline = tokio::time::Instant::now() + recv_idle_timeout;
                        if tx.send(GameTransportEvent::Frame {
                            attempt_id,
                            payload: frame.to_vec(),
                        }).is_err() {
                            break "event channel closed".to_string();
                        }
                    }
                    Ok(Err(TransportError::ConnectionReset)) => break "EOF".to_string(),
                    Ok(Err(err)) => break err.to_string(),
                    Err(_) => break "connection timed out".to_string(),
                }
            }
            maybe_out = out_rx.recv() => {
                match maybe_out {
                    Some(payload) => {
                        if let Err(err) = writer.write_packet(BytesMut::from(&payload[..])).await {
                            break format!("write failed: {err}");
                        }
                    }
                    None => break "outbound channel closed".to_string(),
                }
            }
        }
    };

    let _ = tx.send(GameTransportEvent::Disconnected { attempt_id, reason });
}

async fn perform_handshake(
    addr: SocketAddr,
    login_body: &[u8],
    security_mode: SessionSecurityMode,
) -> Result<
    (
        FramedReader<OwnedReadHalf>,
        FramedWriter<OwnedWriteHalf>,
        Vec<u8>,
    ),
    String,
> {
    let stream = TcpStream::connect(addr)
        .await
        .map_err(|err| format!("connect {addr} failed: {err}"))?;
    let (read_half, write_half) = stream.into_split();
    let mut reader = FramedReader::new(read_half, FramerMode::Standard, GAME_FRAME_MAX_SIZE);
    let keys = reader
        .read_handshake()
        .await
        .map_err(|err| format!("read handshake failed: {err}"))?;
    reader.set_framer_mode(FramerMode::Standard4);
    let mut writer = FramedWriter::new(write_half, FramerMode::WithIdentify4);
    apply_writer_security(&mut writer, keys.send_key, security_mode);
    writer
        .write_packet(BytesMut::from(login_body))
        .await
        .map_err(|err| format!("write login packet failed: {err}"))?;
    let first = reader
        .read_packet()
        .await
        .map_err(|err| format!("read first packet failed: {err}"))?;
    Ok((reader, writer, first.to_vec()))
}
