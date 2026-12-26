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
    __m128i, _MM_HINT_T0, _mm_and_si128, _mm_castsi128_ps, _mm_cmpeq_epi16, _mm_cmpeq_epi32,
    _mm_loadu_si128, _mm_movemask_epi8, _mm_movemask_ps, _mm_prefetch, _mm_set1_epi16,
    _mm_set1_epi32, _mm_srli_si128,
};
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
use std::arch::x86_64::{
    _mm_blendv_epi8, _mm_castps_si128, _mm_or_si128, _mm_setzero_si128, _mm_shuffle_ps,
    _mm_slli_epi32, _mm_srli_epi32, _mm_srlv_epi32, _mm_storeu_si128, _mm_xor_si128,
};
#[cfg(target_arch = "aarch64")]
use std::arch::{
    aarch64::{
        uint16x4_t, uint16x8_t, uint32x4_t, vand_u16, vandq_u32, vbslq_u32, vceq_u16, vceqq_u32,
        vceqzq_u32, vdup_n_u16, vdupq_n_u32, veorq_u32, vget_high_u16, vget_low_u16,
        vgetq_lane_u32, vld1q_u16, vld1q_u32, vld1q_u64, vmaxvq_u32, vmovl_s16, vnegq_s32,
        vorrq_u32, vpmaxq_u32, vreinterpret_s16_u16, vreinterpretq_s32_u32, vreinterpretq_u32_s32,
        vreinterpretq_u32_u64, vshlq_n_u32, vshlq_u32, vshrq_n_u32, vuzp1q_u32, vuzp2q_u32,
    },
    asm,
};
use std::{
    error::Error,
    fmt, mem,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    str::{self, FromStr},
};
