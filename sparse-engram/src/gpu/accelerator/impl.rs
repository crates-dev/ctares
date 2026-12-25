use super::*;

/// Non-panicking optional revision accessor for [`WgpuAcceleratorStats`].
impl WgpuAcceleratorStats {
    /// Returns the currently cached GPU bit-plane index revision, if any.
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Cached index revision, or `None` when no bit-plane matrix is resident.
    #[inline(always)]
    #[must_use]
    pub const fn get_resident_revision(&self) -> Option<u64> {
        let Self {
            resident_revision, ..
        }: &Self = self;
        *resident_revision
    }
}

/// Non-panicking optional buffer accessor for [`ResidentBitPlanes`].
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
/// Inherent implementation of [`ResidentBitPlanes`].
impl ResidentBitPlanes {
    /// Returns the resident GPU storage buffer, or `None` when the cached index is empty.
    ///
    /// # Returns
    ///
    /// - `Option<&Buffer>` - Borrowed GPU storage buffer if non-empty.
    #[inline(always)]
    #[must_use]
    pub(crate) const fn get_buffer(&self) -> Option<&Buffer> {
        let Self { buffer, .. }: &Self = self;
        buffer.as_ref()
    }
}

/// Canonical naming helpers for [`GpuStatus`].
impl GpuStatus {
    /// Returns the canonical lowercase identifier for this lifecycle status.
    ///
    /// # Returns
    ///
    /// - `&'static str` - One of `"uninitialized"`, `"ready"`, `"unavailable"`, or `"disabled"`.
    #[inline(always)]
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Uninitialized => STATUS_UNINITIALIZED,
            Self::Ready => STATUS_READY,
            Self::Unavailable => STATUS_UNAVAILABLE,
            Self::Disabled => STATUS_DISABLED,
        }
    }
}

