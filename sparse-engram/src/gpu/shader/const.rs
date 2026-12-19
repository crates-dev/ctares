use super::*;

/// Horizontal workgroup thread count for the bit-plane overlap compute shader.
pub(crate) const WORKGROUP_SIZE_X: u32 = 64;

/// Number of `u32` fields stored in one GPU `Hit` record (`query_idx`, `doc_id`, `overlap`).
pub(crate) const HIT_RECORD_WORDS: usize = 3;

/// Byte stride of one GPU `Hit` record (`12` bytes).
pub(crate) const HIT_RECORD_BYTES: usize = HIT_RECORD_WORDS * size_of::<u32>();

/// Number of `u32` fields in the uniform `QueryParams` struct (`32` bytes total).
pub(crate) const PARAMS_WORD_COUNT: usize = 8;

/// Uniform buffer size in bytes for `QueryParams`.
pub(crate) const PARAMS_BUFFER_BYTES: u64 = (PARAMS_WORD_COUNT * size_of::<u32>()) as u64;

/// Number of `u32` atomic metadata words (`hit_count`, `overflow_flag`).
pub(crate) const HIT_META_WORDS: usize = 2;

/// Atomic hit-metadata buffer size in bytes (`8` bytes: `[hit_count, overflow_flag]`).
pub(crate) const HIT_META_BUFFER_BYTES: u64 = (HIT_META_WORDS * size_of::<u32>()) as u64;

/// WGSL entry point function name.
pub(crate) const SHADER_ENTRY_POINT: &str = "overlap_batch";

/// Debug label for the `wgpu` compute device.
pub(crate) const LABEL_DEVICE: &str = "sparse_engram_wgpu_device";

/// Debug label for the WGSL shader module.
pub(crate) const LABEL_SHADER_MODULE: &str = "sparse_engram_bit_plane_shader";

/// Debug label for the compute bind-group layout.
pub(crate) const LABEL_BIND_GROUP_LAYOUT: &str = "sparse_engram_bit_plane_bgl";

/// Debug label for the compute pipeline layout.
pub(crate) const LABEL_PIPELINE_LAYOUT: &str = "sparse_engram_bit_plane_pl";

/// Debug label for the compute pipeline.
pub(crate) const LABEL_COMPUTE_PIPELINE: &str = "sparse_engram_bit_plane_pipeline";

/// Debug label for the resident transposed bit-plane storage buffer.
pub(crate) const LABEL_BIT_PLANES_BUFFER: &str = "sparse_engram_bit_planes";

/// Debug label for the uniform parameter buffer.
pub(crate) const LABEL_PARAMS_BUFFER: &str = "sparse_engram_query_params";

/// Debug label for the concatenated query active-bit storage buffer.
pub(crate) const LABEL_QUERY_BITS_BUFFER: &str = "sparse_engram_query_bits";

/// Debug label for the query prefix-offset storage buffer.
pub(crate) const LABEL_QUERY_OFFSETS_BUFFER: &str = "sparse_engram_query_offsets";

/// Debug label for the atomic hit-counter storage buffer.
pub(crate) const LABEL_HIT_COUNT_BUFFER: &str = "sparse_engram_hit_count";

/// Debug label for the host-readable atomic hit-counter staging buffer.
pub(crate) const LABEL_HIT_COUNT_STAGING: &str = "sparse_engram_hit_count_staging";

/// Debug label for the compact hit-record storage buffer.
pub(crate) const LABEL_HITS_BUFFER: &str = "sparse_engram_hits";

/// Debug label for the host-readable hit-record staging buffer.
pub(crate) const LABEL_HITS_STAGING: &str = "sparse_engram_hits_staging";

/// Debug label for the cached compute bind group.
pub(crate) const LABEL_BIND_GROUP: &str = "sparse_engram_query_bg";

/// Debug label for the compute command encoder.
pub(crate) const LABEL_COMMAND_ENCODER: &str = "sparse_engram_query_encoder";

/// Debug label for the bounded second-stage staging copy encoder.
pub(crate) const LABEL_COPY_ENCODER: &str = "sparse_engram_hits_copy_encoder";

/// Debug label for the compute pass.
pub(crate) const LABEL_COMPUTE_PASS: &str = "sparse_engram_query_pass";

/// WGSL compute shader evaluating exact transposed bit-plane SDR overlaps with workgroup-local hit compaction.
pub(crate) const BIT_PLANE_SHADER_WGSL: &str = r#"
struct QueryParams {
    width: u32,
    words_per_plane: u32,
    item_capacity: u32,
    query_count: u32,
    min_overlap: u32,
    max_hits: u32,
    reserved0: u32,
    reserved1: u32,
};

struct Hit {
    query_idx: u32,
    doc_id: u32,
    overlap: u32,
};

@group(0) @binding(0) var<uniform> params: QueryParams;
@group(0) @binding(1) var<storage, read> bit_planes: array<u32>;
@group(0) @binding(2) var<storage, read> query_bits: array<u32>;
@group(0) @binding(3) var<storage, read> query_offsets: array<u32>;
@group(0) @binding(4) var<storage, read_write> hit_meta: array<atomic<u32>, 2>;
@group(0) @binding(5) var<storage, read_write> hits: array<Hit>;

var<workgroup> wg_hit_count: atomic<u32>;
var<workgroup> wg_base_slot: u32;

