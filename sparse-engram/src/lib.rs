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

#[cfg(all(target_arch = "aarch64", target_feature = "crc"))]
use std::arch::aarch64::{__crc32b, __crc32d};
#[cfg(not(target_arch = "wasm32"))]
use std::thread::{self, Scope, ScopedJoinHandle};
use std::{
    borrow::Cow,
    cell::{RefCell, RefMut},
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque},
    error::Error,
    ffi::OsStr,
    fmt::{self, Display, Formatter},
    fs::{self, File},
    hash::{Hash, Hasher},
    io::{self, BufRead, BufReader, BufWriter, Read, Take, Write},
    mem::{size_of, take},
    num::ParseIntError,
    path::Path,
    str::{self, FromStr, from_utf8},
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
use std::{
    mem::size_of_val,
    sync::{
        Arc, Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard,
        atomic::AtomicBool,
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
