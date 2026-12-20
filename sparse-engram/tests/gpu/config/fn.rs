use super::*;

fn assert_send_sync<T>()
where
    T: Send + Sync,
{
}

#[test]
fn types_are_send_and_sync() {
    assert_send_sync::<WgpuAcceleratorConfig>();
    assert_send_sync::<GpuStatus>();
    assert_send_sync::<GpuDeviceInfo>();
    assert_send_sync::<WgpuAcceleratorStats>();
    assert_send_sync::<WgpuSdrAccelerator>();
}

#[test]
fn config_defaults_disabled_and_accessors() {
    let cfg: WgpuAcceleratorConfig = WgpuAcceleratorConfig::new();
    assert_eq!(cfg, WgpuAcceleratorConfig::default());
    assert_eq!(cfg.get_mode(), ComputeMode::Auto);
    assert!(cfg.is_gpu_enabled());
    assert_eq!(cfg.get_max_bit_plane_bytes(), DEFAULT_MAX_BIT_PLANE_BYTES);
    assert_eq!(cfg.get_max_hits_per_batch(), DEFAULT_MAX_HITS_PER_BATCH);
    assert!(cfg.get_prefer_high_performance());
    assert!(!cfg.get_allow_fallback_adapter());
    let disabled: WgpuAcceleratorConfig = WgpuAcceleratorConfig::disabled();
    assert_eq!(disabled.get_mode(), ComputeMode::Cpu);
    assert!(!disabled.is_gpu_enabled());
    assert_eq!(
        disabled.get_max_bit_plane_bytes(),
        DEFAULT_MAX_BIT_PLANE_BYTES
    );
    let cpu_single_cfg: WgpuAcceleratorConfig =
        WgpuAcceleratorConfig::with_mode(ComputeMode::CpuSingle);
    assert_eq!(cpu_single_cfg.get_mode(), ComputeMode::CpuSingle);
    assert!(!cpu_single_cfg.is_gpu_enabled());
    let gpu_cfg: WgpuAcceleratorConfig = WgpuAcceleratorConfig::with_mode(ComputeMode::Gpu);
    assert_eq!(gpu_cfg.get_mode(), ComputeMode::Gpu);
    assert!(gpu_cfg.is_gpu_enabled());
    let mut custom: WgpuAcceleratorConfig = WgpuAcceleratorConfig::new();
    let _: &mut WgpuAcceleratorConfig = custom
        .set_mode(ComputeMode::Gpu)
        .set_max_bit_plane_bytes(1024)
        .set_max_hits_per_batch(64)
        .set_prefer_high_performance(false)
        .set_allow_fallback_adapter(true);
    assert_eq!(custom.get_mode(), ComputeMode::Gpu);
    assert_eq!(custom.get_max_bit_plane_bytes(), 1024);
    assert_eq!(custom.get_max_hits_per_batch(), 64);
    assert!(!custom.get_prefer_high_performance());
    assert!(custom.get_allow_fallback_adapter());
    let mut set: HashSet<WgpuAcceleratorConfig> = HashSet::new();
    assert!(set.insert(cfg));
    assert!(set.insert(disabled));
    assert!(set.insert(cpu_single_cfg));
    assert!(set.insert(custom));
    assert_eq!(set.len(), 4);
}

#[test]
fn status_formatting_ordering_and_defaults() {
    assert_eq!(GpuStatus::default(), GpuStatus::Uninitialized);
    assert_eq!(GpuStatus::Uninitialized.as_str(), "uninitialized");
    assert_eq!(GpuStatus::Ready.as_str(), "ready");
    assert_eq!(GpuStatus::Unavailable.as_str(), "unavailable");
    assert_eq!(GpuStatus::Disabled.as_str(), "disabled");
    assert_eq!(format!("{}", GpuStatus::Uninitialized), "uninitialized");
    assert_eq!(format!("{}", GpuStatus::Ready), "ready");
    assert_eq!(format!("{}", GpuStatus::Unavailable), "unavailable");
    assert_eq!(format!("{}", GpuStatus::Disabled), "disabled");
    let mut set: BTreeSet<GpuStatus> = BTreeSet::new();
    assert!(set.insert(GpuStatus::Disabled));
    assert!(set.insert(GpuStatus::Unavailable));
    assert!(set.insert(GpuStatus::Ready));
    assert!(set.insert(GpuStatus::Uninitialized));
    assert_eq!(set.len(), 4);
    let info: GpuDeviceInfo = GpuDeviceInfo::default();
    assert!(info.get_name().is_empty());
    assert!(info.get_backend().is_empty());
    assert!(info.get_device_type().is_empty());
    assert!(info.get_driver().is_empty());
    assert_eq!(info.get_max_storage_buffer_binding_size(), 0);
    assert_eq!(info.get_max_buffer_size(), 0);
    let stats: WgpuAcceleratorStats = WgpuAcceleratorStats::default();
    assert_eq!(stats.get_dispatches(), 0);
    assert_eq!(stats.get_uploads(), 0);
    assert_eq!(stats.get_fallbacks(), 0);
    assert_eq!(stats.get_resident_revision(), None);
    assert_eq!(stats.get_resident_bytes(), 0);
}

#[test]
fn construction_is_strictly_lazy() {
    let idx: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let acc: WgpuSdrAccelerator = WgpuSdrAccelerator::new();
    assert_eq!(acc.status(), GpuStatus::Uninitialized);
    assert_eq!(acc.device_info(), None);
    assert!(!acc.is_resident(&idx));
    assert_eq!(acc.status(), GpuStatus::Uninitialized);
    let stats: WgpuAcceleratorStats = acc.stats();
    assert_eq!(stats.get_dispatches(), 0);
    assert_eq!(stats.get_uploads(), 0);
    assert_eq!(stats.get_fallbacks(), 0);
    assert_eq!(stats.get_resident_revision(), None);
    assert_eq!(stats.get_resident_bytes(), 0);
    let dis: WgpuSdrAccelerator = WgpuSdrAccelerator::disabled();
    assert_eq!(dis.status(), GpuStatus::Disabled);
    assert_eq!(dis.device_info(), None);
    assert!(!dis.is_resident(&idx));
    assert!(!dis.warm_up());
    assert!(!dis.is_available());
    assert_eq!(dis.status(), GpuStatus::Disabled);
    let dis_single: WgpuSdrAccelerator =
        WgpuSdrAccelerator::with_config(WgpuAcceleratorConfig::with_mode(ComputeMode::CpuSingle));
    assert_eq!(dis_single.status(), GpuStatus::Disabled);
    assert_eq!(dis_single.device_info(), None);
    assert!(!dis_single.is_resident(&idx));
    assert!(!dis_single.warm_up());
    assert!(!dis_single.is_available());
}
