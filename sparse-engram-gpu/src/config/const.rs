/// Default maximum resident bit-plane buffer size in bytes (`256 MiB`).
pub const DEFAULT_MAX_BIT_PLANE_BYTES: usize = 256 * 1024 * 1024;

/// Default maximum number of overlap hits returned per GPU batch dispatch (`1,048,576`).
pub const DEFAULT_MAX_HITS_PER_BATCH: usize = 1_048_576;
