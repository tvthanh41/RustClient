use std::time::Duration;

use bytes::BytesMut;
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use tokio::time::{self, Interval, MissedTickBehavior};

pub(super) struct GameHeartbeat {
    interval: Interval,
    frame: BytesMut,
}

impl GameHeartbeat {
    pub(super) async fn new() -> Self {
        let frame = ProtocolDispatcher::new()
            .encode_s2c(&ServerPacket::SyncTime {
                server_tick: 0,
                client_tick: 0,
            })
            .expect("encode SyncTime heartbeat");
        let mut interval = time::interval(Duration::from_secs(3));
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        interval.tick().await;
        Self {
            interval,
            frame: BytesMut::from(&frame[..]),
        }
    }

    pub(super) async fn tick(&mut self) -> BytesMut {
        self.interval.tick().await;
        self.frame.clone()
    }
}
