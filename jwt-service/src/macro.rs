/// Detects ARMv8 SHA-2 instruction support at runtime.
#[doc(hidden)]
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
#[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
#[cfg(not(debug_assertions))]
#[macro_export]
macro_rules! detect_aarch64_sha2 {
    () => {
        is_aarch64_feature_detected!("sha2")
    };
}
