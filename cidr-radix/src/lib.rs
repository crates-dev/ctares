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
    __m128i, _MM_HINT_T0, _mm_and_si128, _mm_andnot_si128, _mm_castsi128_ps, _mm_cmpeq_epi8,
    _mm_cmpeq_epi16, _mm_cmpeq_epi32, _mm_cmpgt_epi8, _mm_cvtsi128_si64, _mm_loadu_si128,
    _mm_movemask_epi8, _mm_movemask_ps, _mm_or_si128, _mm_packus_epi16, _mm_prefetch,
    _mm_set1_epi8, _mm_set1_epi16, _mm_set1_epi32, _mm_slli_epi16, _mm_srli_epi16, _mm_srli_si128,
    _mm_sub_epi8,
};
#[cfg(target_arch = "aarch64")]
use std::arch::{
    aarch64::{
        uint8x8_t, uint8x16_t, uint16x4_t, uint16x8_t, uint32x4_t, vaddq_u8, vand_u16, vandq_u8,
        vandq_u32, vbslq_u8, vbslq_u32, vceq_u16, vceqq_u8, vceqq_u32, vceqzq_u32, vcgtq_u16,
        vcleq_u8, vdup_n_u16, vdupq_n_u8, vdupq_n_u32, vdupq_n_u64, vget_high_u8, vget_high_u16,
        vget_lane_u32, vget_lane_u64, vget_low_u8, vget_low_u16, vgetq_lane_u16, vgetq_lane_u32,
        vld1_u8, vld1q_u8, vld1q_u16, vld1q_u32, vmaxvq_u16, vmaxvq_u32, vminvq_u8, vmovl_s16,
        vmovn_u16, vmull_high_u8, vmull_u8, vmvnq_u8, vorr_u8, vorrq_u8, vorrq_u16, vpaddq_u8,
        vpaddq_u16, vpmaxq_u32, vqtbl1q_u8, vreinterpret_s16_u16, vreinterpret_u32_u8,
        vreinterpret_u64_u8, vreinterpretq_u8_u64, vreinterpretq_u16_u8, vreinterpretq_u32_s32,
        vsetq_lane_u32, vsetq_lane_u64, vshl_n_u8, vsubq_u8, vsubq_u16, vuzp1_u8, vuzp2_u8,
    },
    asm,
};
use std::{
    error::Error,
    fmt,
    mem::{self, MaybeUninit},
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    ptr::copy_nonoverlapping,
    str::{self, FromStr},
};