/// Formats a [`GpuStatus`] using its canonical lowercase identifier.
impl Display for GpuStatus {
    /// Writes the canonical lowercase status name to the supplied formatter.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Target output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Adapter metadata conversion helpers for [`GpuDeviceInfo`].
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
/// Inherent implementation of [`GpuDeviceInfo`].
impl GpuDeviceInfo {
    /// Builds a [`GpuDeviceInfo`] snapshot from `wgpu` adapter metadata and negotiated device limits.
    ///
    /// # Arguments
    ///
    /// - `&AdapterInfo` - Selected `wgpu` adapter metadata.
    /// - `&Limits` - Negotiated `wgpu` logical device limits.
    ///
    /// # Returns
    ///
    /// - `Self` - Populated immutable device metadata snapshot.
    pub(crate) fn from_adapter(info: &AdapterInfo, limits: &Limits) -> Self {
        Self {
            name: info.name.clone(),
            backend: info.backend.to_str().to_owned(),
            device_type: format!("{:?}", info.device_type),
            driver: info.driver.clone(),
            max_storage_buffer_binding_size: limits.max_storage_buffer_binding_size,
            max_buffer_size: limits.max_buffer_size,
        }
    }
}

/// Scratch buffer allocation, transactional lazy growth, and bind-group caching for [`GpuScratch`].
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
/// Inherent implementation of [`GpuScratch`].
impl GpuScratch {
    /// Allocates minimal initial reusable scratch and readback staging buffers on `device`.
    ///
    /// # Arguments
    ///
    /// - `&Device` - Logical `wgpu` device owning the buffers.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized scratch buffer set.
    pub(crate) fn new(device: &Device) -> Self {
        let params_buffer: Buffer = device.create_buffer(&BufferDescriptor {
            label: Some(LABEL_PARAMS_BUFFER),
            size: PARAMS_BUFFER_BYTES,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let hit_count_buffer: Buffer = device.create_buffer(&BufferDescriptor {
            label: Some(LABEL_HIT_COUNT_BUFFER),
            size: HIT_META_BUFFER_BYTES,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let hit_count_staging: Buffer = device.create_buffer(&BufferDescriptor {
            label: Some(LABEL_HIT_COUNT_STAGING),
            size: HIT_META_BUFFER_BYTES,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let query_bits_buffer: Buffer = Self::create_readonly_storage(
            device,
            LABEL_QUERY_BITS_BUFFER,
            MIN_STORAGE_BUFFER_BYTES,
        );
        let query_offsets_buffer: Buffer = Self::create_readonly_storage(
            device,
            LABEL_QUERY_OFFSETS_BUFFER,
            INITIAL_QUERY_OFFSETS_BYTES,
        );
        let initial_hits_bytes: u64 = (INITIAL_HITS_CAPACITY * HIT_RECORD_BYTES) as u64;
        let (hits_buffer, hits_staging): (Buffer, Buffer) =
            Self::create_hits_pair(device, initial_hits_bytes);
        Self {
            params_buffer,
            hit_count_buffer,
            hit_count_staging,
            query_bits_buffer,
            query_bits_capacity_bytes: MIN_STORAGE_BUFFER_BYTES,
            query_offsets_buffer,
            query_offsets_capacity_bytes: INITIAL_QUERY_OFFSETS_BYTES,
            hits_buffer,
            hits_staging,
            hits_capacity_records: INITIAL_HITS_CAPACITY,
            cached_bind_group: None,
        }
    }

    /// Transactionally ensures `query_bits_buffer` has at least `required_bytes`, invalidating cached bind groups on growth.
    ///
    /// # Arguments
    ///
    /// - `&Device` - Logical `wgpu` device used when growing the buffer.
    /// - `u64` - Minimum required byte length (aligned to 4 bytes).
    ///
    /// # Returns
    ///
    /// - `Option<()>` - `Some(())` when sufficient valid buffer capacity is ready, `None` on GPU allocation error.
    pub(crate) fn ensure_query_bits(&mut self, device: &Device, required_bytes: u64) -> Option<()> {
        let target: u64 = required_bytes.max(MIN_STORAGE_BUFFER_BYTES);
        if target > self.get_query_bits_capacity_bytes() {
            let next_buffer: Buffer = GpuContext::run_guarded(device, || {
                Some(Self::create_readonly_storage(
                    device,
                    LABEL_QUERY_BITS_BUFFER,
                    target,
                ))
            })?;
            *self.get_mut_query_bits_buffer() = next_buffer;
            *self.get_mut_query_bits_capacity_bytes() = target;
            *self.get_mut_cached_bind_group() = None;
        }
        Some(())
    }

    /// Transactionally ensures `query_offsets_buffer` has at least `required_bytes`, invalidating cached bind groups on growth.
    ///
    /// # Arguments
    ///
    /// - `&Device` - Logical `wgpu` device used when growing the buffer.
    /// - `u64` - Minimum required byte length (aligned to 4 bytes).
    ///
    /// # Returns
    ///
    /// - `Option<()>` - `Some(())` when sufficient valid buffer capacity is ready, `None` on GPU allocation error.
    pub(crate) fn ensure_query_offsets(
        &mut self,
        device: &Device,
        required_bytes: u64,
    ) -> Option<()> {
        let target: u64 = required_bytes.max(INITIAL_QUERY_OFFSETS_BYTES);
        if target > self.get_query_offsets_capacity_bytes() {
            let next_buffer: Buffer = GpuContext::run_guarded(device, || {
                Some(Self::create_readonly_storage(
                    device,
                    LABEL_QUERY_OFFSETS_BUFFER,
                    target,
                ))
            })?;
            *self.get_mut_query_offsets_buffer() = next_buffer;
            *self.get_mut_query_offsets_capacity_bytes() = target;
            *self.get_mut_cached_bind_group() = None;
        }
        Some(())
    }

    /// Transactionally ensures `hits_buffer` and `hits_staging` hold `required_records`, invalidating cached bind groups on growth.
    ///
    /// # Arguments
    ///
    /// - `&Device` - Logical `wgpu` device used when growing the buffers.
    /// - `usize` - Minimum required hit-record capacity.
    /// - `u64` - Pre-validated byte length corresponding to `required_records`.
    ///
    /// # Returns
    ///
    /// - `Option<()>` - `Some(())` when sufficient valid buffer capacity is ready, `None` on GPU allocation error.
    pub(crate) fn ensure_hits(
        &mut self,
        device: &Device,
        required_records: usize,
        byte_len: u64,
    ) -> Option<()> {
        let target_records: usize = required_records.max(INITIAL_HITS_CAPACITY);
        if target_records > self.get_hits_capacity_records() {
            let (next_hits, next_staging): (Buffer, Buffer) =
                GpuContext::run_guarded(device, || Some(Self::create_hits_pair(device, byte_len)))?;
            *self.get_mut_hits_buffer() = next_hits;
            *self.get_mut_hits_staging() = next_staging;
            *self.get_mut_hits_capacity_records() = target_records;
            *self.get_mut_cached_bind_group() = None;
        }
        Some(())
    }

    /// Returns a cached compute [`BindGroup`] for `(instance_id, revision)` or creates and caches one on miss.
    ///
    /// # Arguments
    ///
    /// - `&Device` - Logical `wgpu` device.
    /// - `&BindGroupLayout` - Compute bind-group layout for group `0`.
    /// - `&Buffer` - Resident bit-plane storage buffer.
    /// - `u64` - Source index unique instance identifier.
    /// - `u64` - Source index mutation revision.
    ///
    /// # Returns
    ///
    /// - `&BindGroup` - Borrowed compute bind group bound to all six shader slots.
    pub(crate) fn get_or_create_bind_group(
        &mut self,
        device: &Device,
        layout: &BindGroupLayout,
        bit_planes_buffer: &Buffer,
        instance_id: u64,
        revision: u64,
    ) -> &BindGroup {
        let Self {
            params_buffer,
            hit_count_buffer,
            query_bits_buffer,
            query_offsets_buffer,
            hits_buffer,
            cached_bind_group,
            ..
        }: &mut Self = self;
        let cache_hit: bool = matches!(
            cached_bind_group.as_ref(),
            Some((id, rev, _)) if (*id == instance_id) & (*rev == revision)
        );
        if !cache_hit {
            *cached_bind_group = None;
        }
        let (_, _, bind_group): &mut (u64, u64, BindGroup) =
            cached_bind_group.get_or_insert_with(|| {
                let group: BindGroup = device.create_bind_group(&BindGroupDescriptor {
                    label: Some(LABEL_BIND_GROUP),
                    layout,
                    entries: &[
                        BindGroupEntry {
                            binding: 0,
                            resource: params_buffer.as_entire_binding(),
                        },
                        BindGroupEntry {
                            binding: 1,
                            resource: bit_planes_buffer.as_entire_binding(),
                        },
                        BindGroupEntry {
                            binding: 2,
                            resource: query_bits_buffer.as_entire_binding(),
                        },
                        BindGroupEntry {
                            binding: 3,
                            resource: query_offsets_buffer.as_entire_binding(),
                        },
                        BindGroupEntry {
                            binding: 4,
                            resource: hit_count_buffer.as_entire_binding(),
                        },
                        BindGroupEntry {
                            binding: 5,
                            resource: hits_buffer.as_entire_binding(),
                        },
                    ],
                });
                (instance_id, revision, group)
            });
        bind_group
    }

    /// Creates a `STORAGE | COPY_DST` buffer of `byte_len` bytes with the given debug `label`.
    ///
    /// # Arguments
    ///
    /// - `&Device` - Logical `wgpu` device.
    /// - `&str` - Debug label attached to the buffer.
    /// - `u64` - Buffer size in bytes.
    ///
    /// # Returns
    ///
    /// - `Buffer` - Newly created storage buffer.
    fn create_readonly_storage(device: &Device, label: &str, byte_len: u64) -> Buffer {
        device.create_buffer(&BufferDescriptor {
            label: Some(label),
            size: byte_len,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Creates a paired GPU hit-output storage buffer and host-readable staging buffer of `byte_len` bytes.
    ///
    /// # Arguments
    ///
    /// - `&Device` - Logical `wgpu` device.
    /// - `u64` - Buffer size in bytes.
    ///
    /// # Returns
    ///
    /// - `(Buffer, Buffer)` - `(hits_storage_buffer, hits_staging_buffer)`.
    fn create_hits_pair(device: &Device, byte_len: u64) -> (Buffer, Buffer) {
        let storage: Buffer = device.create_buffer(&BufferDescriptor {
            label: Some(LABEL_HITS_BUFFER),
            size: byte_len,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let staging: Buffer = device.create_buffer(&BufferDescriptor {
            label: Some(LABEL_HITS_STAGING),
            size: byte_len,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        (storage, staging)
    }
}

/// Initialization, error scoping, and pipeline construction for [`GpuContext`].
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
/// Inherent implementation of [`GpuContext`].
impl GpuContext {
    /// Probes a compatible `wgpu` adapter, opens a compute device, and compiles the bit-plane pipeline.
    ///
    /// # Arguments
    ///
    /// - `WgpuAcceleratorConfig` - Adapter preference and fallback settings.
    ///
    /// # Returns
    ///
    /// - `Option<Self>` - Ready GPU compute context, or `None` when no suitable adapter/device exists.
    pub(crate) fn initialize(config: WgpuAcceleratorConfig) -> Option<Self> {
        let _lifecycle_guard: Result<MutexGuard<'_, ()>, _> = GPU_LIFECYCLE_LOCK.lock();
        let instance: Instance = Instance::new(InstanceDescriptor::new_without_display_handle());
        let power_preference: PowerPreference = if config.get_prefer_high_performance() {
            PowerPreference::HighPerformance
        } else {
            PowerPreference::LowPower
        };
        let adapter: Adapter = Self::select_adapter(
            &instance,
            power_preference,
            config.get_allow_fallback_adapter(),
        )?;
        let adapter_info: AdapterInfo = adapter.get_info();
        let (device, queue, device_lost): (Device, Queue, Arc<AtomicBool>) =
            Self::open_device(&adapter)?;
        let limits: Limits = device.limits();
        let info: GpuDeviceInfo = GpuDeviceInfo::from_adapter(&adapter_info, &limits);
        let (bind_group_layout, pipeline, scratch): (BindGroupLayout, ComputePipeline, GpuScratch) =
            Self::run_guarded(&device, || {
                let shader: ShaderModule = device.create_shader_module(ShaderModuleDescriptor {
                    label: Some(LABEL_SHADER_MODULE),
                    source: ShaderSource::Wgsl(Cow::Borrowed(BIT_PLANE_SHADER_WGSL)),
                });
                let bind_group_layout: BindGroupLayout = Self::create_bind_group_layout(&device);
                let pipeline_layout: PipelineLayout =
                    device.create_pipeline_layout(&PipelineLayoutDescriptor {
                        label: Some(LABEL_PIPELINE_LAYOUT),
                        bind_group_layouts: &[Some(&bind_group_layout)],
                        immediate_size: 0,
                    });
                let pipeline: ComputePipeline =
                    device.create_compute_pipeline(&ComputePipelineDescriptor {
                        label: Some(LABEL_COMPUTE_PIPELINE),
                        layout: Some(&pipeline_layout),
                        module: &shader,
                        entry_point: Some(SHADER_ENTRY_POINT),
                        compilation_options: PipelineCompilationOptions::default(),
                        cache: None,
                    });
                let scratch: GpuScratch = GpuScratch::new(&device);
                Some((bind_group_layout, pipeline, scratch))
            })?;
        (!device_lost.load(Ordering::Acquire)).then_some(())?;
        Some(Self {
            device,
            queue,
            bind_group_layout,
            pipeline,
            info,
            max_workgroups_per_dim: limits.max_compute_workgroups_per_dimension,
            device_lost,
            scratch: Mutex::new(scratch),
        })
    }

    /// Returns `true` when the underlying `wgpu` device-lost callback has fired.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether this device has been lost and can no longer execute compute work.
    #[inline(always)]
    #[must_use]
    pub(crate) fn is_lost(&self) -> bool {
        self.get_device_lost().load(Ordering::Acquire)
    }

    /// Returns `Some(())` when this device is still healthy, or `None` once device loss is latched.
    ///
    /// # Returns
    ///
    /// - `Option<()>` - `Some(())` if healthy, `None` if lost.
    #[inline(always)]
    #[must_use]
    pub(crate) fn check_healthy(&self) -> Option<()> {
        (!self.is_lost()).then_some(())
    }

    /// Runs `work` inside `OutOfMemory`, `Validation`, and `Internal` `wgpu` error scopes, returning `None` on any captured error.
    ///
    /// # Arguments
    ///
    /// - `&Device` - Logical `wgpu` device guarding the operation.
    /// - `F` - Closure executing guarded `wgpu` operations.
    ///
    /// # Returns
    ///
    /// - `Option<T>` - Value returned by `work` when all three error scopes report no error, otherwise `None`.
    pub(crate) fn run_guarded<T, F>(device: &Device, work: F) -> Option<T>
    where
        F: FnOnce() -> Option<T>,
    {
        let oom_scope: ErrorScopeGuard = device.push_error_scope(ErrorFilter::OutOfMemory);
        let val_scope: ErrorScopeGuard = device.push_error_scope(ErrorFilter::Validation);
        let int_scope: ErrorScopeGuard = device.push_error_scope(ErrorFilter::Internal);
        let outcome: Option<T> = work();
        let int_err: Option<wgpu::Error> = block_on(int_scope.pop());
        let val_err: Option<wgpu::Error> = block_on(val_scope.pop());
        let oom_err: Option<wgpu::Error> = block_on(oom_scope.pop());
        let no_error: bool = int_err.is_none() & val_err.is_none() & oom_err.is_none();
        no_error.then_some(())?;
        outcome
    }

    /// Selects a `wgpu` adapter honoring hardware preference and software fallback policy.
    ///
    /// # Arguments
    ///
    /// - `&Instance` - Active `wgpu` instance.
    /// - `PowerPreference` - High-performance vs low-power adapter hint.
    /// - `bool` - Whether software CPU adapters are permitted.
    ///
    /// # Returns
    ///
    /// - `Option<Adapter>` - Accepted adapter, or `None` when none qualifies.
    fn select_adapter(
        instance: &Instance,
        power_preference: PowerPreference,
        allow_fallback: bool,
    ) -> Option<Adapter> {
        let options: RequestAdapterOptions<'_, '_> = RequestAdapterOptions {
            power_preference,
            force_fallback_adapter: false,
            compatible_surface: None,
            ..RequestAdapterOptions::default()
        };
        let adapter: Adapter = block_on(instance.request_adapter(&options)).ok()?;
        let accepted: bool = allow_fallback | (adapter.get_info().device_type != DeviceType::Cpu);
        accepted.then_some(adapter)
    }

    /// Opens a logical device with non-panicking uncaptured-error and device-lost handlers installed.
    ///
    /// # Arguments
    ///
    /// - `&Adapter` - Selected `wgpu` adapter.
    ///
    /// # Returns
    ///
    /// - `Option<(Device, Queue, Arc<AtomicBool>)>` - Device, command queue, and device-lost latch, or `None` on failure.
    fn open_device(adapter: &Adapter) -> Option<(Device, Queue, Arc<AtomicBool>)> {
        let desc: DeviceDescriptor<'_> = DeviceDescriptor {
            label: Some(LABEL_DEVICE),
            required_limits: adapter.limits(),
            ..DeviceDescriptor::default()
        };
        let (device, queue): (Device, Queue) = block_on(adapter.request_device(&desc)).ok()?;
        let device_lost: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        let lost_for_callback: Arc<AtomicBool> = Arc::clone(&device_lost);
        device.set_device_lost_callback(move |_reason: DeviceLostReason, _message: String| {
            lost_for_callback.store(true, Ordering::Release);
        });
        device.on_uncaptured_error(Arc::new(|_err: wgpu::Error| {}));
        Some((device, queue, device_lost))
    }

    /// Creates the explicit six-binding compute bind-group layout matching [`BIT_PLANE_SHADER_WGSL`].
    ///
    /// # Arguments
    ///
    /// - `&Device` - Logical `wgpu` device.
    ///
    /// # Returns
    ///
    /// - `BindGroupLayout` - Bind-group layout for group `0`.
    fn create_bind_group_layout(device: &Device) -> BindGroupLayout {
        let entries: [BindGroupLayoutEntry; 6] = [
            Self::buffer_entry(0, BufferBindingType::Uniform),
            Self::buffer_entry(1, BufferBindingType::Storage { read_only: true }),
            Self::buffer_entry(2, BufferBindingType::Storage { read_only: true }),
            Self::buffer_entry(3, BufferBindingType::Storage { read_only: true }),
            Self::buffer_entry(4, BufferBindingType::Storage { read_only: false }),
            Self::buffer_entry(5, BufferBindingType::Storage { read_only: false }),
        ];
        device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some(LABEL_BIND_GROUP_LAYOUT),
            entries: &entries,
        })
    }

    /// Builds a single compute-stage buffer [`BindGroupLayoutEntry`].
    ///
    /// # Arguments
    ///
    /// - `u32` - Shader binding slot index within group `0`.
    /// - `BufferBindingType` - Uniform or storage buffer access mode.
    ///
    /// # Returns
    ///
    /// - `BindGroupLayoutEntry` - Constructed layout entry.
    const fn buffer_entry(binding: u32, ty: BufferBindingType) -> BindGroupLayoutEntry {
        BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::COMPUTE,
            ty: BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }
    }
}

/// Default lazy construction for [`WgpuSdrAccelerator`].
impl Default for WgpuSdrAccelerator {
    /// Creates a lazy [`WgpuSdrAccelerator`] with [`WgpuAcceleratorConfig::default`], performing zero GPU calls.
    ///
    /// # Returns
    ///
    /// - `Self` - Uninitialized accelerator ready for lazy activation.
    #[inline(always)]
    fn default() -> Self {
        Self::with_config(WgpuAcceleratorConfig::default())
    }
}

/// Serialized Vulkan/Metal context teardown for [`WgpuSdrAccelerator`].
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
/// Implements [`Drop`] for [`WgpuSdrAccelerator`].
impl Drop for WgpuSdrAccelerator {
    /// Releases resident GPU buffers and drops any initialized `wgpu` context under [`GPU_LIFECYCLE_LOCK`].
    fn drop(&mut self) {
        let Self {
            resident, context, ..
        }: &mut Self = self;
        let _lifecycle_guard: Result<MutexGuard<'_, ()>, _> = GPU_LIFECYCLE_LOCK.lock();
        let _: Option<()> = resident.write().ok().map(
            |mut guard: RwLockWriteGuard<'_, Vec<Arc<ResidentBitPlanes>>>| {
                guard.clear();
            },
        );
        let _: Option<Option<GpuContext>> = context.take();
    }
}

/// Portable constructors and process-wide lazy singleton for [`WgpuSdrAccelerator`].
impl WgpuSdrAccelerator {
    /// Creates a new [`WgpuSdrAccelerator`] with default configuration and zero eager GPU initialization.
    ///
    /// # Returns
    ///
    /// - `Self` - Lazily initialized accelerator.
    #[inline(always)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a [`WgpuSdrAccelerator`] with GPU execution disabled so callers always take the CPU fallback path.
    ///
    /// # Returns
    ///
    /// - `Self` - Disabled accelerator in [`GpuStatus::Disabled`].
    #[inline(always)]
    #[must_use]
    pub fn disabled() -> Self {
        Self::with_config(WgpuAcceleratorConfig::disabled())
    }

    /// Returns the process-wide lazily initialized [`WgpuSdrAccelerator`] singleton.
    ///
    /// # Returns
    ///
    /// - `&'static Self` - Shared accelerator instance with zero eager GPU calls prior to first dispatch.
    #[must_use]
    pub fn shared() -> &'static Self {
        SHARED_ACCELERATOR.get_or_init(Self::new)
    }
}

/// Lifecycle, cache synchronization, diagnostics, and compute dispatch methods for [`WgpuSdrAccelerator`].
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
/// Inherent implementation of [`WgpuSdrAccelerator`].
impl WgpuSdrAccelerator {
    /// Creates a new [`WgpuSdrAccelerator`] with the supplied `config` and zero eager GPU initialization.
    ///
    /// # Arguments
    ///
    /// - `WgpuAcceleratorConfig` - Configuration governing limits, adapter selection, and enablement.
    ///
    /// # Returns
    ///
    /// - `Self` - Lazily initialized accelerator configured with `config`.
    #[inline(always)]
    #[must_use]
    pub fn with_config(config: WgpuAcceleratorConfig) -> Self {
        Self {
            config,
            context: OnceLock::new(),
            resident: RwLock::new(Vec::with_capacity(MAX_RESIDENT_CACHE_SLOTS)),
            dispatches: AtomicU64::new(0),
            uploads: AtomicU64::new(0),
            fallbacks: AtomicU64::new(0),
        }
    }

    /// Returns the current lifecycle status without triggering lazy GPU initialization.
    ///
    /// # Returns
    ///
    /// - `GpuStatus` - Current initialization and availability state.
    #[must_use]
    pub fn status(&self) -> GpuStatus {
        if !self.get_config().is_gpu_enabled() {
            return GpuStatus::Disabled;
        }
        match self.get_context().get() {
            None => GpuStatus::Uninitialized,
            Some(Some(ctx)) if !ctx.is_lost() => GpuStatus::Ready,
            Some(_) => GpuStatus::Unavailable,
        }
    }

    /// Returns metadata for the initialized GPU adapter without triggering lazy initialization.
    ///
    /// # Returns
    ///
    /// - `Option<GpuDeviceInfo>` - Cloned device info when [`Self::status`] is [`GpuStatus::Ready`], otherwise `None`.
    #[must_use]
    pub fn device_info(&self) -> Option<GpuDeviceInfo> {
        if !self.get_config().is_gpu_enabled() {
            return None;
        }
        self.get_context()
            .get()
            .and_then(|slot: &Option<GpuContext>| slot.as_ref())
            .filter(|ctx: &&GpuContext| !ctx.is_lost())
            .map(|ctx: &GpuContext| ctx.get_info().clone())
    }

    /// Returns a snapshot of dispatch, upload, fallback, and cache residency counters without initializing the GPU.
    ///
    /// # Returns
    ///
    /// - `WgpuAcceleratorStats` - Point-in-time telemetry snapshot.
    #[must_use]
    pub fn stats(&self) -> WgpuAcceleratorStats {
        let (resident_revision, resident_bytes): (Option<u64>, usize) = self
            .get_resident()
            .read()
            .ok()
            .and_then(|guard: RwLockReadGuard<'_, Vec<Arc<ResidentBitPlanes>>>| {
                guard.last().map(|res: &Arc<ResidentBitPlanes>| {
                    (Some(res.get_revision()), res.get_byte_len())
                })
            })
            .unwrap_or((None, 0));
        WgpuAcceleratorStats {
            dispatches: self.get_dispatches().load(Ordering::Relaxed),
            uploads: self.get_uploads().load(Ordering::Relaxed),
            fallbacks: self.get_fallbacks().load(Ordering::Relaxed),
            resident_revision,
            resident_bytes,
        }
    }

    /// Explicitly triggers one-time lazy `wgpu` initialization if enabled.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the GPU compute pipeline is ready to accept work.
    #[must_use]
    pub fn warm_up(&self) -> bool {
        self.get_or_init_context().is_some()
    }

    /// Ensures the GPU is initialized and uploads `index`'s transposed bit-plane snapshot if missing or stale.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index to synchronize onto the GPU.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `index` is now resident at its current revision.
    #[must_use]
    pub fn sync_index(&self, index: &InvertedBitIndex) -> bool {
        let Some(ctx) = self.get_or_init_context() else {
            return false;
        };
        self.ensure_resident(ctx, index).is_some()
    }

    /// Evicts any cached GPU-resident bit-plane buffer without altering GPU initialization state.
    pub fn clear_cache(&self) {
        let _: Option<()> = self.get_resident().write().ok().map(
            |mut guard: RwLockWriteGuard<'_, Vec<Arc<ResidentBitPlanes>>>| {
                guard.clear();
            },
        );
    }

    /// Evicts cached GPU buffers and destroys any initialized `wgpu` device so subsequent queries fall back cleanly to CPU.
    pub fn shutdown(&self) {
        self.clear_cache();
        let _lifecycle_guard: Result<MutexGuard<'_, ()>, _> = GPU_LIFECYCLE_LOCK.lock();
        if let Some(Some(ctx)) = self.get_context().get() {
            ctx.get_device().destroy();
            let _: Result<PollStatus, PollError> =
                ctx.get_device().poll(PollType::wait_indefinitely());
        }
    }

    /// Returns the initialized [`GpuContext`], initializing it lazily at most once when enabled and not lost.
    ///
    /// # Returns
    ///
    /// - `Option<&GpuContext>` - Shared GPU context if enabled, initialized, and healthy.
    fn get_or_init_context(&self) -> Option<&GpuContext> {
        let config: WgpuAcceleratorConfig = self.get_config();
        if !config.is_gpu_enabled() {
            return None;
        }
        self.get_context()
            .get_or_init(|| GpuContext::initialize(config))
            .as_ref()
            .filter(|ctx: &&GpuContext| !ctx.is_lost())
    }

    /// Returns a GPU-resident bit-plane snapshot matching `index`'s unique `(instance_id, revision)` in `O(1)`.
    ///
    /// # Arguments
    ///
    /// - `&GpuContext` - Initialized GPU compute context.
    /// - `&InvertedBitIndex` - Target inverted index.
    ///
    /// # Returns
    ///
    /// - `Option<Arc<ResidentBitPlanes>>` - Matching resident snapshot, or `None` on limits, GPU error, or lock failure.
    fn ensure_resident(
        &self,
        ctx: &GpuContext,
        index: &InvertedBitIndex,
    ) -> Option<Arc<ResidentBitPlanes>> {
        let instance_id: u64 = index.get_instance_id();
        let revision: u64 = index.get_revision();
        let cached: Option<Arc<ResidentBitPlanes>> = self.get_resident().read().ok().and_then(
            |guard: RwLockReadGuard<'_, Vec<Arc<ResidentBitPlanes>>>| {
                guard
                    .iter()
                    .find(|res: &&Arc<ResidentBitPlanes>| {
                        (res.get_instance_id() == instance_id) & (res.get_revision() == revision)
                    })
                    .map(Arc::clone)
            },
        );
        if let Some(existing) = cached {
            return Some(existing);
        }
        let matrix: BitPlaneMatrix = BitPlaneMatrix::from_index(index).ok()?;
        let words: &[u32] = matrix.get_words().as_slice();
        let byte_len: usize = words.len().checked_mul(size_of::<u32>())?;
        let max_allowed: usize = self.effective_max_bit_plane_bytes(ctx);
        if byte_len > max_allowed {
            return None;
        }
        let buffer: Option<Buffer> = if byte_len == 0 {
            None
        } else {
            let gpu_buffer: Buffer = Self::upload_bit_planes(ctx.get_device(), words, byte_len)?;
            let _: u64 = self.get_uploads().fetch_add(1, Ordering::Relaxed);
            Some(gpu_buffer)
        };
        ctx.check_healthy()?;
        let next: Arc<ResidentBitPlanes> = Arc::new(ResidentBitPlanes {
            instance_id,
            revision,
            width: index.get_width(),
            item_capacity: matrix.get_item_capacity(),
            words_per_plane: matrix.get_words_per_plane(),
            byte_len,
            buffer,
        });
        let mut guard: RwLockWriteGuard<'_, Vec<Arc<ResidentBitPlanes>>> =
            self.get_resident().write().ok()?;
        guard.retain(|entry: &Arc<ResidentBitPlanes>| entry.get_instance_id() != instance_id);
        if guard.len() >= MAX_RESIDENT_CACHE_SLOTS {
            let _: Arc<ResidentBitPlanes> = guard.remove(0);
        }
        guard.push(Arc::clone(&next));
        Some(next)
    }

    /// Allocates and populates a read-only GPU storage buffer for `words` in a single mapped write pass.
    ///
    /// # Arguments
    ///
    /// - `&Device` - Logical `wgpu` device.
    /// - `&[u32]` - Packed transposed bit-plane words.
    /// - `usize` - Total buffer size in bytes (`words.len() * 4`).
    ///
    /// # Returns
    ///
    /// - `Option<Buffer>` - Uploaded storage buffer, or `None` if allocation or mapping fails.
    fn upload_bit_planes(device: &Device, words: &[u32], byte_len: usize) -> Option<Buffer> {
        GpuContext::run_guarded(device, || {
            let gpu_buffer: Buffer = device.create_buffer(&BufferDescriptor {
                label: Some(LABEL_BIT_PLANES_BUFFER),
                size: byte_len as u64,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: true,
            });
            {
                let mut mapped: BufferViewMut = gpu_buffer.slice(..).get_mapped_range_mut().ok()?;
                let mut staging_chunk: [u8; UPLOAD_CHUNK_BYTES] = [0; UPLOAD_CHUNK_BYTES];
                let mut byte_offset: usize = 0;
                for word_chunk in words.chunks(UPLOAD_CHUNK_WORDS) {
                    let chunk_bytes: usize = size_of_val(word_chunk);
                    for (dst, &word) in staging_chunk[..chunk_bytes]
                        .as_chunks_mut::<{ size_of::<u32>() }>()
                        .0
                        .iter_mut()
                        .zip(word_chunk.iter())
                    {
                        *dst = word.to_le_bytes();
                    }
                    mapped
                        .slice(byte_offset..byte_offset + chunk_bytes)
                        .copy_from_slice(&staging_chunk[..chunk_bytes]);
                    byte_offset += chunk_bytes;
                }
            }
            gpu_buffer.unmap();
            Some(gpu_buffer)
        })
    }

    /// Computes the effective bit-plane byte cap as the minimum of configured cap and device storage limits.
    ///
    /// # Arguments
    ///
    /// - `&GpuContext` - Active GPU context with negotiated hardware limits.
    ///
    /// # Returns
    ///
    /// - `usize` - Maximum permitted bit-plane storage buffer size in bytes.
    fn effective_max_bit_plane_bytes(&self, ctx: &GpuContext) -> usize {
        let binding_limit: u64 = ctx.get_info().get_max_storage_buffer_binding_size();
        let buffer_limit: u64 = ctx.get_info().get_max_buffer_size();
        let device_cap: usize = binding_limit.min(buffer_limit).min(usize::MAX as u64) as usize;
        self.get_config().get_max_bit_plane_bytes().min(device_cap)
    }

    /// Dispatches the workgroup-compacted bit-plane overlap kernel and reads back exact hits via hybrid bounded staging copy.
    ///
    /// # Arguments
    ///
    /// - `&GpuContext` - Initialized GPU compute context.
    /// - `&ResidentBitPlanes` - Synchronized resident bit-plane matrix.
    /// - `&[&Sdr]` - Non-empty slice of query SDRs.
    /// - `usize` - Normalized inclusive minimum overlap threshold (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Option<Vec<Vec<BitOverlap>>>` - Canonically sorted hits per query, or `None` on overflow/limit/GPU error.
    fn dispatch_batch(
        &self,
        ctx: &GpuContext,
        resident: &ResidentBitPlanes,
        queries: &[&Sdr],
        effective_min: usize,
    ) -> Option<Vec<Vec<BitOverlap>>> {
        let Some(bit_planes_buffer) = resident.get_buffer() else {
            return Some(vec![Vec::new(); queries.len()]);
        };
        let words_per_plane: usize = resident.get_words_per_plane();
        let item_capacity: usize = resident.get_item_capacity();
        let width: u16 = resident.get_width();
        if effective_min > usize::from(width) {
            return Some(vec![Vec::new(); queries.len()]);
        }
        let (query_bits_bytes, query_offsets_bytes, total_query_bits): (Vec<u8>, Vec<u8>, usize) =
            Self::encode_queries(width, queries, effective_min)?;
        if total_query_bits == 0 {
            return Some(vec![Vec::new(); queries.len()]);
        }
        let max_wg: u32 = ctx.get_max_workgroups_per_dim();
        let words_u32: u32 = u32::try_from(words_per_plane).ok()?;
        let item_cap_u32: u32 = u32::try_from(item_capacity).ok()?;
        let query_count_u32: u32 = u32::try_from(queries.len()).ok()?;
        let min_ov_u32: u32 = u32::try_from(effective_min).ok()?;
        let wg_x: u32 = words_u32.div_ceil(WORKGROUP_SIZE_X);
        let max_hits_config: usize = self.get_config().get_max_hits_per_batch();
        let upper_bound_hits: usize = queries.len().saturating_mul(item_capacity);
        let effective_max_hits: usize = max_hits_config.min(upper_bound_hits);
        let max_hits_u32: u32 = u32::try_from(effective_max_hits).ok()?;
        let hits_alloc_records: usize = effective_max_hits.max(INITIAL_HITS_CAPACITY);
        let hits_copy_bytes: u64 = (hits_alloc_records.checked_mul(HIT_RECORD_BYTES)?) as u64;
        let binding_limit: u64 = ctx.get_info().get_max_storage_buffer_binding_size();
        let buffer_limit: u64 = ctx.get_info().get_max_buffer_size();
        let storage_cap: u64 = binding_limit.min(buffer_limit);
        let query_bits_len: u64 = query_bits_bytes.len() as u64;
        let query_offsets_len: u64 = query_offsets_bytes.len() as u64;
        let within_limits: bool = (wg_x <= max_wg)
            & (query_count_u32 <= max_wg)
            & (query_bits_len <= storage_cap)
            & (query_offsets_len <= storage_cap)
            & (hits_copy_bytes <= storage_cap);
        within_limits.then_some(())?;
        let params_bytes: [u8; 32] = Self::encode_params(
            u32::from(width),
            words_u32,
            item_cap_u32,
            query_count_u32,
            min_ov_u32,
            max_hits_u32,
        );
        let copy_hits_inline: bool = hits_copy_bytes <= INLINE_STAGING_COPY_BYTES;
        let mut scratch: MutexGuard<'_, GpuScratch> = ctx.get_scratch().lock().ok()?;
        let device: &Device = ctx.get_device();
        let queue: &Queue = ctx.get_queue();
        scratch.ensure_query_bits(device, query_bits_len)?;
        scratch.ensure_query_offsets(device, query_offsets_len)?;
        scratch.ensure_hits(device, hits_alloc_records, hits_copy_bytes)?;
        let res_instance_id: u64 = resident.get_instance_id();
        let res_revision: u64 = resident.get_revision();
        GpuContext::run_guarded(device, || {
            queue.write_buffer(scratch.get_params_buffer(), 0, &params_bytes);
            queue.write_buffer(scratch.get_hit_count_buffer(), 0, &ZERO_HIT_META_BYTES);
            queue.write_buffer(scratch.get_query_bits_buffer(), 0, &query_bits_bytes);
            queue.write_buffer(scratch.get_query_offsets_buffer(), 0, &query_offsets_bytes);
            let mut encoder: CommandEncoder =
                device.create_command_encoder(&CommandEncoderDescriptor {
                    label: Some(LABEL_COMMAND_ENCODER),
                });
            {
                let bind_group: &BindGroup = scratch.get_or_create_bind_group(
                    device,
                    ctx.get_bind_group_layout(),
                    bit_planes_buffer,
                    res_instance_id,
                    res_revision,
                );
                let mut pass: ComputePass<'_> =
                    encoder.begin_compute_pass(&ComputePassDescriptor {
                        label: Some(LABEL_COMPUTE_PASS),
                        timestamp_writes: None,
                    });
                pass.set_pipeline(ctx.get_pipeline());
                pass.set_bind_group(0, bind_group, &[]);
                pass.dispatch_workgroups(wg_x, query_count_u32, 1);
            }
            encoder.copy_buffer_to_buffer(
                scratch.get_hit_count_buffer(),
                0,
                scratch.get_hit_count_staging(),
                0,
                HIT_META_BUFFER_BYTES,
            );
            if copy_hits_inline {
                encoder.copy_buffer_to_buffer(
                    scratch.get_hits_buffer(),
                    0,
                    scratch.get_hits_staging(),
                    0,
                    hits_copy_bytes,
                );
            }
            let _: Option<SubmissionIndex> = queue.submit(Some(encoder.finish()));
            Some(())
        })?;
        ctx.check_healthy()?;
        let (raw_hit_count, overflow_flag): (u32, u32) = Self::with_staging_bytes(
            device,
            scratch.get_hit_count_staging(),
            HIT_META_BUFFER_BYTES,
            Self::decode_hit_meta,
        )?;
        let hit_count: usize = raw_hit_count as usize;
        if (overflow_flag != 0) | (hit_count > effective_max_hits) {
            return None;
        }
        let mut rows: Vec<Vec<BitOverlap>> = vec![Vec::new(); queries.len()];
        if hit_count > 0 {
            let read_bytes: u64 = (hit_count.checked_mul(HIT_RECORD_BYTES)?) as u64;
            if !copy_hits_inline {
                GpuContext::run_guarded(device, || {
                    let mut copy_encoder: CommandEncoder =
                        device.create_command_encoder(&CommandEncoderDescriptor {
                            label: Some(LABEL_COPY_ENCODER),
                        });
                    copy_encoder.copy_buffer_to_buffer(
                        scratch.get_hits_buffer(),
                        0,
                        scratch.get_hits_staging(),
                        0,
                        read_bytes,
                    );
                    let _: Option<SubmissionIndex> = queue.submit(Some(copy_encoder.finish()));
                    Some(())
                })?;
            }
            let decoded: Option<()> = Self::with_staging_bytes(
                device,
                scratch.get_hits_staging(),
                read_bytes,
                |hit_bytes: &[u8]| Self::decode_hits(hit_bytes, &mut rows),
            );
            decoded?;
        }
        ctx.check_healthy()?;
        for row in rows.iter_mut() {
            row.sort_unstable_by_key(|hit: &BitOverlap| (Reverse(hit.get_overlap()), hit.get_id()));
        }
        let _: u64 = self.get_dispatches().fetch_add(1, Ordering::Relaxed);
        Some(rows)
    }

    /// Encodes all batch query active bits and prefix offsets as little-endian byte buffers.
    ///
    /// # Arguments
    ///
    /// - `u16` - Fixed SDR width of the resident index.
    /// - `&[&Sdr]` - Batch of query SDRs (mismatched-width or too-short queries get zero-length spans).
    /// - `usize` - Normalized inclusive minimum overlap threshold (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Option<(Vec<u8>, Vec<u8>, usize)>` - `(query_bits_bytes, query_offsets_bytes, total_bits)`, or `None` on overflow.
    fn encode_queries(
        index_width: u16,
        queries: &[&Sdr],
        effective_min: usize,
    ) -> Option<(Vec<u8>, Vec<u8>, usize)> {
        let mut total_bits: usize = 0;
        for query in queries {
            if query.get_width() == index_width && query.len() >= effective_min {
                total_bits = total_bits.checked_add(query.len())?;
            }
        }
        let bits_cap_bytes: usize = total_bits.checked_mul(size_of::<u32>())?;
        let offsets_count: usize = queries.len().checked_add(1)?;
        let offsets_cap_bytes: usize = offsets_count.checked_mul(size_of::<u32>())?;
        let mut bits_bytes: Vec<u8> = Vec::with_capacity(bits_cap_bytes);
        let mut offsets_bytes: Vec<u8> = Vec::with_capacity(offsets_cap_bytes);
        let mut cursor: u32 = 0;
        offsets_bytes.extend_from_slice(&cursor.to_le_bytes());
        for query in queries {
            if query.get_width() == index_width && query.len() >= effective_min {
                for &bit in query.get_bits() {
                    bits_bytes.extend_from_slice(&u32::from(bit).to_le_bytes());
                }
                let added: u32 = u32::try_from(query.len()).ok()?;
                cursor = cursor.checked_add(added)?;
            }
            offsets_bytes.extend_from_slice(&cursor.to_le_bytes());
        }
        Some((bits_bytes, offsets_bytes, total_bits))
    }

    /// Serializes the uniform `QueryParams` struct into a 32-byte little-endian array.
    ///
    /// # Arguments
    ///
    /// - `u32` - Fixed SDR width.
    /// - `u32` - Packed `u32` words per bit-plane row.
    /// - `u32` - Record-ID capacity covered per bit-plane row.
    /// - `u32` - Number of queries in the batch.
    /// - `u32` - Normalized inclusive minimum overlap threshold.
    /// - `u32` - Maximum hit-record capacity before overflow fallback.
    ///
    /// # Returns
    ///
    /// - `[u8; 32]` - Little-endian uniform buffer payload.
    fn encode_params(
        width: u32,
        words_per_plane: u32,
        item_capacity: u32,
        query_count: u32,
        min_overlap: u32,
        max_hits: u32,
    ) -> [u8; 32] {
        let fields: [u32; PARAMS_WORD_COUNT] = [
            width,
            words_per_plane,
            item_capacity,
            query_count,
            min_overlap,
            max_hits,
            0,
            0,
        ];
        let mut out: [u8; 32] = [0; 32];
        for (chunk, word) in out
            .as_chunks_mut::<{ size_of::<u32>() }>()
            .0
            .iter_mut()
            .zip(fields)
        {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        out
    }

    /// Maps `0..byte_len` of `buffer` for host readback, decodes directly from the mapped view, and unmaps cleanly.
    ///
    /// # Arguments
    ///
    /// - `&Device` - Logical `wgpu` device to poll until mapping completes.
    /// - `&Buffer` - Host-readable staging buffer.
    /// - `u64` - Number of leading bytes to read back.
    /// - `F` - Decoder invoked with the borrowed mapped byte slice.
    ///
    /// # Returns
    ///
    /// - `Option<T>` - Decoded value on success, or `None` if polling, mapping, or decoding fails.
    fn with_staging_bytes<T, F>(
        device: &Device,
        buffer: &Buffer,
        byte_len: u64,
        reader: F,
    ) -> Option<T>
    where
        F: FnOnce(&[u8]) -> Option<T>,
    {
        let (tx, rx): MapChannel = channel();
        let slice: BufferSlice<'_> = buffer.slice(..byte_len);
        slice.map_async(MapMode::Read, move |res: MapResult| {
            let _: Result<(), SendError<MapResult>> = tx.send(res);
        });
        let result: Option<T> = (|| -> Option<T> {
            let _: PollStatus = device.poll(PollType::wait_indefinitely()).ok()?;
            rx.recv().ok()?.ok()?;
            let view: BufferView = slice.get_mapped_range().ok()?;
            reader(&view)
        })();
        buffer.unmap();
        result
    }

    /// Decodes the 8-byte GPU hit metadata buffer into `(hit_count, overflow_flag)`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Source byte slice expected to contain 8 bytes.
    ///
    /// # Returns
    ///
    /// - `Option<(u32, u32)>` - `(hit_count, overflow_flag)` pair, or `None` on length mismatch.
    fn decode_hit_meta(bytes: &[u8]) -> Option<(u32, u32)> {
        let raw: [u8; 8] = bytes.try_into().ok()?;
        let hit_count: u32 = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
        let overflow_flag: u32 = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
        Some((hit_count, overflow_flag))
    }

    /// Decodes compact 12-byte GPU `Hit` records into per-query [`BitOverlap`] lists.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Little-endian hit-record byte buffer (`count * 12` bytes).
    /// - `&mut [Vec<BitOverlap>]` - Destination per-query hit lists.
    ///
    /// # Returns
    ///
    /// - `Option<()>` - `Some(())` when all records decode within bounds, or `None` if corrupt.
    fn decode_hits(hit_bytes: &[u8], rows: &mut [Vec<BitOverlap>]) -> Option<()> {
        let (chunks, remainder): (&[[u8; HIT_RECORD_BYTES]], &[u8]) =
            hit_bytes.as_chunks::<HIT_RECORD_BYTES>();
        remainder.is_empty().then_some(())?;
        for chunk in chunks {
            let [a0, a1, a2, a3, b0, b1, b2, b3, c0, c1, c2, c3]: [u8; HIT_RECORD_BYTES] = *chunk;
            let query_idx: usize = u32::from_le_bytes([a0, a1, a2, a3]) as usize;
            let doc_id: u32 = u32::from_le_bytes([b0, b1, b2, b3]);
            let overlap: u32 = u32::from_le_bytes([c0, c1, c2, c3]);
            let row: &mut Vec<BitOverlap> = rows.get_mut(query_idx)?;
            row.push(BitOverlap::new(doc_id, overlap));
        }
        Some(())
    }

    /// Increments the fallback telemetry counter and returns `None`.
    ///
    /// # Returns
    ///
    /// - `Option<Vec<Vec<BitOverlap>>>` - Always `None` to trigger caller CPU fallback.
    fn record_fallback(&self) -> Option<Vec<Vec<BitOverlap>>> {
        let _: u64 = self.get_fallbacks().fetch_add(1, Ordering::Relaxed);
        None
    }
}

/// [`SdrAccelerator`] implementation backed by cross-platform `wgpu` compute shaders.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
/// Implements [`SdrAccelerator`] for [`WgpuSdrAccelerator`].
impl SdrAccelerator for WgpuSdrAccelerator {
    /// Returns `true` when GPU execution is enabled and a compatible `wgpu` device can be initialized.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether GPU batch dispatch is available.
    fn is_available(&self) -> bool {
        self.get_or_init_context().is_some()
    }

    /// Returns `true` when the cached GPU bit-plane buffer matches `index`'s exact `(instance_id, revision)` without initializing `wgpu`.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index to check residency for.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `index` is resident on the GPU at its current revision.
    fn is_resident(&self, index: &InvertedBitIndex) -> bool {
        if !self.get_config().is_gpu_enabled() {
            return false;
        }
        if let Some(Some(ctx)) = self.get_context().get()
            && ctx.is_lost()
        {
            return false;
        }
        let instance_id: u64 = index.get_instance_id();
        let revision: u64 = index.get_revision();
        self.get_resident()
            .read()
            .ok()
            .map(|guard: RwLockReadGuard<'_, Vec<Arc<ResidentBitPlanes>>>| {
                guard.iter().any(|res: &Arc<ResidentBitPlanes>| {
                    (res.get_instance_id() == instance_id) & (res.get_revision() == revision)
                })
            })
            .unwrap_or(false)
    }

    /// Computes exact per-query overlap hits meeting `min_overlap`, or returns `None` for automatic CPU fallback.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index whose transposed bit-planes are cached by `(instance_id, revision)`.
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `usize` - Inclusive minimum shared active-bit overlap threshold (`0` is normalized to `1`).
    ///
    /// # Returns
    ///
    /// - `Option<Vec<Vec<BitOverlap>>>` - Deterministically sorted hit lists per query, or `None` on fallback.
    fn query_batch(
        &self,
        index: &InvertedBitIndex,
        queries: &[&Sdr],
        min_overlap: usize,
    ) -> Option<Vec<Vec<BitOverlap>>> {
        let Some(ctx) = self.get_or_init_context() else {
            return self.record_fallback();
        };
        if queries.is_empty() {
            return Some(Vec::new());
        }
        let Some(resident) = self.ensure_resident(ctx, index) else {
            return self.record_fallback();
        };
        let effective_min: usize = min_overlap.max(1);
        match self.dispatch_batch(ctx, &resident, queries, effective_min) {
            Some(rows) => Some(rows),
            None => self.record_fallback(),
        }
    }
}

/// Zero-dependency CPU-fallback lifecycle methods for [`WgpuSdrAccelerator`] on non-desktop targets.
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
/// Inherent implementation of [`WgpuSdrAccelerator`].
impl WgpuSdrAccelerator {
    /// Creates a new [`WgpuSdrAccelerator`] with the supplied `config` using automatic CPU fallback.
    ///
    /// # Arguments
    ///
    /// - `WgpuAcceleratorConfig` - Configuration governing limits, adapter selection, and enablement.
    ///
    /// # Returns
    ///
    /// - `Self` - Non-desktop accelerator configured with `config`.
    #[must_use]
    pub fn with_config(config: WgpuAcceleratorConfig) -> Self {
        Self {
            config,
            fallbacks: AtomicU64::new(0),
        }
    }

    /// Returns the current lifecycle status (`Disabled` when disabled, otherwise `Unavailable`).
    ///
    /// # Returns
    ///
    /// - `GpuStatus` - Current non-desktop fallback status.
    #[must_use]
    pub fn status(&self) -> GpuStatus {
        if !self.get_config().is_gpu_enabled() {
            GpuStatus::Disabled
        } else {
            GpuStatus::Unavailable
        }
    }

    /// Returns `None` on non-desktop targets where no `wgpu` compute device is initialized.
    ///
    /// # Returns
    ///
    /// - `Option<GpuDeviceInfo>` - Always `None`.
    #[must_use]
    pub fn device_info(&self) -> Option<GpuDeviceInfo> {
        None
    }

    /// Returns a snapshot of fallback telemetry counters on non-desktop targets.
    ///
    /// # Returns
    ///
    /// - `WgpuAcceleratorStats` - Point-in-time fallback telemetry snapshot.
    #[must_use]
    pub fn stats(&self) -> WgpuAcceleratorStats {
        WgpuAcceleratorStats {
            dispatches: 0,
            uploads: 0,
            fallbacks: self.get_fallbacks().load(Ordering::Relaxed),
            resident_revision: None,
            resident_bytes: 0,
        }
    }

    /// Returns `false` on non-desktop targets so callers seamlessly run on CPU.
    ///
    /// # Returns
    ///
    /// - `bool` - Always `false`.
    #[must_use]
    pub fn warm_up(&self) -> bool {
        false
    }

    /// Returns `false` on non-desktop targets without uploading GPU buffers.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index ignored by the CPU-fallback shim.
    ///
    /// # Returns
    ///
    /// - `bool` - Always `false`.
    #[must_use]
    pub fn sync_index(&self, _index: &InvertedBitIndex) -> bool {
        false
    }

    /// No-op cache eviction on non-desktop targets.
    pub fn clear_cache(&self) {}

    /// No-op shutdown on non-desktop targets.
    pub fn shutdown(&self) {}
}

/// Zero-dependency CPU-fallback [`SdrAccelerator`] implementation for non-desktop targets.
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
/// Implements [`SdrAccelerator`] for [`WgpuSdrAccelerator`].
impl SdrAccelerator for WgpuSdrAccelerator {
    /// Returns `false` on non-desktop targets so batch dispatch selects CPU execution directly.
    ///
    /// # Returns
    ///
    /// - `bool` - Always `false`.
    fn is_available(&self) -> bool {
        false
    }

    /// Returns `false` on non-desktop targets where no GPU bit-planes are resident.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index ignored by the CPU-fallback shim.
    ///
    /// # Returns
    ///
    /// - `bool` - Always `false`.
    fn is_resident(&self, _index: &InvertedBitIndex) -> bool {
        false
    }

    /// Records a fallback and returns `None` so callers fall back cleanly to deterministic CPU execution.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index ignored by the CPU-fallback shim.
    /// - `&[&Sdr]` - Batch of query sparse representations ignored by the CPU-fallback shim.
    /// - `usize` - Inclusive minimum overlap threshold ignored by the CPU-fallback shim.
    ///
    /// # Returns
    ///
    /// - `Option<Vec<Vec<BitOverlap>>>` - Always `None` to trigger CPU fallback.
    fn query_batch(
        &self,
        _index: &InvertedBitIndex,
        _queries: &[&Sdr],
        _min_overlap: usize,
    ) -> Option<Vec<Vec<BitOverlap>>> {
        let _: u64 = self.get_fallbacks().fetch_add(1, Ordering::Relaxed);
        None
    }
}
