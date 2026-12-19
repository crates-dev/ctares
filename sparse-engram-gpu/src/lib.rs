//! sparse-engram-gpu
//!
//! Cross-platform `wgpu` compute accelerator implementing `sparse_engram::SdrAccelerator`
//! with strictly lazy GPU initialization, revision-keyed bit-plane caching, and automatic
//! CPU fallback.

mod accelerator;
mod config;
mod shader;

pub use {accelerator::*, config::*};

pub(crate) use shader::*;

use std::{
    borrow::Cow,
    cmp::Reverse,
    fmt::{self, Display, Formatter},
    mem::{size_of, size_of_val},
    ptr::from_ref,
    sync::{
        Arc, Mutex, MutexGuard, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{Receiver, SendError, Sender, channel},
    },
};

use {
    lombok_macros::{Data, Getter, GetterMut},
    pollster::block_on,
    sparse_engram::{BitOverlap, BitPlaneMatrix, InvertedBitIndex, Sdr, SdrAccelerator},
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
