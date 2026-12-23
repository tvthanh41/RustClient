//! Asynchronous NetworkSession engine managing TCP connection lifecycle,
//! encryption pipeline, heartbeat keepalive, and packet dispatching.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::{Bytes, BytesMut};
use tokio::net::TcpStream;
use tokio::sync::{broadcast, mpsc};

use crate::codec::crypto::{CipherMode, IdentifyMode};
use crate::codec::framer::FramerMode;
use crate::handshake::HandshakeKind;
use crate::heartbeat::{HeartbeatConfig, HeartbeatStatus, HeartbeatTracker};
use crate::transport::{FramedReader, FramedWriter, TransportError};

/// Default connection timeout (5 seconds).
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Default handshake timeout (5 seconds).
pub const DEFAULT_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

/// Default outbound channel queue capacity (1,024 packets).
pub const DEFAULT_CHANNEL_CAPACITY: usize = 1024;

/// Connection lifecycle states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SessionState {
    Disconnected = 0,
    Connecting = 1,
    Handshaking = 2,
    Connected = 3,
    Closed = 4,
}

impl From<u8> for SessionState {
    fn from(val: u8) -> Self {
        match val {
            1 => Self::Connecting,
            2 => Self::Handshaking,
            3 => Self::Connected,
            4 => Self::Closed,
            _ => Self::Disconnected,
        }
    }
}

/// Configuration options for initializing a [`NetworkSession`].
#[derive(Debug, Clone)]
pub struct SessionConfig {
    /// Maximum time allowed for establishing TCP connection.
    pub connect_timeout: Duration,
    /// Maximum time allowed for receiving the initial security handshake packet.
    pub handshake_timeout: Duration,
    /// Kingsoft payload cipher mode negotiated for this session (`rainbow.dll` `0x1000a610`).
    pub cipher_mode: CipherMode,
    /// Kingsoft IdentifyCode mode negotiated for this session (`rainbow.dll` `0x1000a710`).
    pub identify_mode: IdentifyMode,
    /// Maximum allowed payload size for incoming frames.
    pub max_packet_size: usize,
    /// Bounded capacity for inbound and outbound packet channels (backpressure protection).
    pub channel_capacity: usize,
    /// Configuration for keepalive heartbeat and latency tracking.
    pub heartbeat: HeartbeatConfig,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            handshake_timeout: DEFAULT_HANDSHAKE_TIMEOUT,
            cipher_mode: CipherMode::Mode0,
            identify_mode: IdentifyMode::Both,
            max_packet_size: 65535,
            channel_capacity: DEFAULT_CHANNEL_CAPACITY,
            heartbeat: HeartbeatConfig::default(),
        }
    }
}

/// Events produced by the network session and delivered to the consumer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// Security handshake successfully completed and keys negotiated.
    Connected {
        send_key: u32,
        recv_key: u32,
        kind: HandshakeKind,
    },
    /// A verified and decrypted gameplay packet payload has been received.
    Packet(Bytes),
    /// Connection health or latency status update.
    HeartbeatStatus(HeartbeatStatus),
    /// An error occurred during transport or processing.
    Error(String),
    /// The session has been closed or the connection lost.
    Disconnected,
}

/// Errors occurring across session lifecycle operations.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("connection attempt timed out after {0:?}")]
    ConnectTimeout(Duration),

    #[error("security handshake timed out after {0:?}")]
    HandshakeTimeout(Duration),

    #[error("transport error: {0}")]
    Transport(#[from] TransportError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("session is not connected (current state: {0:?})")]
    NotConnected(SessionState),

    #[error("send channel full or closed (backpressure overflow)")]
    SendChannelFull,
}

/// Diagnostic metrics and packet counters for an active session.
#[derive(Debug, Default)]
pub struct SessionStats {
    pub packets_sent: AtomicU64,
    pub packets_received: AtomicU64,
    pub bytes_sent: AtomicU64,
    pub bytes_received: AtomicU64,
    pub latest_rtt_ms: AtomicU32,
    pub smoothed_rtt_ms: AtomicU32,
}

// Closes the session and wakes background tasks when the last NetworkSession clone is dropped.
struct SessionHandleGuard {
    state: Arc<AtomicU8>,
    shutdown_tx: broadcast::Sender<()>,
}

