#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(unreachable_pub)]
//! Zero-copy IPv6 packet buffer, parser, checksum and GRO/GSO engine.
//!
//! The crate sits between a platform backend and a virtual network. It owns no
//! device and no runtime:
//!
//! - [`PktBuf`] wraps one page-aligned block of [`hio_buf::BufPool`] and keeps
//!   its headroom and tailroom as pointer offsets, so a prepended overlay
//!   header or an appended AEAD tag never moves the payload.
//! - [`PktPool`] narrows the arena pool to the four classes a packet needs, and
//!   [`PktBatch`] carries packets in arrival order while reusing its vector.
//! - [`Ipv6View`] parses the fixed IPv6 header in one bounds check, and
//!   [`should_keep`] drops the link-local and multicast noise an operating
//!   system injects on a TUN device.
//! - [`fill_l4_csum`] completes a TCP/UDP checksum over the IPv6 pseudo-header.
//! - [`gso_split`] segments one super-packet on transmit, and [`GroTable`]
//!   coalesces segments on receive while preserving each packet's `net_id` and
//!   `flow_hash`.

mod buf;
mod csum;
mod error;
mod flow;
mod gro;
mod gso;
mod ipv6;
#[cfg(feature = "test-util")]
mod test_util;
mod wire;

pub use buf::{
  BATCH_CAP, DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktBuf, PktPool, block_byte, block_cap,
  cfg_fits_block, max_block_byte,
};
pub use csum::{compute_partial_csum, csum_fold, fill_l4_csum, inet_csum, ipv6_pseudo_sum};
pub use error::PktError;
pub(crate) use error::Result;
pub use flow::FlowKey;
pub use gro::{GroTable, UDP_GSO_SEG_MAX};
pub use gso::{GSO_SEG_MAX, gso_split, gso_split_with, wire_ready};
pub use ipv6::{
  FilterCfg, IPV6_HDR_LEN, Ipv6View, PROTO_ICMPV6, PROTO_TCP, PROTO_UDP, should_keep,
};
#[cfg(feature = "test-util")]
pub use test_util::{echo_swap, tcp6, udp6, udp6_flow};
