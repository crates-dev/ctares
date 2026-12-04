//! jwt-service
//!
//! A high-performance async library for JWT (JSON Web Token) authentication
//! and authorization. Supports token generation, validation, and custom
//! claims with optimized memory usage, ideal for HTTP clients/servers and
//! web applications.

mod r#const;
mod r#enum;
mod r#fn;
mod r#impl;
mod r#static;
mod r#struct;

pub use {r#enum::*, r#struct::*};

use {r#const::*, r#fn::*, r#static::*};

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::{
    aarch64::{
        uint32x4_t, vaddq_u32, vld1q_u8, vld1q_u32, vreinterpretq_u32_u8, vrev32q_u8,
        vsha256h2q_u32, vsha256hq_u32, vsha256su0q_u32, vsha256su1q_u32, vst1q_u32,
    },
    is_aarch64_feature_detected,
};
use std::{
    borrow::Cow,
    cell::{RefCell, RefMut},
    collections::HashMap,
    error::Error,
    fmt::{self, Display, Formatter},
    hint::black_box,
    str::from_utf8,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

use {
    jsonwebtoken::{
        Algorithm, AlgorithmFamily, DecodingKey, DecodingKeyKind, EncodingKey, Header, TokenData,
        Validation, decode, encode, errors,
    },
    lombok_macros::*,
    serde::{
        Deserialize, Deserializer, Serialize,
        de::{self, DeserializeSeed, IgnoredAny, MapAccess, Visitor},
    },
    serde_json::{self, Value, de::SliceRead},
};
