//! Packet metadata and the zero-copy head/tail buffer contracts.

use core::mem::size_of;

use crate::{NetId, Result};

/// Segmentation offload flavour carried by [`PktMeta`].
///
/// The discriminants are this contract's own numbering; a backend maps them to
/// the value it programs into the device. [`GsoKind::None`] is zero, so a
/// default-built descriptor means "no offload".
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GsoKind {
  /// No offload; one packet per buffer.
  #[default]
  None = 0,
  /// A TCP over IPv6 segment that the device may split.
  TcpV6 = 1,
  /// A UDP over IPv6 datagram that the device may split.
  UdpV6 = 2,
}

/// Per-packet descriptor metadata.
///
/// The struct rides beside every buffer through the batch, so it stays within
/// 16 bytes: two 64-bit words move per packet. The compile-time assertion
/// below fails the build if a later field pushes it past that budget.
///
/// Three states are expressible, and a backend has to map all of them:
///
/// - [`GsoKind::None`] with `needs_csum` clear: the packet is ready for the wire
///   as it is.
/// - [`GsoKind::None`] with `needs_csum` set: the layer-4 checksum field is
///   incomplete. `csum_start` and `csum_offset` locate it, with `0` meaning "not
///   specified": a `csum_start` of `0` means the layer-4 header starts right
///   after the fixed IPv6 header, and a `csum_offset` of `0` means the offset
///   follows from the next-header value (TCP 16, UDP 6). A consumer may accept
///   only the derived slots, so a non-zero offset is a hint rather than an
///   authority.
/// - a [`GsoKind`] other than `None`: `gso_size` is valid and the checksum
///   handling follows from `gso_kind`, not from the descriptor: this workspace
///   only carries fixed 40-byte IPv6 headers, so every consumer derives the
///   checksum slot from the offload flavour, tells a device with segmentation
///   offload that the checksum is partial (whatever `needs_csum` says, because
///   each segment needs its own), and rejects a packet whose headers do not
///   match the descriptor.
///
/// A backend that receives one of these packets from a device copies the
/// descriptor through unchanged; a backend that receives it from a virtual
/// network must not assume the checksum field is usable when `needs_csum` is set,
/// even on the GSO path.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PktMeta {
  /// Hash of the IPv6 flow, used to pick a queue and keep flow affinity.
  pub flow_hash: u32,
  /// Virtual network this packet belongs to.
  pub net_id: NetId,
  /// Payload bytes per segment when [`PktMeta::gso_kind`] is not
  /// [`GsoKind::None`].
  ///
  /// The count is the layer-4 payload of one segment: the IPv6 header and the
  /// transport header of the super-packet are repeated in every segment and are
  /// not part of it.
  pub gso_size: u16,
  /// Offset of the layer-4 header from the start of the payload; adding
  /// [`PktMeta::csum_offset`] locates the checksum field inside it.
  pub csum_start: u16,
  /// Offset of the checksum field within the layer-4 header.
  pub csum_offset: u16,
  /// Offload flavour of this packet.
  pub gso_kind: GsoKind,
  /// Whether the layer-4 checksum still has to be filled in, as described in
  /// the struct documentation.
  pub needs_csum: bool,
}

// The descriptor is copied per packet, so its width is part of the cost model.
const _: () = assert!(size_of::<PktMeta>() <= 16);

/// One packet with reserved space before and after the payload.
///
/// Every head and tail edit is a pointer offset on the backing allocation; no
/// method copies the payload. A caller that wants to prepend an encapsulation
/// header writes it into [`TunPkt::spare_head_mut`] and then commits the bytes
/// with [`TunPkt::push_head`], which is the same reservation an AEAD tag uses
/// through [`TunPkt::spare_tail_mut`] and [`TunPkt::push_tail`].
///
/// Every operation reports failure instead of truncating: a `false` or `None`
/// leaves the packet unchanged.
pub trait TunPkt {
  /// Payload bytes, i.e. the IPv6 packet itself.
  fn payload(&self) -> &[u8];

