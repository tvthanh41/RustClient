//! Periodic Heartbeat, Keepalive, and Latency (RTT) Tracker.
//!
//! Provides automated 10-second ping interval scheduling, round-trip time (RTT)
//! measurement, Exponentially Weighted Moving Average (EWMA) smoothing, and 30-second
//! idle disconnection timeout detection.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Default interval between outbound Ping packets (10 seconds).
pub const DEFAULT_PING_INTERVAL: Duration = Duration::from_secs(10);

/// Default duration of silence before declaring connection timed out (30 seconds).
pub const DEFAULT_TIMEOUT_THRESHOLD: Duration = Duration::from_secs(30);

/// Default round-trip latency considered high (500 milliseconds).
pub const DEFAULT_HIGH_LATENCY_THRESHOLD: Duration = Duration::from_millis(500);

/// Binary payload length for standard Ping / Pong packets (4 bytes seq + 8 bytes timestamp = 12 bytes).
pub const PING_PAYLOAD_SIZE: usize = 12;

/// Standard JX2 wire ping packet size (1 byte opcode + 4 bytes client tick = 5 bytes).
pub const JX2_PING_PAYLOAD_SIZE: usize = 5;

/// JX2 client-to-server time synchronization / keepalive ping opcode (0x20).
pub const JX2_PING_OPCODE_SYNCTIME: u8 = 0x20;

/// JX2 server-to-client `S2C_SyncTime` pong response opcode (0x20, 9 bytes:
/// `[0x20, u32 client_tick, u32 server_tick]`).
pub const JX2_PONG_OPCODE_RESPONSE: u8 = 0x20;

/// 5-byte JX2 wire keepalive ping packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Jx2PingPacket {
    pub opcode: u8,
    pub client_tick: u32,
}

impl Jx2PingPacket {
    /// Creates a new 5-byte JX2 ping packet.
    #[inline]
    pub const fn new(opcode: u8, client_tick: u32) -> Self {
        Self {
            opcode,
            client_tick,
        }
    }

    /// Encodes into 5 bytes little-endian.
    #[inline]
    pub fn encode(&self) -> [u8; JX2_PING_PAYLOAD_SIZE] {
        let mut buf = [0u8; JX2_PING_PAYLOAD_SIZE];
        buf[0] = self.opcode;
        buf[1..5].copy_from_slice(&self.client_tick.to_le_bytes());
        buf
    }

    /// Deserializes a 5-byte JX2 ping packet.
    #[inline]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < JX2_PING_PAYLOAD_SIZE {
            return None;
        }
        let opcode = bytes[0];
        let client_tick = u32::from_le_bytes(bytes[1..5].try_into().ok()?);
        Some(Self {
            opcode,
            client_tick,
        })
    }
}

/// EWMA alpha factor for smoothed RTT: 0.125 (1/8 new sample, 7/8 historical).
const EWMA_ALPHA: f64 = 0.125;

/// Serialized payload for Ping and Pong heartbeat packets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PingPayload {
    /// Monotonically incrementing sequence identifier.
    pub seq: u32,
    /// Client-side timestamp in milliseconds when the ping was dispatched.
    pub timestamp_ms: u64,
}

impl PingPayload {
    /// Creates a new ping payload.
    pub const fn new(seq: u32, timestamp_ms: u64) -> Self {
        Self { seq, timestamp_ms }
    }

    /// Serializes payload into 12 bytes little-endian.
    pub fn encode(&self) -> [u8; PING_PAYLOAD_SIZE] {
        let mut buf = [0u8; PING_PAYLOAD_SIZE];
        buf[0..4].copy_from_slice(&self.seq.to_le_bytes());
        buf[4..12].copy_from_slice(&self.timestamp_ms.to_le_bytes());
        buf
    }

    /// Deserializes payload from a byte slice. Returns `None` if slice is shorter than 12 bytes.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < PING_PAYLOAD_SIZE {
            return None;
        }
        let seq = u32::from_le_bytes(bytes[0..4].try_into().ok()?);
        let timestamp_ms = u64::from_le_bytes(bytes[4..12].try_into().ok()?);
        Some(Self { seq, timestamp_ms })
    }
}

/// Configuration parameters for network heartbeat and keepalive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeartbeatConfig {
    /// Duration between consecutive Ping dispatches.
    pub ping_interval: Duration,
    /// Duration of server inactivity before triggering connection timeout.
    pub timeout_threshold: Duration,
    /// Round-trip latency threshold triggering high latency warning.
    pub high_latency_threshold: Duration,
}

impl Default for HeartbeatConfig {
    fn default() -> Self {
        Self {
            ping_interval: DEFAULT_PING_INTERVAL,
            timeout_threshold: DEFAULT_TIMEOUT_THRESHOLD,
            high_latency_threshold: DEFAULT_HIGH_LATENCY_THRESHOLD,
        }
    }
}

/// Health and latency status of the connection session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeartbeatStatus {
    /// Connection is active and latency is within normal parameters.
    Healthy,
    /// Connection is active but latest RTT exceeds the high latency threshold (>500ms).
    HighLatency { rtt: Duration },
    /// No packet or pong received within the timeout threshold (>30s).
    TimedOut,
}

