//! cidr-radix
//!
//! Zero-dependency, zero-allocation IPv4/IPv6 CIDR parsing, bitmask matching,
//! canonicalization, and radix-indexed `IpCidrSet` lookup.

mod cidr;
mod error;
mod ipv4;
mod ipv6;
mod set;

pub use {cidr::*, error::*, ipv4::*, ipv6::*, set::*};

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _MM_HINT_T0, _mm_and_si128, _mm_castsi128_ps, _mm_cmpeq_epi32, _mm_loadu_si128,
    _mm_movemask_ps, _mm_prefetch, _mm_set1_epi32,
};
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256i, _mm_blendv_epi8, _mm_castps_si128, _mm_or_si128, _mm_setzero_si128, _mm_shuffle_ps,
    _mm_slli_epi32, _mm_srli_epi32, _mm_srlv_epi32, _mm_storeu_si128, _mm_xor_si128,
    _mm256_loadu_si256, _mm256_srli_epi32, _mm256_storeu_si256,
};
#[cfg(target_arch = "aarch64")]
use std::arch::{
    aarch64::{
        uint32x4_t, vandq_u32, vbslq_u32, vceqq_u32, vceqzq_u32, vdupq_n_u32, veorq_u32,
        vgetq_lane_u32, vld1q_u32, vld1q_u64, vmaxq_u32, vmaxvq_u32, vnegq_s32, vorrq_u32,
        vpmaxq_u32, vreinterpretq_s32_u32, vreinterpretq_u32_u64, vshlq_n_u32, vshlq_u32,
        vshrq_n_u32, vuzp1q_u32, vuzp2q_u32,
    },
    asm,
};
use std::{
    error::Error,
    fmt, mem,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    ptr::null,
    str::{self, FromStr},
};
