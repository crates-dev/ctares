//! jwt-service
//!
//! A high-performance async library for JWT (JSON Web Token) authentication
//! and authorization. Supports token generation, validation, and custom
//! claims with optimized memory usage, ideal for HTTP clients/servers and
//! web applications.

mod r#const;
mod r#enum;
mod r#impl;
mod r#static;
mod r#struct;

pub use {r#enum::*, r#struct::*};

use {r#const::*, r#static::*};

use std::{
    borrow::Cow,
    cell::{RefCell, RefMut},
    collections::HashMap,
    error::Error,
    fmt::{self, Display, Formatter},
    string::FromUtf8Error,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

use {
    jsonwebtoken::{
        Algorithm, AlgorithmFamily, DecodingKey, DecodingKeyKind, EncodingKey, Header, TokenData,
        Validation,
        crypto::{JwtSigner, JwtVerifier, rust_crypto::DEFAULT_PROVIDER},
        decode, encode, errors, signature,
    },
    lombok_macros::*,
    serde::{
        Deserialize, Deserializer, Serialize,
        de::{self, DeserializeSeed, IgnoredAny, MapAccess, Visitor},
    },
    serde_json::{self, Value, de::SliceRead},
};