/// Manages keepalive ping schedules, latency measurements, and idle timeouts.
#[derive(Debug)]
pub struct HeartbeatTracker {
    config: HeartbeatConfig,
    seq_counter: u32,
    pending_pings: HashMap<u32, Instant>,
    last_ping_sent_at: Option<Instant>,
    last_activity_at: Instant,
    latest_rtt: Option<Duration>,
    smoothed_rtt: Option<Duration>,
}

impl HeartbeatTracker {
    /// Creates a new tracker initialized at the given reference time.
    pub fn new(config: HeartbeatConfig, start_time: Instant) -> Self {
        Self {
            config,
            seq_counter: 0,
            pending_pings: HashMap::new(),
            last_ping_sent_at: None,
            last_activity_at: start_time,
            latest_rtt: None,
            smoothed_rtt: None,
        }
    }

    /// Returns the active configuration.
    pub fn config(&self) -> &HeartbeatConfig {
        &self.config
    }

    /// Generates the next ping payload to send and registers its dispatch timestamp.
    ///
    /// # Arguments
    /// * `now` - Monotonic clock instant of transmission.
    /// * `timestamp_ms` - Wall-clock timestamp in milliseconds (e.g. from UNIX epoch).
    pub fn next_ping(&mut self, now: Instant, timestamp_ms: u64) -> PingPayload {
        self.seq_counter = self.seq_counter.wrapping_add(1);
        let seq = self.seq_counter;

        self.pending_pings.insert(seq, now);
        self.last_ping_sent_at = Some(now);

        PingPayload::new(seq, timestamp_ms)
    }

    /// Generates the next 5-byte JX2 wire ping packet and registers its dispatch timestamp.
    pub fn next_jx2_ping(&mut self, now: Instant, tick: u32) -> Jx2PingPacket {
        self.pending_pings.insert(tick, now);
        self.last_ping_sent_at = Some(now);

        Jx2PingPacket::new(JX2_PING_OPCODE_SYNCTIME, tick)
    }

    /// Handles an incoming Pong response from the server matching a previously sent Ping.
    ///
    /// Calculates RTT, updates smoothed RTT using EWMA, and updates the activity timestamp.
    /// Returns `Some(rtt)` if the sequence matched a pending ping, or `None` if unknown.
    pub fn handle_pong(&mut self, seq: u32, now: Instant) -> Option<Duration> {
        self.record_activity(now);

        if let Some(sent_at) = self.pending_pings.remove(&seq) {
            let rtt = now.saturating_duration_since(sent_at);
            self.latest_rtt = Some(rtt);

            let new_smoothed = match self.smoothed_rtt {
                None => rtt,
                Some(prev) => {
                    let prev_secs = prev.as_secs_f64();
                    let cur_secs = rtt.as_secs_f64();
                    let smoothed_secs = (1.0 - EWMA_ALPHA) * prev_secs + EWMA_ALPHA * cur_secs;
                    Duration::from_secs_f64(smoothed_secs)
                }
            };
            self.smoothed_rtt = Some(new_smoothed);

            Some(rtt)
        } else {
            None
        }
    }

    /// Records inbound network activity from the server (any valid packet received).
    ///
    /// Resets the idle timeout clock.
    pub fn record_activity(&mut self, now: Instant) {
        self.last_activity_at = now;
    }

    /// Checks if a new Ping is due for transmission based on `ping_interval`.
    pub fn is_ping_due(&self, now: Instant) -> bool {
        match self.last_ping_sent_at {
            None => true,
            Some(last) => now.saturating_duration_since(last) >= self.config.ping_interval,
        }
    }

    /// Checks if the connection has exceeded `timeout_threshold` without receiving any packet.
    pub fn is_timed_out(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.last_activity_at) >= self.config.timeout_threshold
    }

    /// Evaluates current connection status (Healthy, HighLatency, or TimedOut).
    pub fn check_status(&self, now: Instant) -> HeartbeatStatus {
        if self.is_timed_out(now) {
            return HeartbeatStatus::TimedOut;
        }

        if let Some(rtt) = self.latest_rtt {
            if rtt >= self.config.high_latency_threshold {
                return HeartbeatStatus::HighLatency { rtt };
            }
        }

        HeartbeatStatus::Healthy
    }

    /// Returns the most recently measured instantaneous round-trip time.
    pub fn latest_rtt(&self) -> Option<Duration> {
        self.latest_rtt
    }

    /// Returns the smoothed round-trip time (EWMA).
    pub fn smoothed_rtt(&self) -> Option<Duration> {
        self.smoothed_rtt
    }

    /// Returns the number of unacknowledged pings currently pending.
    pub fn pending_count(&self) -> usize {
        self.pending_pings.len()
    }

    /// Removes pending pings older than `max_age` to prevent unbounded memory growth.
    pub fn prune_stale_pings(&mut self, now: Instant, max_age: Duration) {
        self.pending_pings
            .retain(|_, sent_at| now.saturating_duration_since(*sent_at) < max_age);
    }
}
