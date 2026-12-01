//! Zero-copy packet buffer, its arena pool and the batch that carries it.
//!
//! A [`PktBuf`] owns one page-aligned block of a [`hio_buf::BufPool`] and keeps
//! a `head` offset plus a visible `len`, so every prepend or append edits two
//! integers and never moves the payload. The block keeps a fixed reservation at
//! each end: headroom for overlay headers and transport metadata, tailroom for
//! an AEAD tag or trailer.
//!
//! A fresh block is not cleared. The buffer tracks the initialized interval
//! `init_lo..init_hi`, starts it empty at the headroom, and only writes zeros
//! where a call must expose previously untouched bytes as an initialized
//! `&[u8]`. A receive path that fills the block through [`PktBuf::rx_buf_mut`]
//! and [`PktBuf::commit_rx`] never pays for a zero pass at all.

use hio_buf::SizeClass;

use crate::ipv6::IPV6_HDR_LEN;

mod batch;
mod pkt;
mod pool;

pub use batch::PktBatch;
pub use pkt::PktBuf;
pub use pool::PktPool;

/// Default bytes reserved before every payload.
pub const DEF_HEADROOM: usize = 128;

/// Default bytes reserved after every payload.
pub const DEF_TAILROOM: usize = 32;

/// Packets a fresh batch can hold before its vector grows.
pub const BATCH_CAP: usize = 64;

/// Bytes of the largest pool block: the upper bound of headroom + tailroom +
/// payload capacity any configuration may request.
pub const fn max_block_byte() -> usize {
  SizeClass::K64.block_size()
}

/// Bytes of the pool block one [`PktPool::alloc_one`] with this geometry lands
/// in.
///
/// The request is exactly `headroom + tailroom + mtu`, so a backend that also
/// reserves room for the IPv6 header on top of the MTU has to add it here too;
/// [`cfg_fits_block`] already does, and rejects a geometry whose widest backend
/// request would leave the last block. `None` when the geometry fits no block.
/// A queue that keeps one slot per receive uses this to tell its control plane
/// the largest frame it can carry.
pub fn block_byte(headroom: u16, tailroom: u16, mtu: u32) -> Option<usize> {
  let total = usize::from(headroom)
    .checked_add(usize::from(tailroom))?
    .checked_add(mtu as usize)?;
  class_for(total).map(SizeClass::block_size)
}

/// Payload capacity of one pool block after both reservations.
///
/// A queue that keeps one slot per receive asks [`PktPool::alloc_one`] for
/// this capacity: the request lands in the same block [`block_byte`] names,
/// and the surplus joins the tailroom. `None` when the geometry fits no block.
pub fn block_cap(headroom: u16, tailroom: u16, mtu: u32) -> Option<usize> {
  block_byte(headroom, tailroom, mtu)?
    .checked_sub(usize::from(headroom))
    .and_then(|data| data.checked_sub(usize::from(tailroom)))
}

/// Whether one received packet still fits the largest pool block with the
/// configured reservations.
///
/// Every backend validates this at open time, so a queue that passes it never
/// fails its first receive for lack of room. Returns `false` on overflow.
pub fn cfg_fits_block(headroom: u16, tailroom: u16, mtu: u32) -> bool {
  usize::from(headroom)
    .checked_add(usize::from(tailroom))
    .and_then(|sum| sum.checked_add(mtu as usize))
    // A Linux queue reserves one block per frame plus the IPv6 header that every
    // frame already carries, so the widest backend request is what must fit.
    .and_then(|sum| sum.checked_add(IPV6_HDR_LEN))
    .is_some_and(|total| total <= max_block_byte())
}

/// Smallest served class that holds `total` bytes.
///
/// The 1 KB class of the pool is skipped: a minimum IPv6 MTU plus both
/// reservations never fits, so opening that arena would only waste a mapping.
/// A smaller request is rounded up to the 2 KB class instead.
#[inline]
fn class_for(total: usize) -> Option<SizeClass> {
  // `for_size` rejects a zero request, while an empty geometry still reports
  // the smallest served class so callers can size an idle queue.
  if total == 0 {
    return Some(SizeClass::K2);
  }
  SizeClass::for_size(total).map(|class| {
    if class == SizeClass::K1 {
      SizeClass::K2
    } else {
      class
    }
  })
}