  /// Mutable payload bytes.
  fn payload_mut(&mut self) -> &mut [u8];

  /// Descriptor metadata of this packet.
  fn meta(&self) -> PktMeta;

  /// Replaces the descriptor metadata.
  fn set_meta(&mut self, meta: PktMeta);

  /// Bytes still free before the payload.
  fn headroom(&self) -> usize;

  /// Bytes still free after the payload.
  fn tailroom(&self) -> usize;

  /// Claims `n` bytes of headroom as the new payload prefix.
  ///
  /// Returns `false` when fewer than `n` bytes of headroom remain.
  fn push_head(&mut self, n: usize) -> bool;

  /// Releases `n` bytes from the front of the payload back into the headroom.
  ///
  /// Returns `false` when the payload is shorter than `n`.
  fn pull_head(&mut self, n: usize) -> bool;

  /// Writable window of `n` bytes immediately before the payload.
  ///
  /// Returns `None` when fewer than `n` bytes of headroom remain. The window is
  /// not part of the payload until [`TunPkt::push_head`] claims it.
  fn spare_head_mut(&mut self, n: usize) -> Option<&mut [u8]>;

  /// Extends the payload by `n` bytes taken from the tailroom.
  ///
  /// Returns `false` when fewer than `n` bytes of tailroom remain.
  fn push_tail(&mut self, n: usize) -> bool;

  /// Releases `n` bytes from the end of the payload back into the tailroom.
  ///
  /// Returns `false` when the payload is shorter than `n`.
  fn pull_tail(&mut self, n: usize) -> bool;

  /// Writable window of `n` bytes immediately after the payload.
  ///
  /// Returns `None` when fewer than `n` bytes of tailroom remain. The window is
  /// not part of the payload until [`TunPkt::push_tail`] claims it.
  fn spare_tail_mut(&mut self, n: usize) -> Option<&mut [u8]>;

  /// Sets the payload length, growing into the tailroom or shrinking back into
  /// it.
  ///
  /// A receive path uses this after a read fills the payload. Returns `false`
  /// when the backing buffer cannot hold `len` bytes from the current payload
  /// start.
  fn set_payload_len(&mut self, len: usize) -> bool;
}

/// Batch of packets moved between the device and a virtual network.
///
/// A batch borrows the pool that allocated it, so it also allocates its
/// packets: a virtual network on the transmit path calls
/// [`TunBatch::alloc_one`] and never touches the pool itself.
pub trait TunBatch {
  /// Packet type held by this batch.
  type Pkt: TunPkt;

  /// Number of packets in the batch.
  fn len(&self) -> usize;

  /// Whether the batch holds no packet.
  fn is_empty(&self) -> bool;

  /// Drops every packet, keeping the batch allocation for reuse.
  fn clear(&mut self);

  /// Appends one packet.
  fn push(&mut self, pkt: Self::Pkt);

  /// Removes and returns the last packet.
  fn pop(&mut self) -> Option<Self::Pkt>;

  /// Packets in arrival order.
  fn slice(&self) -> &[Self::Pkt];

  /// Packets in arrival order, mutably.
  fn slice_mut(&mut self) -> &mut [Self::Pkt];

  /// Drops the first `n` packets, preserving the order of the remaining tail.
  ///
  /// A send path removes the prefix a device accepted this way; `n` larger
  /// than [`TunBatch::len`] drops the whole batch.
  fn drop_front(&mut self, n: usize);

  /// Allocates one empty packet with the given reservations and capacity.
  ///
  /// # Errors
  ///
  /// Returns [`crate::TunError::NoSpace`] when the pool cannot satisfy the
  /// combined size.
  fn alloc_one(&mut self, headroom: usize, tailroom: usize, cap: usize) -> Result<Self::Pkt>;
}