@compute @workgroup_size(64, 1, 1)
fn overlap_batch(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let word_idx: u32 = gid.x;
    let query_idx: u32 = gid.y;
    let base_doc: u32 = word_idx * 32u;
    var local_packed: array<u32, 32>;
    var local_count: u32 = 0u;
    if (word_idx < params.words_per_plane && query_idx < params.query_count) {
        let start: u32 = query_offsets[query_idx];
        let end: u32 = query_offsets[query_idx + 1u];
        let qlen: u32 = end - start;
        if (qlen > 0u && qlen >= params.min_overlap) {
            let remaining: u32 = params.item_capacity - base_doc;
            var valid_mask: u32 = 0xffffffffu;
            if (remaining < 32u) {
                valid_mask = (1u << remaining) - 1u;
            }
            let thr: u32 = params.min_overlap;
            if (qlen <= 63u) {
                var c0: u32 = 0u;
                var c1: u32 = 0u;
                var c2: u32 = 0u;
                var c3: u32 = 0u;
                var c4: u32 = 0u;
                var c5: u32 = 0u;
                for (var i: u32 = start; i < end; i = i + 1u) {
                    let bit: u32 = query_bits[i];
                    let w: u32 = bit_planes[bit * params.words_per_plane + word_idx] & valid_mask;
                    let k0: u32 = c0 & w;
                    c0 = c0 ^ w;
                    let k1: u32 = c1 & k0;
                    c1 = c1 ^ k0;
                    let k2: u32 = c2 & k1;
                    c2 = c2 ^ k1;
                    let k3: u32 = c3 & k2;
                    c3 = c3 ^ k2;
                    let k4: u32 = c4 & k3;
                    c4 = c4 ^ k3;
                    c5 = c5 ^ k4;
                }
                var ge: u32 = 0xffffffffu;
                if ((thr & 1u) != 0u) { ge = c0 & ge; } else { ge = c0 | ge; }
                if ((thr & 2u) != 0u) { ge = c1 & ge; } else { ge = c1 | ge; }
                if ((thr & 4u) != 0u) { ge = c2 & ge; } else { ge = c2 | ge; }
                if ((thr & 8u) != 0u) { ge = c3 & ge; } else { ge = c3 | ge; }
                if ((thr & 16u) != 0u) { ge = c4 & ge; } else { ge = c4 | ge; }
                if ((thr & 32u) != 0u) { ge = c5 & ge; } else { ge = c5 | ge; }
                var hit_mask: u32 = ge & valid_mask;
                while (hit_mask != 0u) {
                    let lane: u32 = countTrailingZeros(hit_mask);
                    hit_mask = hit_mask & (hit_mask - 1u);
                    let ov: u32 = ((c0 >> lane) & 1u)
                        | (((c1 >> lane) & 1u) << 1u)
                        | (((c2 >> lane) & 1u) << 2u)
                        | (((c3 >> lane) & 1u) << 3u)
                        | (((c4 >> lane) & 1u) << 4u)
                        | (((c5 >> lane) & 1u) << 5u);
                    local_packed[local_count] = (lane << 16u) | ov;
                    local_count = local_count + 1u;
                }
            } else {
                var acc: array<u32, 16>;
                for (var p: u32 = 0u; p < 16u; p = p + 1u) {
                    acc[p] = 0u;
                }
                for (var i: u32 = start; i < end; i = i + 1u) {
                    let bit: u32 = query_bits[i];
                    var carry: u32 = bit_planes[bit * params.words_per_plane + word_idx] & valid_mask;
                    for (var p: u32 = 0u; p < 16u; p = p + 1u) {
                        if (carry == 0u) {
                            break;
                        }
                        let prev: u32 = acc[p];
                        acc[p] = prev ^ carry;
                        carry = prev & carry;
                    }
                }
                var ge: u32 = 0xffffffffu;
                for (var p: u32 = 0u; p < 16u; p = p + 1u) {
                    if (((thr >> p) & 1u) != 0u) {
                        ge = acc[p] & ge;
                    } else {
                        ge = acc[p] | ge;
                    }
                }
                var hit_mask: u32 = ge & valid_mask;
                while (hit_mask != 0u) {
                    let lane: u32 = countTrailingZeros(hit_mask);
                    hit_mask = hit_mask & (hit_mask - 1u);
                    var ov: u32 = 0u;
                    for (var p: u32 = 0u; p < 16u; p = p + 1u) {
                        ov = ov | (((acc[p] >> lane) & 1u) << p);
                    }
                    local_packed[local_count] = (lane << 16u) | ov;
                    local_count = local_count + 1u;
                }
            }
        }
    }
    if (lid.x == 0u) {
        atomicStore(&wg_hit_count, 0u);
    }
    workgroupBarrier();
    var local_base: u32 = 0u;
    if (local_count > 0u) {
        local_base = atomicAdd(&wg_hit_count, local_count);
    }
    workgroupBarrier();
    if (lid.x == 0u) {
        let total: u32 = atomicLoad(&wg_hit_count);
        if (total == 0u || atomicLoad(&hit_meta[1]) != 0u) {
            wg_base_slot = params.max_hits;
        } else {
            let base: u32 = atomicAdd(&hit_meta[0], total);
            if (base > params.max_hits || total > params.max_hits - base) {
                atomicStore(&hit_meta[1], 1u);
                wg_base_slot = params.max_hits;
            } else {
                wg_base_slot = base;
            }
        }
    }
    workgroupBarrier();
    if (local_count > 0u && wg_base_slot < params.max_hits) {
        let out_base: u32 = wg_base_slot + local_base;
        for (var k: u32 = 0u; k < local_count; k = k + 1u) {
            let packed: u32 = local_packed[k];
            hits[out_base + k] = Hit(query_idx, base_doc + (packed >> 16u), packed & 0xffffu);
        }
    }
}
"#;