impl Drop for SessionHandleGuard {
    fn drop(&mut self) {
        self.state
            .store(SessionState::Closed as u8, Ordering::Release);
        let _ = self.shutdown_tx.send(());
    }
}

/// Primary handle for interacting with an asynchronous game network session.
///
/// Thread-safe (`Send + Sync + Clone`), allowing multiple gameplay systems
/// to concurrently transmit packets over bounded async channels.
#[derive(Clone)]
pub struct NetworkSession {
    to_server_tx: mpsc::Sender<BytesMut>,
    state: Arc<AtomicU8>,
    stats: Arc<SessionStats>,
    shutdown_tx: broadcast::Sender<()>,
    _handle_guard: Arc<SessionHandleGuard>,
}

impl NetworkSession {
    /// Connects to a remote server address and performs security handshake negotiation.
    ///
    /// Returns the session handle and an async event receiver stream.
    pub async fn connect(
        addr: SocketAddr,
        config: SessionConfig,
    ) -> Result<(Self, mpsc::Receiver<SessionEvent>), SessionError> {
        let stream =
            match tokio::time::timeout(config.connect_timeout, TcpStream::connect(addr)).await {
                Ok(res) => res?,
                Err(_) => return Err(SessionError::ConnectTimeout(config.connect_timeout)),
            };

        Self::from_tcp_stream(stream, config).await
    }

    /// Connects to a remote host (DNS name or IP) and port, then performs security handshake negotiation.
    /// See docs/evidence/startup-auth-cipher-and-network-resilience.md §3.
    pub async fn connect_host(
        host: &str,
        port: u16,
        config: SessionConfig,
    ) -> Result<(Self, mpsc::Receiver<SessionEvent>), SessionError> {
        let stream =
            match tokio::time::timeout(config.connect_timeout, TcpStream::connect((host, port)))
                .await
            {
                Ok(res) => res?,
                Err(_) => return Err(SessionError::ConnectTimeout(config.connect_timeout)),
            };

        Self::from_tcp_stream(stream, config).await
    }

