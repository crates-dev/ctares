mod jwt;

use jwt_service::*;

use std::{
    collections::{HashMap, HashSet},
    hint::black_box,
    thread,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use {
    jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Validation, crypto::sign, errors},
    serde::{Deserialize, Serialize, Serializer, ser},
    serde_json::{Value, json},
};
