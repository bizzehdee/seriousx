//! The allocator's settings for the pictures that the decoder copies.

use std::{ffi::c_int, sync::Once};

unsafe extern "C" {
    fn mallopt(option: c_int, value: c_int) -> c_int;
}

/// Bionic's options, of Android 12 and later: how many freed large blocks
/// are kept, and the largest that is.
const M_CACHE_COUNT_MAX: c_int = -200;
const M_CACHE_SIZE_MAX: c_int = -201;
/// A few pictures in two planes each.
const KEPT_BLOCKS: c_int = 16;
/// Larger than a plane of 2160p.
const LARGEST_KEPT: c_int = 16 * 1024 * 1024;

/// Lets the memory of a shown picture serve the next one. By itself the
/// allocator gives large blocks back to the system, and a picture of 1440p
/// then took 7 ms to copy where it takes 2 ms (#272).
pub(crate) fn keep_large_blocks() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: each call sets one option of the allocator. One that it
        // does not know is refused, and changes nothing.
        let kept = unsafe {
            mallopt(M_CACHE_SIZE_MAX, LARGEST_KEPT) == 1
                && mallopt(M_CACHE_COUNT_MAX, KEPT_BLOCKS) == 1
        };
        tracing::debug!(kept, "large blocks of memory are kept for the next picture");
    });
}
