//! tokio-broadcast
//!
//! tokio-broadcast is a lightweight
//! and ergonomic wrapper over Tokio’s broadcast channel designed
//! for easy-to-use publish-subscribe messaging in async Rust applications.
//! It simplifies the native Tokio broadcast API by providing a straightforward
//! interface for broadcasting messages to multiple subscribers with minimal boilerplate.

mod broadcast;
mod broadcast_map;

pub use {broadcast::*, broadcast_map::*};

#[cfg(target_os = "linux")]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub(crate) use broadcast_map::issue_asymmetric_writer_barrier;
#[cfg(target_os = "windows")]
pub(crate) use broadcast_map::issue_asymmetric_writer_barrier;
pub(crate) use broadcast_map::{current_thread_token, ensure_membarrier_registered};

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    uint8x16_t, uint16x8_t, vandq_u16, vceqq_u8, vceqzq_u8, vcltzq_s8, vdupq_n_u8, vdupq_n_u16,
    vget_lane_u64, vld1q_u8, vminvq_u8, vreinterpret_u64_u8, vreinterpretq_s8_u8,
    vreinterpretq_u16_u8, vshrn_n_u16,
};
#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _MM_HINT_T0, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_prefetch,
    _mm_set1_epi8, _mm_setzero_si128,
};
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
use std::cell::Cell;
#[cfg(target_os = "windows")]
use std::sync::atomic::compiler_fence;
#[cfg(not(target_os = "windows"))]
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
#[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
use std::sync::atomic::fence;
#[cfg(target_os = "linux")]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
use std::sync::{Once, atomic::compiler_fence};
use std::{
    array,
    cell::UnsafeCell,
    fmt::{self, Debug},
    hash::BuildHasherDefault,
    hint::spin_loop,
    mem::{self, MaybeUninit},
    ops::{Deref, DerefMut},
    pin::{Pin, pin},
    ptr, slice, str,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
    thread::{self, Thread, ThreadId, yield_now},
};
#[cfg(test)]
use std::{sync::Barrier, thread::JoinHandle, time::Duration};
use {
    dashmap::DashMap,
    tokio::sync::{
        Notify,
        broadcast::error::{RecvError, SendError, TryRecvError},
        futures::Notified,
    },
    twox_hash::XxHash3_64,
};
