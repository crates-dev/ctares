//! sparse-engram
//!
//! Deterministic, CPU-first Predictive Sparse Engram Cortex combining sparse
//! block-code encoding, active dendritic predictive coding, complementary
//! hippocampal/neocortical memory, sleep consolidation, closed-world grounded
//! retrieval, TSV/JSONL exchange, compact binary `.eng` persistence, and
//! runtime-configurable `wgpu` GPU batch compute acceleration (`ComputeMode`).

mod brain;
mod codec;
mod cortex;
mod encoder;
mod exchange;
mod facade;
mod gpu;
mod ground;
mod kernel;
mod memory;

pub use {
    brain::*, codec::*, cortex::*, encoder::*, exchange::*, facade::*, gpu::*, ground::*,
    kernel::*, memory::*,
};

#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "crc", target_os = "macos"))]
use std::arch::aarch64::{__crc32b, __crc32d};
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    uint8x16_t, uint16x8_t, uint32x4_t, uint64x2_t, vaddq_u32, vaddvq_u16, vandq_u8, vandq_u16,
    vandq_u64, vbslq_u32, vbslq_u64, vceqq_u16, vcgeq_u8, vcgtq_u32, vdupq_n_u8, vdupq_n_u16,
    vdupq_n_u32, vdupq_n_u64, veorq_u64, vextq_u16, vgetq_lane_u64, vld1q_u8, vld1q_u16, vld1q_u32,
    vmaxq_u8, vmaxq_u16, vmaxvq_u8, vmaxvq_u16, vmaxvq_u32, vorrq_u8, vorrq_u16, vorrq_u64,
    vpaddq_u8, vreinterpretq_u8_u16, vreinterpretq_u32_u8, vreinterpretq_u32_u64,
    vreinterpretq_u64_u8, vreinterpretq_u64_u32, vst1q_u8, vst1q_u16, vst1q_u32, vsubq_u16,
    vuzp1q_u8,
};
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_cmpeq_epi16, _mm_extract_epi16, _mm_loadu_si128, _mm_max_epi16, _mm_movemask_epi8,
    _mm_packs_epi16, _mm_set1_epi16, _mm_setzero_si128, _mm_shuffle_epi32, _mm_shufflelo_epi16,
    _mm_storeu_si128,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256i, _mm256_and_si256, _mm256_andnot_si256, _mm256_loadu_si256, _mm256_or_si256,
    _mm256_set1_epi64x, _mm256_storeu_si256, _mm256_testz_si256, _mm256_xor_si256,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
use std::arch::x86_64::{
    __m512i, _mm512_and_si512, _mm512_loadu_si512, _mm512_or_si512, _mm512_set1_epi64,
    _mm512_storeu_si512, _mm512_ternarylogic_epi64, _mm512_test_epi64_mask, _mm512_xor_si512,
};
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
use std::arch::x86_64::{_MM_HINT_T1, _mm_prefetch};
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::mem::MaybeUninit;
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
use std::mem::MaybeUninit;
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
use std::ptr::copy_nonoverlapping;
use std::{
    borrow::Cow,
    cell::{RefCell, RefMut},
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque, hash_map::Entry},
    error::Error,
    ffi::OsStr,
    fmt::{self, Display, Formatter},
    fs::{self, File},
    hash::{Hash, Hasher},
    io::{self, BufRead, BufReader, BufWriter, Read, Take, Write},
    mem::{size_of, take},
    num::ParseIntError,
    path::Path,
    str::{self, FromStr, from_utf8, from_utf8_unchecked},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};
#[cfg(not(target_arch = "wasm32"))]
use std::{
    cell::UnsafeCell,
    hint::spin_loop,
    slice::{from_raw_parts, from_raw_parts_mut},
    sync::atomic::{AtomicBool, AtomicUsize},
    thread::{self, Builder, JoinHandle, Scope, ScopedJoinHandle, Thread, park, yield_now},
};
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
use std::{
    mem::size_of_val,
    sync::{
        Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard,
        mpsc::{Receiver, SendError, Sender, channel},
    },
};

use lombok_macros::{Data, Getter, GetterMut, New};
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
use {
    pollster::block_on,
    wgpu::{
        self, Adapter, AdapterInfo, BindGroup, BindGroupDescriptor, BindGroupEntry,
        BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingType, Buffer,
        BufferAsyncError, BufferBindingType, BufferDescriptor, BufferSlice, BufferUsages,
        BufferView, BufferViewMut, CommandEncoder, CommandEncoderDescriptor, ComputePass,
        ComputePassDescriptor, ComputePipeline, ComputePipelineDescriptor, Device,
        DeviceDescriptor, DeviceLostReason, DeviceType, ErrorFilter, ErrorScopeGuard, Instance,
        InstanceDescriptor, Limits, MapMode, PipelineCompilationOptions, PipelineLayout,
        PipelineLayoutDescriptor, PollError, PollStatus, PollType, PowerPreference, Queue,
        RequestAdapterOptions, ShaderModule, ShaderModuleDescriptor, ShaderSource, ShaderStages,
        SubmissionIndex,
    },
};
