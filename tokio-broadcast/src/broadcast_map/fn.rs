use super::*;

/// Issues a non-faulting L1 cache read prefetch hint for `ptr`.
///
/// # Arguments
///
/// - `*const T` - Address of the cache line to prefetch.
#[inline(always)]
pub(crate) unsafe fn prefetch_l1<T>(ptr: *const T) {
    #[cfg(target_arch = "aarch64")]
    unsafe {
        asm!(
            "prfm pldl1keep, [{ptr}]",
            ptr = in(reg) ptr,
            options(nostack, preserves_flags, readonly),
        );
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        _mm_prefetch(ptr.cast::<i8>(), _MM_HINT_T0);
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let _: *const T = ptr;
    }
}

/// Computes a 128-bit product of `lhs` and `rhs` folded by XORing high and low 64-bit halves.
///
/// # Arguments
///
/// - `u64` - Left 64-bit multiplicand.
/// - `u64` - Right 64-bit multiplicand.
///
/// # Returns
///
/// - `u64` - Folded 64-bit mixed value with full bit avalanche.
#[inline(always)]
pub(crate) fn folded_mul(lhs: u64, rhs: u64) -> u64 {
    let product: u128 = (lhs as u128).wrapping_mul(rhs as u128);
    (product as u64) ^ ((product >> 64) as u64)
}

/// Reads an unaligned little-endian `u64` at byte `offset` from `ptr`.
///
/// # Arguments
///
/// - `*const u8` - Base byte pointer.
/// - `usize` - Byte offset with at least 8 readable bytes remaining.
///
/// # Returns
///
/// - `u64` - Little-endian 64-bit integer.
#[inline(always)]
pub(crate) unsafe fn read_u64_le_at(ptr: *const u8, offset: usize) -> u64 {
    u64::from_le(unsafe { ptr.add(offset).cast::<u64>().read_unaligned() })
}

/// Returns a bitmask with the MSB set in each byte lane of `word` that equals zero.
///
/// # Arguments
///
/// - `u64` - Eight packed 1-byte control tags.
///
/// # Returns
///
/// - `u64` - Lane mask with `0x80` set for every zero byte.
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
#[cfg(not(target_arch = "x86_64"))]
#[inline(always)]
pub(crate) fn swar_match_zero(word: u64) -> u64 {
    word.wrapping_sub(SWAR_LO_BYTES) & !word & SWAR_HI_BYTES
}

/// Returns a bitmask with the MSB set in each byte lane of `word` that equals `needle`.
///
/// # Arguments
///
/// - `u64` - Eight packed 1-byte control tags.
/// - `u8` - Target tag byte to match across all eight lanes.
///
/// # Returns
///
/// - `u64` - Lane mask with `0x80` set for every matching byte.
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
#[cfg(not(target_arch = "x86_64"))]
#[inline(always)]
pub(crate) fn swar_match_byte(word: u64, needle: u8) -> u64 {
    let diff: u64 = word ^ SWAR_LO_BYTES.wrapping_mul(needle as u64);
    swar_match_zero(diff)
}

/// Reads an unaligned little-endian `u32` at byte `offset` from `ptr`.
///
/// # Arguments
///
/// - `*const u8` - Base byte pointer.
/// - `usize` - Byte offset with at least 4 readable bytes remaining.
///
/// # Returns
///
/// - `u64` - Zero-extended little-endian 32-bit integer.
#[inline(always)]
unsafe fn read_u32_le_at(ptr: *const u8, offset: usize) -> u64 {
    u32::from_le(unsafe { ptr.add(offset).cast::<u32>().read_unaligned() }) as u64
}

/// Out-of-line streaming hash path for byte slices longer than 16 bytes.
///
/// # Arguments
///
/// - `u64` - Initial hash state seed.
/// - `&[u8]` - Byte slice with length strictly greater than 16.
///
/// # Returns
///
/// - `u64` - Finalized 64-bit hash value.
#[inline(never)]
fn hash_bytes_long(seed: u64, input: &[u8]) -> u64 {
    let len: usize = input.len();
    let ptr: *const u8 = input.as_ptr();
    let mut state: u64 = seed;
    let mut offset: usize = 0;
    while len - offset > 16 {
        let w0: u64 = unsafe { read_u64_le_at(ptr, offset) };
        let w1: u64 = unsafe { read_u64_le_at(ptr, offset + 8) };
        state = folded_mul(w0 ^ HASH_SECRET_0, w1 ^ state);
        offset += 16;
    }
    let a: u64 = unsafe { read_u64_le_at(ptr, len - 16) };
    let b: u64 = unsafe { read_u64_le_at(ptr, len - 8) }.rotate_left(32);
    folded_mul(a ^ HASH_SECRET_1 ^ (len as u64), b ^ state ^ HASH_SECRET_2)
}