    /// Initializes a network session from an existing [`TcpStream`].
    ///
    /// Ideal for testing with mock servers or pre-connected sockets.
    pub async fn from_tcp_stream(
        stream: TcpStream,
        config: SessionConfig,
    ) -> Result<(Self, mpsc::Receiver<SessionEvent>), SessionError> {
        let _ = stream.set_nodelay(true);

        let state = Arc::new(AtomicU8::new(SessionState::Handshaking as u8));
        let stats = Arc::new(SessionStats::default());
        let (to_server_tx, mut to_server_rx) = mpsc::channel::<BytesMut>(config.channel_capacity);
        let (event_tx, event_rx) = mpsc::channel::<SessionEvent>(config.channel_capacity);
        let (shutdown_tx, _) = broadcast::channel::<()>(1);

        let (read_half, write_half) = stream.into_split();
        let mut reader = FramedReader::new(read_half, FramerMode::Standard, config.max_packet_size);
        let mut writer = FramedWriter::new(write_half, FramerMode::Standard);

        // Perform initial security handshake
        let handshake_keys =
            match tokio::time::timeout(config.handshake_timeout, reader.read_handshake()).await {
                Ok(res) => res?,
                Err(_) => return Err(SessionError::HandshakeTimeout(config.handshake_timeout)),
            };

        // Initialize cryptography and identify engines on both halves
        reader.enable_security(
            handshake_keys.recv_key,
            config.cipher_mode,
            config.identify_mode,
            handshake_keys.recv_key,
        );
        writer.enable_security(
            handshake_keys.send_key,
            config.cipher_mode,
            config.identify_mode,
            handshake_keys.send_key,
        );

        state.store(SessionState::Connected as u8, Ordering::Release);

        // Notify event listener of successful connection
        let _ = event_tx
            .send(SessionEvent::Connected {
                send_key: handshake_keys.send_key,
                recv_key: handshake_keys.recv_key,
                kind: handshake_keys.kind,
            })
            .await;

        let handle_guard = Arc::new(SessionHandleGuard {
            state: Arc::clone(&state),
            shutdown_tx: shutdown_tx.clone(),
        });

        let session = Self {
            to_server_tx: to_server_tx.clone(),
            state: Arc::clone(&state),
            stats: Arc::clone(&stats),
            shutdown_tx: shutdown_tx.clone(),
            _handle_guard: handle_guard,
        };

        // Shared thread-safe heartbeat and latency tracker
        let tracker = Arc::new(std::sync::Mutex::new(HeartbeatTracker::new(
            config.heartbeat.clone(),
            Instant::now(),
        )));

        // Spawn background reader loop
        let reader_state = Arc::clone(&state);
        let reader_stats = Arc::clone(&stats);
        let reader_tracker = Arc::clone(&tracker);
        let reader_event_tx = event_tx.clone();
        let mut reader_shutdown = shutdown_tx.subscribe();

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = reader_shutdown.recv() => {
                        break;
                    }
                    res = reader.read_packet() => {
                        match res {
                            Ok(packet) => {
                                reader_stats.packets_received.fetch_add(1, Ordering::Relaxed);
                                reader_stats.bytes_received.fetch_add(packet.len() as u64, Ordering::Relaxed);

                                let now = Instant::now();
                                if let Ok(mut tr) = reader_tracker.lock() {
                                    tr.record_activity(now);

                                    // Only the 9-byte JX2 `S2C_SyncTime` (`0x20`) frame is
                                    // interpreted as a heartbeat reply: `[0x20, u32 client_tick, u32 server_tick]`.
                                    if packet.len() == 9
                                        && packet[0] == crate::heartbeat::JX2_PONG_OPCODE_RESPONSE
                                    {
                                        let tick = u32::from_le_bytes([
                                            packet[1], packet[2], packet[3], packet[4],
                                        ]);
                                        tr.handle_pong(tick, now);
                                    }
                                }

                                if reader_event_tx.send(SessionEvent::Packet(packet)).await.is_err() {
                                    break;
                                }
                            }
                            Err(err) => {
                                let _ = reader_event_tx.send(SessionEvent::Error(err.to_string())).await;
                                break;
                            }
                        }
                    }
                }
            }
            reader_state.store(SessionState::Closed as u8, Ordering::Release);
            let _ = reader_event_tx.send(SessionEvent::Disconnected).await;
        });

        // Spawn background writer loop with vectorized batching
        let writer_state = Arc::clone(&state);
        let writer_stats = Arc::clone(&stats);
        let mut writer_shutdown = shutdown_tx.subscribe();

        tokio::spawn(async move {
            let mut batch = Vec::with_capacity(32);
            loop {
                tokio::select! {
                    _ = writer_shutdown.recv() => {
                        break;
                    }
                    item = to_server_rx.recv() => {
                        match item {
                            Some(first) => {
                                batch.push(first);
                                // Opportunistically drain up to 31 more queued packets without blocking
                                while batch.len() < 32 {
                                    match to_server_rx.try_recv() {
                                        Ok(pkt) => batch.push(pkt),
                                        Err(_) => break,
                                    }
                                }

                                let total_bytes: usize = batch.iter().map(|b| b.len()).sum();
                                let count = batch.len();

                                match writer.write_batch(&mut batch).await {
                                    Ok(_) => {
                                        writer_stats.packets_sent.fetch_add(count as u64, Ordering::Relaxed);
                                        writer_stats.bytes_sent.fetch_add(total_bytes as u64, Ordering::Relaxed);
                                    }
                                    Err(_) => {
                                        break;
                                    }
                                }
                                batch.clear();
                            }
                            None => break,
                        }
                    }
                }
            }
            writer_state.store(SessionState::Closed as u8, Ordering::Release);
        });

        // Spawn background heartbeat keeper loop
        let heartbeat_tracker = Arc::clone(&tracker);
        let heartbeat_state = Arc::clone(&state);
        let heartbeat_stats = Arc::clone(&stats);
        let heartbeat_event_tx = event_tx;
        let mut heartbeat_shutdown = shutdown_tx.subscribe();
        let heartbeat_shutdown_tx = shutdown_tx.clone();
        let ping_interval = config.heartbeat.ping_interval;
        let heartbeat_to_server_tx = to_server_tx.clone();

        tokio::spawn(async move {
            let mut timer = tokio::time::interval_at(
                tokio::time::Instant::now() + ping_interval,
                ping_interval,
            );
            timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

            loop {
                tokio::select! {
                    _ = heartbeat_shutdown.recv() => break,
                    _ = timer.tick() => {
                        if heartbeat_state.load(Ordering::Acquire) != SessionState::Connected as u8 {
                            break;
                        }
                        let now = Instant::now();
                        let (status, ping_to_send) = {
                            if let Ok(mut tr) = heartbeat_tracker.lock() {
                                let status = tr.check_status(now);
                                let ping_pkt = if status != HeartbeatStatus::TimedOut && tr.is_ping_due(now) {
                                    // Generate JX2 keepalive ping packet: [0x20, u32 client_tick]
                                    let tick = (std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .unwrap_or_default()
                                        .as_millis() & 0xffff_ffff) as u32;
                                    let _ = tr.next_jx2_ping(now, tick);
                                    let mut pkt = BytesMut::with_capacity(5);
                                    pkt.extend_from_slice(&[0x20]);
                                    pkt.extend_from_slice(&tick.to_le_bytes());
                                    Some(pkt)
                                } else {
                                    None
                                };

                                if let Some(rtt) = tr.latest_rtt() {
                                    heartbeat_stats.latest_rtt_ms.store(rtt.as_millis() as u32, Ordering::Relaxed);
                                }
                                if let Some(srtt) = tr.smoothed_rtt() {
                                    heartbeat_stats.smoothed_rtt_ms.store(srtt.as_millis() as u32, Ordering::Relaxed);
                                }

                                (status, ping_pkt)
                            } else {
                                (HeartbeatStatus::Healthy, None)
                            }
                        };

                        if let Some(pkt) = ping_to_send {
                            let _ = heartbeat_to_server_tx.send(pkt).await;
                        }

                        match status {
                            HeartbeatStatus::TimedOut => {
                                // Close state and enqueue TimedOut before waking reader/writer so Disconnected follows once.
                                heartbeat_state.store(SessionState::Closed as u8, Ordering::Release);
                                let _ = heartbeat_event_tx.send(SessionEvent::HeartbeatStatus(status)).await;
                                let _ = heartbeat_shutdown_tx.send(());
                                break;
                            }
                            HeartbeatStatus::HighLatency { .. } => {
                                let _ = heartbeat_event_tx.send(SessionEvent::HeartbeatStatus(status)).await;
                            }
                            HeartbeatStatus::Healthy => {}
                        }
                    }
                }
            }
        });

        Ok((session, event_rx))
    }

    /// Transmits an unencrypted packet payload asynchronously to the server.
    pub async fn send(&self, packet: BytesMut) -> Result<(), SessionError> {
        if !self.is_connected() {
            return Err(SessionError::NotConnected(self.state()));
        }
        self.to_server_tx
            .send(packet)
            .await
            .map_err(|_| SessionError::SendChannelFull)
    }

    /// Non-blocking attempt to transmit an unencrypted packet payload.
    pub fn try_send(&self, packet: BytesMut) -> Result<(), SessionError> {
        if !self.is_connected() {
            return Err(SessionError::NotConnected(self.state()));
        }
        self.to_server_tx
            .try_send(packet)
            .map_err(|_| SessionError::SendChannelFull)
    }

    /// Returns current connection state.
    pub fn state(&self) -> SessionState {
        SessionState::from(self.state.load(Ordering::Acquire))
    }

    /// Checks if the session is currently connected and active.
    pub fn is_connected(&self) -> bool {
        self.state() == SessionState::Connected
    }

    /// Closes the session and cleans up all background tasks cleanly.
    pub fn disconnect(&self) {
        self.state
            .store(SessionState::Closed as u8, Ordering::Release);
        let _ = self.shutdown_tx.send(());
    }

    /// Returns total number of packets dispatched across this session.
    pub fn packets_sent(&self) -> u64 {
        self.stats.packets_sent.load(Ordering::Relaxed)
    }

    /// Returns total number of packets received across this session.
    pub fn packets_received(&self) -> u64 {
        self.stats.packets_received.load(Ordering::Relaxed)
    }

    /// Returns the latest measured round-trip time in milliseconds.
    pub fn latest_rtt_ms(&self) -> u32 {
        self.stats.latest_rtt_ms.load(Ordering::Relaxed)
    }

    /// Returns the smoothed round-trip time in milliseconds.
    pub fn smoothed_rtt_ms(&self) -> u32 {
        self.stats.smoothed_rtt_ms.load(Ordering::Relaxed)
    }
}
