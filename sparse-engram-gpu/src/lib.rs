//! sparse-engram-gpu
//!
//! Cross-platform `wgpu` compute accelerator implementing `sparse_engram::SdrAccelerator`
//! with strictly lazy GPU initialization, revision-keyed bit-plane caching, and automatic
//! CPU fallback.

mod accelerator;
mod config;
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
mod shader;

pub use {accelerator::*, config::*};

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) use shader::*;

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
use std::{
    borrow::Cow,
    cmp::Reverse,
    mem::{size_of, size_of_val},
    ptr::from_ref,
    sync::{
        Arc, Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard,
        atomic::AtomicBool,
        mpsc::{Receiver, SendError, Sender, channel},
    },
};
use std::{
    fmt::{self, Display, Formatter},
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
use {
    lombok_macros::GetterMut,
    pollster::block_on,
    sparse_engram::BitPlaneMatrix,
    wgpu::{
        Adapter, AdapterInfo, BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout,
        BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingType, Buffer, BufferAsyncError,
        BufferBindingType, BufferDescriptor, BufferSlice, BufferUsages, BufferView, BufferViewMut,
        CommandEncoder, CommandEncoderDescriptor, ComputePass, ComputePassDescriptor,
        ComputePipeline, ComputePipelineDescriptor, Device, DeviceDescriptor, DeviceLostReason,
        DeviceType, Error, ErrorFilter, ErrorScopeGuard, Instance, InstanceDescriptor, Limits,
        MapMode, PipelineCompilationOptions, PipelineLayout, PipelineLayoutDescriptor, PollError,
        PollStatus, PollType, PowerPreference, Queue, RequestAdapterOptions, ShaderModule,
        ShaderModuleDescriptor, ShaderSource, ShaderStages, SubmissionIndex,
    },
};
use {
    lombok_macros::{Data, Getter},
    sparse_engram::{
        BitOverlap, ComputeBackend, InvertedBitIndex, Sdr, SdrAccelerator, SparseSearchHit,
        TextSparseRouter,
    },
};
