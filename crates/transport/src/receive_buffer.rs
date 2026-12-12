//! The size of the socket's receive buffer that the transport asks for
//! (T155, #194).

/// A size of the socket's receive buffer, in KiB, within
/// [`ReceiveBuffer::LIMITS`]. The system may give less: Linux caps it at
/// `net.core.rmem_max`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReceiveBuffer(u32);

impl ReceiveBuffer {
    /// From 256 KiB, above Linux's usual 208 KiB, to 16 MiB, about 5 s of
    /// a 27 Mbit/s stream.
    pub const LIMITS: std::ops::RangeInclusive<u32> = 256..=16_384;
    /// 2 MiB, as the owner decided (#194): room for the longest stall
    /// measured in T155 with FFmpeg several times over, with the kernel's
    /// bookkeeping for each packet.
    pub const DEFAULT: Self = Self(2048);

    /// The size of `kib` KiB; none outside [`Self::LIMITS`].
    pub fn from_kib(kib: u32) -> Option<Self> {
        Self::LIMITS.contains(&kib).then_some(Self(kib))
    }

    pub fn kib(self) -> u32 {
        self.0
    }

    pub(crate) fn bytes(self) -> usize {
        self.0 as usize * 1024
    }
}

impl Default for ReceiveBuffer {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_is_taken_only_within_the_limits() {
        assert_eq!(ReceiveBuffer::from_kib(255), None);
        assert_eq!(
            ReceiveBuffer::from_kib(256).map(ReceiveBuffer::kib),
            Some(256)
        );
        assert_eq!(
            ReceiveBuffer::from_kib(16_384).map(ReceiveBuffer::bytes),
            Some(16 * 1024 * 1024)
        );
        assert_eq!(ReceiveBuffer::from_kib(16_385), None);
        assert_eq!(ReceiveBuffer::from_kib(0), None);
    }

    #[test]
    fn the_default_is_two_mebibytes() {
        assert_eq!(ReceiveBuffer::default().bytes(), 2 * 1024 * 1024);
        assert!(ReceiveBuffer::LIMITS.contains(&ReceiveBuffer::DEFAULT.kib()));
    }
}
