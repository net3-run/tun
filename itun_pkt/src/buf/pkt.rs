//! One packet with reserved headroom and tailroom over a pooled block.

use core::{
  fmt::{self, Debug, Formatter},
  mem::MaybeUninit,
  ptr, slice,
};

use hio_buf::PooledBuf;
use itun_trait::{PktMeta, TunPkt};

/// One packet with reserved space before and after the payload.
///
/// The backing block stays at one address for the whole lifetime of the value,
/// so a caller may cache the block pointer and observe that head and tail edits
/// only move offsets inside it.
pub struct PktBuf {
  /// Whole allocation kept alive for its pool slot.
  buf: PooledBuf,
  /// Offset of the payload inside `buf`.
  head: usize,
  /// Payload byte count.
  len: usize,
  /// First initialized byte of the block.
  init_lo: usize,
  /// One past the last initialized byte of the block.
  init_hi: usize,
  /// Descriptor carried through the batch.
  meta: PktMeta,
}

impl PktBuf {
  /// Wraps one pool block and parks the payload after `headroom` bytes.
  ///
  /// Nothing is cleared: the initialized interval starts empty at the payload
  /// position, and the first call that exposes payload or spare bytes
  /// initializes exactly that edge.
  pub(super) fn from_pooled(buf: PooledBuf, headroom: usize) -> Option<Self> {
    let cap = buf.cap();
    if headroom > cap {
      return None;
    }
    Some(Self {
      buf,
      head: headroom,
      len: 0,
      init_lo: headroom,
      init_hi: headroom,
      meta: PktMeta::default(),
    })
  }

  /// Bytes in the backing block, headroom and tailroom included.
  ///
  /// Only the pool tests need this whole-block size; release builds reach the
  /// block through the [`TunPkt`] accessors instead.
  #[cfg(feature = "test-util")]
  #[inline]
  pub fn cap(&self) -> usize {
    self.buf.cap()
  }

  /// Whole allocation owned by this packet, from the first headroom byte to
  /// the last tailroom byte.
  ///
  /// Exposes the block for whole-region introspection (the pool tests assert
  /// pointer stability and initialization edges through it); every byte
  /// outside the previous initialized interval is zeroed first. A backend that
  /// hands the region to the kernel in one call can use it as the single
  /// iovec base.
  #[cfg(feature = "test-util")]
  #[inline]
  pub fn raw_buf_mut(&mut self) -> &mut [u8] {
    let cap = self.buf.cap();
    if self.init_lo > 0 {
      self.zero_init(0, self.init_lo);
      self.init_lo = 0;
    }
    if self.init_hi < cap {
      self.zero_init(self.init_hi, cap);
      self.init_hi = cap;
    }
    // SAFETY: every byte of the block is initialized now, `PooledBuf::as_mut_ptr`
    // covers `0..cap`, and `&mut self` makes this the sole accessor.
    unsafe { slice::from_raw_parts_mut(self.buf.as_mut_ptr(), cap) }
  }

  /// Initializes `lo..hi` of the block to zero.
  #[inline]
  fn zero_init(&mut self, lo: usize, hi: usize) {
    debug_assert!(lo < hi && hi <= self.buf.cap());
    // SAFETY: `lo..hi` lies inside `0..cap` of the block this packet owns,
    // `PooledBuf::as_mut_ptr` exposes the whole backing block, and zero is a
    // valid byte.
    unsafe {
      self.buf.as_mut_ptr().add(lo).write_bytes(0, hi - lo);
    }
  }

  /// Writable bytes from `head - prefix` to the end of the block for a kernel
  /// receive call.
  ///
  /// The bytes stay possibly uninitialized: neither offset changes until
  /// [`PktBuf::commit_rx`] accepts what the kernel reported. Returns `None`
  /// when `prefix` exceeds the headroom.
  #[inline]
  pub fn rx_buf_mut(&mut self, prefix: usize) -> Option<&mut [MaybeUninit<u8>]> {
    let at = self.head.checked_sub(prefix)?;
    // SAFETY: `PooledBuf::len` stays zero for the whole lifetime of a
    // `PktBuf` (this type tracks `init_lo..init_hi` itself and never calls
    // `set_len` or `open_mut`), so the visible prefix the contract protects is
    // empty.
    Some(&mut unsafe { self.buf.as_uninit_mut() }[at..])
  }

  /// Commits `total` bytes a kernel receive call wrote starting at the pointer
  /// [`PktBuf::rx_buf_mut`] returned.
  ///
  /// Moves the payload start back by `prefix` and makes the written range the
  /// new payload, so a backend can reserve and strip its own header without an
  /// extra copy.
  ///
  /// # Safety
  ///
  /// Whenever this returns `true`, the kernel must have initialized `total`
  /// bytes beginning at the address [`PktBuf::rx_buf_mut`] returned for the
  /// same `prefix`.
  #[inline]
  pub unsafe fn commit_rx(&mut self, prefix: usize, total: usize) -> bool {
    let Some(at) = self.head.checked_sub(prefix) else {
      return false;
    };
    if total > self.buf.cap() - at {
      return false;
    }
    self.head = at;
    self.len = total;
    self.init_lo = at;
    self.init_hi = at + total;
    true
  }

