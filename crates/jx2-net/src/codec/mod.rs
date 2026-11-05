pub mod framer;

pub use framer::{
    encode_frame, FramerError, FramerMode, PacketFramer, RawFrame, DEFAULT_MAX_PACKET_SIZE,
};