/// Hashes an arbitrary byte slice into a high-avalanche 64-bit digest.
///
/// # Arguments
///
/// - `u64` - Initial hash state seed.
/// - `&[u8]` - Byte slice to hash.
///
/// # Returns
///
/// - `u64` - Finalized 64-bit hash value.
#[inline(always)]
pub(crate) fn hash_bytes(seed: u64, input: &[u8]) -> u64 {
    let len: usize = input.len();
    if len > 16 {
        return hash_bytes_long(seed, input);
    }
    let ptr: *const u8 = input.as_ptr();
    let (a, b): (u64, u64) = if len >= 8 {
        (
            unsafe { read_u64_le_at(ptr, 0) },
            unsafe { read_u64_le_at(ptr, len - 8) }.rotate_left(32),
        )
    } else if len >= 4 {
        (
            unsafe { read_u32_le_at(ptr, 0) },
            unsafe { read_u32_le_at(ptr, len - 4) }.rotate_left(32),
        )
    } else if len > 0 {
        let v: u64 = ((unsafe { *ptr } as u64) << 45)
            | ((unsafe { *ptr.add(len >> 1) } as u64) << 24)
            | (unsafe { *ptr.add(len - 1) } as u64);
        (v, 0)
    } else {
        (0, 0)
    };
    folded_mul(a ^ HASH_SECRET_1 ^ (len as u64), b ^ seed ^ HASH_SECRET_2)
}

/// Hashes two independent byte slices concurrently to expose 128-bit multiply ILP in batch sends.
///
/// # Arguments
///
/// - `u64` - Initial hash state seed.
/// - `&[u8]` - First byte slice to hash.
/// - `&[u8]` - Second byte slice to hash.
///
/// # Returns
///
/// - `(u64, u64)` - Finalized 64-bit hash digests for `(a, b)`.
#[inline(always)]
pub(crate) fn hash_bytes_pair(seed: u64, a: &[u8], b: &[u8]) -> (u64, u64) {
    let a_len: usize = a.len();
    let b_len: usize = b.len();
    if (a_len.wrapping_sub(8) <= 8) & (b_len.wrapping_sub(8) <= 8) {
        let a_ptr: *const u8 = a.as_ptr();
        let b_ptr: *const u8 = b.as_ptr();
        let a0: u64 = unsafe { read_u64_le_at(a_ptr, 0) };
        let a1: u64 = unsafe { read_u64_le_at(a_ptr, a_len - 8) }.rotate_left(32);
        let b0: u64 = unsafe { read_u64_le_at(b_ptr, 0) };
        let b1: u64 = unsafe { read_u64_le_at(b_ptr, b_len - 8) }.rotate_left(32);
        let seed_mix: u64 = seed ^ HASH_SECRET_2;
        let ha: u64 = folded_mul(a0 ^ HASH_SECRET_1 ^ (a_len as u64), a1 ^ seed_mix);
        let hb: u64 = folded_mul(b0 ^ HASH_SECRET_1 ^ (b_len as u64), b1 ^ seed_mix);
        return (ha, hb);
    }
    (hash_bytes(seed, a), hash_bytes(seed, b))
}

/// Out-of-line byte equality path for slices longer than 16 bytes or shorter than 4 bytes.
///
/// # Arguments
///
/// - `&[u8]` - First byte slice.
/// - `&[u8]` - Second byte slice of identical length.
///
/// # Returns
///
/// - `bool` - `true` if both slices are identical.
#[inline(never)]
fn fast_bytes_eq_fallback(a: &[u8], b: &[u8]) -> bool {
    a == b
}