  /// Appends `src` to the payload by copying it into the tailroom.
  ///
  /// Writes the bytes directly, without zeroing the destination first, so a
  /// caller that fills the payload itself pays one copy and no clear pass.
  /// Returns `false` when the bytes do not fit.
  #[inline]
  pub fn put_payload(&mut self, src: &[u8]) -> bool {
    let Some(len) = self.len.checked_add(src.len()) else {
      return false;
    };
    let at = self.head + self.len;
    let Some(end) = self
      .head
      .checked_add(len)
      .filter(|&end| end <= self.buf.cap())
    else {
      return false;
    };
    // SAFETY: `at..end` lies inside `0..cap` of the block this packet owns,
    // `PooledBuf::as_mut_ptr` exposes the whole writable allocation, `src` has
    // that length, and `&mut self` prevents aliasing.
    unsafe {
      ptr::copy_nonoverlapping(src.as_ptr(), self.buf.as_mut_ptr().add(at), src.len());
    }
    self.len = len;
    if end > self.init_hi {
      self.init_hi = end;
    }
    true
  }

  /// Appends `len` bytes by letting `write` initialize the writable tail window
  /// directly without a prior zero fill.
  ///
  /// # Safety
  ///
  /// `write` must initialize all `len` bytes starting at the passed `*mut u8`
  /// before returning whenever it returns normally.
  #[inline]
  pub(crate) unsafe fn put_payload_with<R>(
    &mut self,
    len: usize,
    write: impl FnOnce(*mut u8) -> R,
  ) -> Option<R> {
    let next_len = self.len.checked_add(len)?;
    let at = self.head + self.len;
    let end = self
      .head
      .checked_add(next_len)
      .filter(|&end| end <= self.buf.cap())?;
    // SAFETY: `at..end` lies inside `0..cap` of the block this packet owns,
    // `PooledBuf::as_mut_ptr` exposes the whole writable allocation, and `&mut self`
    // guarantees exclusive access for the duration of `write`.
    let out = write(unsafe { self.buf.as_mut_ptr().add(at) });
    self.len = next_len;
    if end > self.init_hi {
      self.init_hi = end;
    }
    Some(out)
  }
}

impl TunPkt for PktBuf {
  #[inline]
  fn payload(&self) -> &[u8] {
    debug_assert!(self.init_lo <= self.head && self.head + self.len <= self.init_hi);
    // SAFETY: the payload is an initialized subrange of `init_lo..init_hi`
    // within `0..cap`, and `PooledBuf::as_ptr` covers the whole block.
    unsafe { slice::from_raw_parts(self.buf.as_ptr().add(self.head), self.len) }
  }

  #[inline]
  fn payload_mut(&mut self) -> &mut [u8] {
    debug_assert!(self.init_lo <= self.head && self.head + self.len <= self.init_hi);
    // SAFETY: as in `payload`, and `&mut self` makes this the block's sole
    // writer through `PooledBuf::as_mut_ptr`.
    unsafe { slice::from_raw_parts_mut(self.buf.as_mut_ptr().add(self.head), self.len) }
  }

  #[inline]
  fn meta(&self) -> PktMeta {
    self.meta
  }

  #[inline]
  fn set_meta(&mut self, meta: PktMeta) {
    self.meta = meta;
  }

  #[inline]
  fn headroom(&self) -> usize {
    self.head
  }

  #[inline]
  fn tailroom(&self) -> usize {
    self.buf.cap() - self.head - self.len
  }

  #[inline]
  fn push_head(&mut self, n: usize) -> bool {
    let Some(at) = self.head.checked_sub(n) else {
      return false;
    };
    if at < self.init_lo {
      self.zero_init(at, self.init_lo);
      self.init_lo = at;
    }
    self.head = at;
    self.len += n;
    true
  }

  #[inline]
  fn pull_head(&mut self, n: usize) -> bool {
    if n > self.len {
      return false;
    }
    self.head += n;
    self.len -= n;
    true
  }

  #[inline]
  fn spare_head_mut(&mut self, n: usize) -> Option<&mut [u8]> {
    let at = self.head.checked_sub(n)?;
    if at < self.init_lo {
      self.zero_init(at, self.init_lo);
      self.init_lo = at;
    }
    // SAFETY: `at..head` is initialized above or was already inside the
    // initialized interval, and `PooledBuf::as_mut_ptr` covers `0..cap`.
    Some(unsafe { slice::from_raw_parts_mut(self.buf.as_mut_ptr().add(at), n) })
  }

  #[inline]
  fn push_tail(&mut self, n: usize) -> bool {
    if n > self.tailroom() {
      return false;
    }
    let end = self.head + self.len + n;
    if end > self.init_hi {
      self.zero_init(self.init_hi, end);
      self.init_hi = end;
    }
    self.len += n;
    true
  }

  #[inline]
  fn pull_tail(&mut self, n: usize) -> bool {
    if n > self.len {
      return false;
    }
    self.len -= n;
    true
  }

  #[inline]
  fn spare_tail_mut(&mut self, n: usize) -> Option<&mut [u8]> {
    if n > self.tailroom() {
      return None;
    }
    let at = self.head + self.len;
    let end = at + n;
    if end > self.init_hi {
      self.zero_init(self.init_hi, end);
      self.init_hi = end;
    }
    // SAFETY: `at..end` is initialized above or was already inside the
    // initialized interval, and `PooledBuf::as_mut_ptr` covers `0..cap`.
    Some(unsafe { slice::from_raw_parts_mut(self.buf.as_mut_ptr().add(at), n) })
  }

  #[inline]
  fn set_payload_len(&mut self, len: usize) -> bool {
    let Some(end) = self
      .head
      .checked_add(len)
      .filter(|&end| end <= self.buf.cap())
    else {
      return false;
    };
    if end > self.init_hi {
      self.zero_init(self.init_hi, end);
      self.init_hi = end;
    }
    self.len = len;
    true
  }
}

impl Debug for PktBuf {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("PktBuf")
      .field("head", &self.head)
      .field("len", &self.len)
      .field("cap", &self.buf.cap())
      .field("meta", &self.meta)
      .finish()
  }
}
