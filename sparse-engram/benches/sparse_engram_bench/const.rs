/// Number of synthetic documents indexed in the router benchmark corpus.
pub(crate) const BENCH_DOC_COUNT: usize = 1_000;

/// Number of queries evaluated per batch benchmark iteration.
pub(crate) const BENCH_QUERY_COUNT: usize = 64;

/// Number of timed iterations executed for micro-benchmarks.
pub(crate) const BENCH_ITERS: usize = 20;

/// Top-k cutoff applied to single and batch retrieval benchmarks.
pub(crate) const BENCH_TOP_K: usize = 5;

/// Minimum active-bit overlap floor applied during router benchmarks.
pub(crate) const BENCH_MIN_OVERLAP: u16 = 1;

/// Number of memory entries populated in the grounded memory benchmark.
pub(crate) const BENCH_MEMORY_ENTRIES: usize = 128;

/// Number of alias rules registered in the alias router benchmark.
pub(crate) const BENCH_ALIAS_RULES: usize = 256;

/// Sample domain vocabulary terms mixed into synthetic benchmark documents.
pub(crate) const BENCH_TOPICS: &[&str] = &[
    "sparse engram cortex deterministic memory retrieval",
    "vulkan metal webgpu compute shader acceleration",
    "hippocampus neocortex sleep consolidation replay",
    "closed world grounding strict citation abstention",
    "inverted bit index posting list topk heap",
    "unicode cjk bigram tokenizer lexicon encoder",
];

/// Sample metadata tag labels assigned to benchmark documents.
pub(crate) const BENCH_TAGS: &[&str] = &["core", "gpu", "memory", "search"];

/// Sample category label used by grounded memory benchmark entries.
pub(crate) const BENCH_CATEGORY_INFRA: &str = "infra";

/// Sample bilingual alias expansion used in the alias benchmark.
pub(crate) const BENCH_ALIAS_EXPANSION: &str = "sparse memory retrieval engine";

/// Sample alias query cue evaluated in the alias batch benchmark.
pub(crate) const BENCH_ALIAS_QUERY_PREFIX: &str = "lookup";

/// Document count for the ultra-large uncorrelated SWAR matrix benchmark (`64K` docs).
pub(crate) const BENCH_SWAR_LARGE_DOCS: u32 = 65_536;

/// SDR width (bit-plane count) for the ultra-large uncorrelated SWAR benchmark.
pub(crate) const BENCH_SWAR_LARGE_WIDTH: u16 = 2_048;

/// Uncorrelated query count for the ultra-large SWAR matrix benchmark.
pub(crate) const BENCH_SWAR_LARGE_QUERIES: usize = 512;

/// Block size for the ultra-large uncorrelated SWAR matrix benchmark (`2048 / 64 = 32` active bits per SDR).
pub(crate) const BENCH_SWAR_LARGE_ACTIVE: u16 = 64;