/// Compares two byte slices with an inline unaligned word fast path for short keys (`4..=16` bytes).
///
/// # Arguments
///
/// - `&[u8]` - First byte slice.
/// - `&[u8]` - Second byte slice.
///
/// # Returns
///
/// - `bool` - `true` if both slices are identical.
#[inline(always)]
pub(crate) fn fast_bytes_eq(a: &[u8], b: &[u8]) -> bool {
    let len: usize = a.len();
    if len != b.len() {
        return false;
    }
    if ptr::eq(a.as_ptr(), b.as_ptr()) {
        return true;
    }
    if len <= 16 {
        let a_ptr: *const u8 = a.as_ptr();
        let b_ptr: *const u8 = b.as_ptr();
        if len >= 8 {
            let diff_lo: u64 = unsafe { read_u64_le_at(a_ptr, 0) ^ read_u64_le_at(b_ptr, 0) };
            let diff_hi: u64 =
                unsafe { read_u64_le_at(a_ptr, len - 8) ^ read_u64_le_at(b_ptr, len - 8) };
            return (diff_lo | diff_hi) == 0;
        }
        if len >= 4 {
            let diff_lo: u64 = unsafe { read_u32_le_at(a_ptr, 0) ^ read_u32_le_at(b_ptr, 0) };
            let diff_hi: u64 =
                unsafe { read_u32_le_at(a_ptr, len - 4) ^ read_u32_le_at(b_ptr, len - 4) };
            return (diff_lo | diff_hi) == 0;
        }
    }
    fast_bytes_eq_fallback(a, b)
}

/// Returns a non-zero odd thread token unique to the calling OS thread.
///
/// Uses a single `mrs tpidrro_el0` register read on macOS ARM64 and the cached
/// per-thread slot counter on all other targets.
///
/// # Returns
///
/// - `u64` - Non-zero odd thread identifier (never `0` or `2`).
#[inline(always)]
pub(crate) fn current_thread_token() -> u64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        let raw: u64;
        unsafe {
            asm!(
                "mrs {}, tpidrro_el0",
                out(reg) raw,
                options(pure, nomem, nostack, preserves_flags),
            );
        }
        (raw & !7) | 1
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let raw_id: usize = THREAD_READER_SLOT.with(|cell: &Cell<usize>| {
            let cached: usize = cell.get();
            if cached != READER_SLOT_UNINIT {
                return cached;
            }
            let assigned: usize = NEXT_READER_SLOT.fetch_add(1, Ordering::Relaxed);
            cell.set(assigned);
            assigned
        });
        ((raw_id as u64) << 1) | 1
    }
}

/// Registers Linux `MEMBARRIER_CMD_PRIVATE_EXPEDITED` once per process for zero-fence fast paths.
#[inline(always)]
pub(crate) fn ensure_membarrier_registered() {
    #[cfg(target_os = "linux")]
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    MEMBARRIER_REGISTERED.call_once(|| {
        unsafe extern "C" {
            /// Invokes the raw Linux `syscall` entry point for process-wide membarrier registration.
            ///
            /// # Arguments
            ///
            /// - `isize` - Kernel syscall number.
            /// - `...` - Variadic syscall arguments.
            ///
            /// # Returns
            ///
            /// - `isize` - Kernel return code.
            fn syscall(num: isize, ...) -> isize;
        }
        let _: isize = unsafe {
            syscall(
                SYS_MEMBARRIER,
                MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED,
                0i32,
            )
        };
    });
}

/// Issues an asymmetric process-wide memory barrier on Linux and Windows.
#[inline(always)]
pub(crate) fn issue_asymmetric_writer_barrier() {
    #[cfg(target_os = "linux")]
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        unsafe extern "C" {
            /// Invokes the raw Linux `syscall` entry point for expedited private membarrier.
            ///
            /// # Arguments
            ///
            /// - `isize` - Kernel syscall number.
            /// - `...` - Variadic syscall arguments.
            ///
            /// # Returns
            ///
            /// - `isize` - Kernel return code.
            fn syscall(num: isize, ...) -> isize;
        }
        let _: isize = unsafe { syscall(SYS_MEMBARRIER, MEMBARRIER_CMD_PRIVATE_EXPEDITED, 0i32) };
    }
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            /// Flushes write buffers across all processor cores in the current process.
            fn FlushProcessWriteBuffers();
        }
        unsafe {
            FlushProcessWriteBuffers();
        }
    }
    #[cfg(not(target_os = "windows"))]
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
    {
        fence(Ordering::SeqCst);
    }
}
