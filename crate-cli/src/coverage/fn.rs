use super::*;

/// Checks whether a source file belongs to tracked workspace production Rust code.
///
/// # Arguments
///
/// - `&Path` - Candidate source file path.
/// - `&Path` - Canonical workspace root directory.
/// - `&[String]` - Excluded package or relative directory prefixes.
///
/// # Returns
///
/// - `Option<(String, PathBuf)>` - Normalized workspace-relative POSIX path and resolved path if tracked, or `None`.
pub(crate) fn classify_tracked_source(
    file_path: &Path,
    repo_root: &Path,
    excludes: &[String],
) -> Option<(String, PathBuf)> {
    let resolved: PathBuf = match file_path.strip_prefix(repo_root) {
        Ok(rel)
            if !rel
                .components()
                .any(|c: Component<'_>| matches!(c, Component::ParentDir)) =>
        {
            file_path.to_path_buf()
        }
        _ => fs::canonicalize(file_path).unwrap_or_else(|_: io::Error| file_path.to_path_buf()),
    };
    let rel_path: &Path = resolved.strip_prefix(repo_root).ok()?;
    let rel_str: String = rel_path.to_string_lossy().replace('\\', "/");
    if !rel_str.ends_with(EXT_RS_SUFFIX)
        || rel_str.starts_with(PATH_PREFIX_TESTS)
        || rel_str.contains(PATH_SEG_TESTS)
        || rel_str.ends_with(PATH_SUFFIX_TESTS_RS)
        || rel_str.starts_with(PATH_PREFIX_TARGET)
        || rel_str.contains(PATH_SEG_TARGET)
    {
        return None;
    }
    for ex in excludes {
        let trimmed: &str = ex.trim_end_matches('/');
        if let Some(rest) = rel_str.strip_prefix(trimmed)
            && (rest.is_empty() || rest.starts_with('/'))
        {
            return None;
        }
    }
    Some((rel_str, resolved))
}

/// Records the maximum execution `count` observed for 1-based `line` into dense `line_counts`.
///
/// # Arguments
///
/// - `&mut Vec<u64>` - Dense 1-based line execution table (`LINE_COUNT_UNSET` for non-executable lines).
/// - `usize` - 1-based source line number.
/// - `usize` - Observed execution count.
#[inline(always)]
fn record_line_count(line_counts: &mut Vec<u64>, line: usize, count: usize) {
    if line >= line_counts.len() {
        line_counts.resize(line + 1, LINE_COUNT_UNSET);
    }
    let cnt: u64 = count as u64;
    let slot: &mut u64 = &mut line_counts[line];
    if *slot == LINE_COUNT_UNSET || cnt > *slot {
        *slot = cnt;
    }
}

/// Applies one decoded `llvm-cov` segment row using its immediate lookahead row into dense `line_counts`.
///
/// # Arguments
///
/// - `LlvmSegmentRow` - Current segment row to apply.
/// - `Option<LlvmSegmentRow>` - Immediate next segment row for span termination, if any.
/// - `&mut Vec<u64>` - Destination dense table from 1-based line number to max execution count.
#[inline(always)]
pub(crate) fn apply_segment_with_lookahead(
    seg: LlvmSegmentRow,
    next: Option<LlvmSegmentRow>,
    line_counts: &mut Vec<u64>,
) {
    if seg.tuple_len >= 5 && seg.has_count && !seg.is_gap {
        let cnt: u64 = seg.count as u64;
        if let Some(next_seg) = next
            && next_seg.tuple_len >= 2
        {
            let end_line: usize = if next_seg.col > 1 {
                next_seg.line
            } else {
                next_seg.line.saturating_sub(1)
            };
            let max_line: usize = if seg.is_entry {
                seg.line.max(end_line)
            } else {
                end_line
            };
            if max_line >= line_counts.len() {
                line_counts.resize(max_line + 1, LINE_COUNT_UNSET);
            }
            let ptr: *mut u64 = line_counts.as_mut_ptr();
            if seg.is_entry {
                unsafe {
                    let slot: &mut u64 = &mut *ptr.add(seg.line);
                    if *slot == LINE_COUNT_UNSET || cnt > *slot {
                        *slot = cnt;
                    }
                }
            }
            if end_line >= seg.line {
                let mut ln: usize = seg.line;
                while ln <= end_line {
                    unsafe {
                        let slot: &mut u64 = &mut *ptr.add(ln);
                        if *slot == LINE_COUNT_UNSET || cnt > *slot {
                            *slot = cnt;
                        }
                    }
                    ln += 1;
                }
            }
        } else if seg.is_entry {
            record_line_count(line_counts, seg.line, seg.count);
        }
    }
}

/// Formats an optional threshold label for summary logging.
///
/// # Arguments
///
/// - `Option<f64>` - Optional threshold value.
///
/// # Returns
///
/// - `String` - Formatted threshold text or `ungated`.
pub(crate) fn format_threshold_label(threshold: Option<f64>) -> String {
    match threshold {
        Some(val) => format!(">= {val:.2}%"),
        None => THRESHOLD_UNGATED_LABEL.to_owned(),
    }
}

/// Maps a `serde_json::Error` into `CoverageError::ReportParseFailed`.
///
/// # Arguments
///
/// - `serde_json::Error` - JSON serialization or deserialization error.
///
/// # Returns
///
/// - `CoverageError` - Wrapped parse/serialization error.
pub(crate) fn map_serde_err(err: serde_json::Error) -> CoverageError {
    CoverageError::ReportParseFailed(err.to_string())
}

/// Resolves a raw filename from LLVM export into a cached accumulator slot index inside `accum`.
///
/// # Arguments
///
/// - `&mut StreamAccum` - Target accumulation state with raw-path cache and merged file list.
/// - `Cow<'_, str>` - Raw filename string from the LLVM JSON payload.
/// - `&Path` - Canonical workspace root directory.
/// - `&[String]` - Excluded package or directory prefixes.
///
/// # Returns
///
/// - `Option<usize>` - Accumulator slot index when the file is tracked, otherwise `None`.
pub(crate) fn resolve_file_slot(
    accum: &mut StreamAccum,
    raw_filename: Cow<'_, str>,
    repo_root: &Path,
    excludes: &[String],
) -> Option<usize> {
    if let Some(&cached) = accum.raw_path_cache.get(raw_filename.as_ref()) {
        return cached;
    }
    let slot: Option<usize> =
        classify_tracked_source(Path::new(raw_filename.as_ref()), repo_root, excludes).map(
            |(rel_name, resolved_file): (String, PathBuf)| {
                if let Some(&existing) = accum.rel_to_slot.get(&rel_name) {
                    existing
                } else {
                    let idx: usize = accum.merged_files.len();
                    accum.rel_to_slot.insert(rel_name.clone(), idx);
                    accum.merged_files.push(MergedFileAccum {
                        rel_name,
                        resolved_file,
                        lines: Vec::new(),
                        branches: SpanHashMap::default(),
                        regions: SpanHashMap::default(),
                        functions: SpanHashMap::default(),
                    });
                    idx
                }
            },
        );
    accum.raw_path_cache.insert(raw_filename.into_owned(), slot);
    slot
}

/// Checks whether a sorted line slice contains at least one line within `[start, end]`.
///
/// # Arguments
///
/// - `&[usize]` - Ascending sorted changed 1-based line numbers.
/// - `usize` - Inclusive range start line.
/// - `usize` - Inclusive range end line.
///
/// # Returns
///
/// - `bool` - `true` if any changed line lies inside `[start, end]`.
#[inline]
pub(crate) fn range_intersects_sorted(sorted_lines: &[usize], start: usize, end: usize) -> bool {
    let idx: usize = sorted_lines.partition_point(|&ln: &usize| ln < start);
    idx < sorted_lines.len() && sorted_lines[idx] <= end
}

/// Scans top-level `data[].files[]` and `data[].functions[]` raw JSON object spans in one pass.
///
/// # Arguments
///
/// - `&'a [u8]` - Raw UTF-8 JSON bytes produced by `cargo llvm-cov --json`.
///
/// # Returns
///
/// - `Result<JsonSpanPair<'a>, CoverageError>` - Raw object spans for `files` and `functions`.
pub(crate) fn collect_llvm_export_spans<'a>(
    raw_bytes: &'a [u8],
) -> Result<JsonSpanPair<'a>, CoverageError> {
    let mut cur: JsonCursor<'a> = JsonCursor::new(raw_bytes);
    let mut file_spans: Vec<&'a [u8]> = Vec::new();
    let mut func_spans: Vec<&'a [u8]> = Vec::new();
    cur.expect_byte(JSON_LBRACE)?;
    let mut first_top: bool = true;
    loop {
        cur.skip_ws();
        if cur.consume_if(JSON_RBRACE) {
            break;
        }
        if !first_top {
            cur.expect_byte(JSON_COMMA)?;
        }
        first_top = false;
        let key: Cow<'a, str> = cur.parse_string()?;
        cur.expect_byte(JSON_COLON)?;
        if key.as_ref() == COV_JSON_KEY_DATA {
            cur.expect_byte(JSON_LBRACKET)?;
            let mut first_data: bool = true;
            loop {
                cur.skip_ws();
                if cur.consume_if(JSON_RBRACKET) {
                    break;
                }
                if !first_data {
                    cur.expect_byte(JSON_COMMA)?;
                }
                first_data = false;
                cur.expect_byte(JSON_LBRACE)?;
                let mut first_field: bool = true;
                loop {
                    cur.skip_ws();
                    if cur.consume_if(JSON_RBRACE) {
                        break;
                    }
                    if !first_field {
                        cur.expect_byte(JSON_COMMA)?;
                    }
                    first_field = false;
                    let dkey: Cow<'a, str> = cur.parse_string()?;
                    cur.expect_byte(JSON_COLON)?;
                    if dkey.as_ref() == COV_JSON_KEY_FILES {
                        cur.collect_object_array(&mut file_spans)?;
                    } else if dkey.as_ref() == COV_JSON_KEY_FUNCTIONS {
                        cur.collect_object_array(&mut func_spans)?;
                    } else {
                        cur.skip_value()?;
                    }
                }
            }
        } else {
            cur.skip_value()?;
        }
    }
    cur.skip_ws();
    if cur.pos != cur.bytes.len() {
        return Err(CoverageError::ReportParseFailed(
            COV_JSON_ERR_SYNTAX.to_owned(),
        ));
    }
    Ok((file_spans, func_spans))
}

/// Streams a `files[].segments` JSON array directly from `cur` into `line_counts` with zero intermediate scan.
///
/// # Arguments
///
/// - `&mut JsonCursor<'_>` - Active JSON byte cursor positioned before `[`.
/// - `Option<&mut Vec<u64>>` - Optional destination dense line table (`None` validates syntax only).
///
/// # Returns
///
/// - `Result<(), CoverageError>` - `Ok(())` on valid JSON segment rows, or `ReportParseFailed`.
fn stream_segments_cursor(
    cur: &mut JsonCursor<'_>,
    mut line_counts: Option<&mut Vec<u64>>,
) -> Result<(), CoverageError> {
    cur.expect_byte(JSON_LBRACKET)?;
    let mut prev: Option<LlvmSegmentRow> = None;
    let mut first: bool = true;
    loop {
        cur.skip_ws();
        if cur.consume_if(JSON_RBRACKET) {
            break;
        }
        if !first {
            cur.expect_byte(JSON_COMMA)?;
        }
        first = false;
        let row: LlvmSegmentRow = cur.parse_segment_row()?;
        if let Some(lines) = line_counts.as_deref_mut() {
            if let Some(prev_row) = prev {
                apply_segment_with_lookahead(prev_row, Some(row), lines);
            }
            prev = Some(row);
        }
    }
    if let (Some(prev_row), Some(lines)) = (prev, line_counts) {
        apply_segment_with_lookahead(prev_row, None, lines);
    }
    Ok(())
}

/// Streams a `files[].branches` JSON array directly from `cur` into `branches` with zero intermediate scan.
///
/// # Arguments
///
/// - `&mut JsonCursor<'_>` - Active JSON byte cursor positioned before `[`.
/// - `Option<&mut SpanHashMap<(usize, usize)>>` - Optional destination branch map.
///
/// # Returns
///
/// - `Result<(), CoverageError>` - `Ok(())` on valid JSON branch rows, or `ReportParseFailed`.
fn stream_branches_cursor(
    cur: &mut JsonCursor<'_>,
    mut branches: Option<&mut SpanHashMap<(usize, usize)>>,
) -> Result<(), CoverageError> {
    cur.expect_byte(JSON_LBRACKET)?;
    let mut first: bool = true;
    loop {
        cur.skip_ws();
        if cur.consume_if(JSON_RBRACKET) {
            break;
        }
        if !first {
            cur.expect_byte(JSON_COMMA)?;
        }
        first = false;
        if let Some((key, t_cnt, f_cnt)) = cur.parse_branch_row()?
            && let Some(map) = branches.as_deref_mut()
        {
            let slot: &mut (usize, usize) = map.entry(key).or_insert((0, 0));
            slot.0 = slot.0.saturating_add(t_cnt);
            slot.1 = slot.1.saturating_add(f_cnt);
        }
    }
    Ok(())
}

/// Streams a `functions[].regions` JSON array directly from `cur` into per-file region accumulators.
///
/// # Arguments
///
/// - `&mut JsonCursor<'_>` - Active JSON byte cursor positioned before `[`.
/// - `&[Option<usize>]` - Pre-resolved accumulator slot indices aligned with `functions[].filenames`.
/// - `bool` - Whether the function's primary file is tracked.
/// - `&mut [MergedFileAccum]` - Worker-local per-file accumulators.
///
/// # Returns
///
/// - `Result<Option<CoverageSpanKey>, CoverageError>` - Primary function span key (if any) or parse error.
fn stream_regions_cursor(
    cur: &mut JsonCursor<'_>,
    file_slots: &[Option<usize>],
    track_primary: bool,
    merged_files: &mut [MergedFileAccum],
) -> Result<Option<CoverageSpanKey>, CoverageError> {
    cur.expect_byte(JSON_LBRACKET)?;
    let mut fn_span: Option<CoverageSpanKey> = None;
    let mut first: bool = true;
    loop {
        cur.skip_ws();
        if cur.consume_if(JSON_RBRACKET) {
            break;
        }
        if !first {
            cur.expect_byte(JSON_COMMA)?;
        }
        first = false;
        if let Some((coords, count, file_id, kind)) = cur.parse_region_row()?
            && track_primary
            && kind == 0
            && let Some(Some(reg_slot)) = file_slots.get(file_id).copied()
        {
            if file_id == 0 && fn_span.is_none() {
                fn_span = Some(coords);
            }
            let r_slot: &mut usize = merged_files[reg_slot].regions.entry(coords).or_insert(0);
            if count > *r_slot {
                *r_slot = count;
            }
        }
    }
    Ok(fn_span)
}

/// Parses one raw `files[]` JSON object span and folds its line and branch metrics into `accum`.
///
/// # Arguments
///
/// - `&mut StreamAccum` - Target coverage accumulation state.
/// - `&[u8]` - Raw UTF-8 JSON bytes for one `files[]` object (`{...}`).
/// - `&Path` - Canonical workspace root directory.
/// - `&[String]` - Excluded package or relative directory prefixes.
///
/// # Returns
///
/// - `Result<(), CoverageError>` - `Ok(())` on valid file object, or `ReportParseFailed`.
pub(crate) fn process_file_span(
    accum: &mut StreamAccum,
    span: &[u8],
    repo_root: &Path,
    excludes: &[String],
) -> Result<(), CoverageError> {
    let mut cur: JsonCursor<'_> = JsonCursor::new(span);
    cur.expect_byte(JSON_LBRACE)?;
    let mut has_filename: bool = false;
    let mut slot_opt: Option<usize> = None;
    let mut seg_span: Option<&[u8]> = None;
    let mut br_span: Option<&[u8]> = None;
    let mut first: bool = true;
    loop {
        cur.skip_ws();
        if cur.consume_if(JSON_RBRACE) {
            break;
        }
        if !first {
            cur.expect_byte(JSON_COMMA)?;
        }
        first = false;
        let key: Cow<'_, str> = cur.parse_string()?;
        cur.expect_byte(JSON_COLON)?;
        match key.as_ref() {
            COV_JSON_KEY_FILENAME => {
                let fname: Cow<'_, str> = cur.parse_string()?;
                slot_opt = resolve_file_slot(accum, fname, repo_root, excludes);
                has_filename = true;
            }
            COV_JSON_KEY_SEGMENTS => {
                if has_filename {
                    let target: Option<&mut Vec<u64>> =
                        slot_opt.map(|s: usize| &mut accum.merged_files[s].lines);
                    stream_segments_cursor(&mut cur, target)?;
                } else {
                    seg_span = Some(cur.capture_bracket_span(JSON_LBRACKET, JSON_RBRACKET)?);
                }
            }
            COV_JSON_KEY_BRANCHES => {
                if has_filename {
                    let target: Option<&mut SpanHashMap<(usize, usize)>> =
                        slot_opt.map(|s: usize| &mut accum.merged_files[s].branches);
                    stream_branches_cursor(&mut cur, target)?;
                } else {
                    br_span = Some(cur.capture_bracket_span(JSON_LBRACKET, JSON_RBRACKET)?);
                }
            }
            _ => cur.skip_value()?,
        }
    }
    if let Some(seg_bytes) = seg_span {
        let target: Option<&mut Vec<u64>> =
            slot_opt.map(|s: usize| &mut accum.merged_files[s].lines);
        let mut seg_cur: JsonCursor<'_> = JsonCursor::new(seg_bytes);
        stream_segments_cursor(&mut seg_cur, target)?;
    }
    if let Some(br_bytes) = br_span {
        let target: Option<&mut SpanHashMap<(usize, usize)>> =
            slot_opt.map(|s: usize| &mut accum.merged_files[s].branches);
        let mut br_cur: JsonCursor<'_> = JsonCursor::new(br_bytes);
        stream_branches_cursor(&mut br_cur, target)?;
    }
    Ok(())
}

/// Parses one raw `functions[]` JSON object span and folds its region and function metrics into `accum`.
///
/// # Arguments
///
/// - `&mut StreamAccum` - Target coverage accumulation state.
/// - `&[u8]` - Raw UTF-8 JSON bytes for one `functions[]` object (`{...}`).
/// - `&Path` - Canonical workspace root directory.
/// - `&[String]` - Excluded package or relative directory prefixes.
/// - `&mut Vec<Option<usize>>` - Reusable scratch buffer storing resolved file slot indices.
///
/// # Returns
///
/// - `Result<(), CoverageError>` - `Ok(())` on valid function object, or `ReportParseFailed`.
pub(crate) fn process_func_span(
    accum: &mut StreamAccum,
    span: &[u8],
    repo_root: &Path,
    excludes: &[String],
    resolved_slots: &mut Vec<Option<usize>>,
) -> Result<(), CoverageError> {
    let mut cur: JsonCursor<'_> = JsonCursor::new(span);
    cur.expect_byte(JSON_LBRACE)?;
    let mut count: usize = 0;
    let mut reg_span: Option<&[u8]> = None;
    let mut fn_span: Option<CoverageSpanKey> = None;
    let mut has_filenames: bool = false;
    resolved_slots.clear();
    let mut first: bool = true;
    loop {
        cur.skip_ws();
        if cur.consume_if(JSON_RBRACE) {
            break;
        }
        if !first {
            cur.expect_byte(JSON_COMMA)?;
        }
        first = false;
        let key: Cow<'_, str> = cur.parse_string()?;
        cur.expect_byte(JSON_COLON)?;
        match key.as_ref() {
            COV_JSON_KEY_COUNT => count = cur.parse_u64()? as usize,
            COV_JSON_KEY_FILENAMES => {
                cur.expect_byte(JSON_LBRACKET)?;
                let mut first_fn: bool = true;
                loop {
                    cur.skip_ws();
                    if cur.consume_if(JSON_RBRACKET) {
                        break;
                    }
                    if !first_fn {
                        cur.expect_byte(JSON_COMMA)?;
                    }
                    first_fn = false;
                    let fname: Cow<'_, str> = cur.parse_string()?;
                    let slot: Option<usize> = resolve_file_slot(accum, fname, repo_root, excludes);
                    resolved_slots.push(slot);
                }
                has_filenames = true;
            }
            COV_JSON_KEY_REGIONS => {
                if has_filenames {
                    let track_primary: bool = resolved_slots.first().copied().flatten().is_some();
                    fn_span = stream_regions_cursor(
                        &mut cur,
                        resolved_slots,
                        track_primary,
                        &mut accum.merged_files,
                    )?;
                } else {
                    reg_span = Some(cur.capture_bracket_span(JSON_LBRACKET, JSON_RBRACKET)?);
                }
            }
            _ => cur.skip_value()?,
        }
    }
    let primary_slot: Option<usize> = resolved_slots.first().copied().flatten();
    if primary_slot.is_some() {
        accum.inst_total += 1;
        if count > 0 {
            accum.inst_covered += 1;
        }
    }
    if let Some(reg_bytes) = reg_span {
        let mut reg_cur: JsonCursor<'_> = JsonCursor::new(reg_bytes);
        fn_span = stream_regions_cursor(
            &mut reg_cur,
            resolved_slots,
            primary_slot.is_some(),
            &mut accum.merged_files,
        )?;
    }
    if let (Some(p_slot), Some(span_key)) = (primary_slot, fn_span) {
        let f_slot: &mut usize = accum.merged_files[p_slot]
            .functions
            .entry(span_key)
            .or_insert(0);
        if count > *f_slot {
            *f_slot = count;
        }
    }
    Ok(())
}

/// Parses and accumulates a worker shard of `files[]` and `functions[]` raw JSON object spans.
///
/// # Arguments
///
/// - `&[&[u8]]` - Slice of raw `files[]` JSON object bytes assigned to this worker.
/// - `&[&[u8]]` - Slice of raw `functions[]` JSON object bytes assigned to this worker.
/// - `&Path` - Canonical workspace root directory.
/// - `&[String]` - Excluded package or relative directory prefixes.
///
/// # Returns
///
/// - `Result<WorkerAccumResult, CoverageError>` - Worker-local merged coverage accumulators or parse error.
pub(crate) fn process_spans_chunk(
    file_spans: &[&[u8]],
    func_spans: &[&[u8]],
    repo_root: &Path,
    excludes: &[String],
) -> Result<WorkerAccumResult, CoverageError> {
    let mut accum: StreamAccum = StreamAccum::default();
    for &span in file_spans {
        process_file_span(&mut accum, span, repo_root, excludes)?;
    }
    let mut resolved_slots: Vec<Option<usize>> = Vec::new();
    for &span in func_spans {
        process_func_span(&mut accum, span, repo_root, excludes, &mut resolved_slots)?;
    }
    Ok(WorkerAccumResult {
        merged_files: accum.merged_files,
        inst_covered: accum.inst_covered,
        inst_total: accum.inst_total,
    })
}

/// Streams a `cargo llvm-cov --json` payload from any [`Read`] source using a `64 KiB` chunked buffer,
/// avoiding full-file allocation while preserving exact syntax validation and metric accumulation.
///
/// # Arguments
///
/// - `R` - Byte stream producing `cargo llvm-cov --json` output.
/// - `&Path` - Canonical workspace root directory.
/// - `&[String]` - Excluded package or relative directory prefixes.
///
/// # Returns
///
/// - `Result<WorkerAccumResult, CoverageError>` - Accumulated per-file coverage state or parse/I/O error.
pub(crate) fn stream_llvm_export_reader<R>(
    reader: R,
    repo_root: &Path,
    excludes: &[String],
) -> Result<WorkerAccumResult, CoverageError>
where
    R: Read,
{
    let mut stream: ChunkedJsonReader<R> = ChunkedJsonReader::new(reader);
    let mut accum: StreamAccum = StreamAccum::default();
    let mut key_buf: Vec<u8> = Vec::with_capacity(64);
    let mut obj_buf: Vec<u8> = Vec::with_capacity(4096);
    let mut resolved_slots: Vec<Option<usize>> = Vec::new();
    stream.expect_byte(JSON_LBRACE)?;
    let mut first_top: bool = true;
    loop {
        stream.skip_ws()?;
        if stream.consume_if(JSON_RBRACE)? {
            break;
        }
        if !first_top {
            stream.expect_byte(JSON_COMMA)?;
        }
        first_top = false;
        let top_key: String = stream.parse_string(&mut key_buf)?;
        stream.expect_byte(JSON_COLON)?;
        if top_key == COV_JSON_KEY_DATA {
            stream.expect_byte(JSON_LBRACKET)?;
            let mut first_data: bool = true;
            loop {
                stream.skip_ws()?;
                if stream.consume_if(JSON_RBRACKET)? {
                    break;
                }
                if !first_data {
                    stream.expect_byte(JSON_COMMA)?;
                }
                first_data = false;
                stream.expect_byte(JSON_LBRACE)?;
                let mut first_field: bool = true;
                loop {
                    stream.skip_ws()?;
                    if stream.consume_if(JSON_RBRACE)? {
                        break;
                    }
                    if !first_field {
                        stream.expect_byte(JSON_COMMA)?;
                    }
                    first_field = false;
                    let dkey: String = stream.parse_string(&mut key_buf)?;
                    stream.expect_byte(JSON_COLON)?;
                    if dkey == COV_JSON_KEY_FILES {
                        stream.expect_byte(JSON_LBRACKET)?;
                        let mut first_el: bool = true;
                        loop {
                            stream.skip_ws()?;
                            if stream.consume_if(JSON_RBRACKET)? {
                                break;
                            }
                            if !first_el {
                                stream.expect_byte(JSON_COMMA)?;
                            }
                            first_el = false;
                            stream.read_balanced_into(JSON_LBRACE, JSON_RBRACE, &mut obj_buf)?;
                            process_file_span(&mut accum, &obj_buf, repo_root, excludes)?;
                        }
                    } else if dkey == COV_JSON_KEY_FUNCTIONS {
                        stream.expect_byte(JSON_LBRACKET)?;
                        let mut first_el: bool = true;
                        loop {
                            stream.skip_ws()?;
                            if stream.consume_if(JSON_RBRACKET)? {
                                break;
                            }
                            if !first_el {
                                stream.expect_byte(JSON_COMMA)?;
                            }
                            first_el = false;
                            stream.read_balanced_into(JSON_LBRACE, JSON_RBRACE, &mut obj_buf)?;
                            process_func_span(
                                &mut accum,
                                &obj_buf,
                                repo_root,
                                excludes,
                                &mut resolved_slots,
                            )?;
                        }
                    } else {
                        stream.skip_value(&mut obj_buf)?;
                    }
                }
            }
        } else {
            stream.skip_value(&mut obj_buf)?;
        }
    }
    stream.skip_ws()?;
    if stream.peek_byte()?.is_some() {
        return Err(JsonCursor::syntax_err());
    }
    Ok(WorkerAccumResult {
        merged_files: accum.merged_files,
        inst_covered: accum.inst_covered,
        inst_total: accum.inst_total,
    })
}

/// Folds multiple per-worker [`WorkerAccumResult`] maps into a single canonical file vector and instantiation totals.
///
/// # Arguments
///
/// - `Vec<WorkerAccumResult>` - Per-worker coverage accumulation batches.
///
/// # Returns
///
/// - `(Vec<MergedFileAccum>, usize, usize)` - Combined per-file accumulators, covered instantiations, total instantiations.
pub(crate) fn merge_worker_accum_results(
    workers: Vec<WorkerAccumResult>,
) -> (Vec<MergedFileAccum>, usize, usize) {
    let mut rel_to_slot: HashMap<String, usize> = HashMap::new();
    let mut merged: Vec<MergedFileAccum> = Vec::new();
    let mut inst_covered: usize = 0;
    let mut inst_total: usize = 0;
    for worker in workers {
        inst_covered += worker.inst_covered;
        inst_total += worker.inst_total;
        for mut file_acc in worker.merged_files {
            if let Some(&slot_idx) = rel_to_slot.get(&file_acc.rel_name) {
                let dst: &mut MergedFileAccum = &mut merged[slot_idx];
                if file_acc.lines.len() > dst.lines.len() {
                    dst.lines.resize(file_acc.lines.len(), LINE_COUNT_UNSET);
                }
                for (ln, &cnt) in file_acc.lines.iter().enumerate() {
                    if cnt != LINE_COUNT_UNSET {
                        let d_slot: &mut u64 = &mut dst.lines[ln];
                        if *d_slot == LINE_COUNT_UNSET || cnt > *d_slot {
                            *d_slot = cnt;
                        }
                    }
                }
                if file_acc.branches.len() > dst.branches.len() {
                    swap(&mut dst.branches, &mut file_acc.branches);
                }
                for (key, (t_cnt, f_cnt)) in file_acc.branches {
                    let b_slot: &mut (usize, usize) = dst.branches.entry(key).or_insert((0, 0));
                    b_slot.0 = b_slot.0.saturating_add(t_cnt);
                    b_slot.1 = b_slot.1.saturating_add(f_cnt);
                }
                if file_acc.regions.len() > dst.regions.len() {
                    swap(&mut dst.regions, &mut file_acc.regions);
                }
                for (key, cnt) in file_acc.regions {
                    let r_slot: &mut usize = dst.regions.entry(key).or_insert(0);
                    if cnt > *r_slot {
                        *r_slot = cnt;
                    }
                }
                if file_acc.functions.len() > dst.functions.len() {
                    swap(&mut dst.functions, &mut file_acc.functions);
                }
                for (key, cnt) in file_acc.functions {
                    let f_slot: &mut usize = dst.functions.entry(key).or_insert(0);
                    if cnt > *f_slot {
                        *f_slot = cnt;
                    }
                }
            } else {
                let idx: usize = merged.len();
                rel_to_slot.insert(file_acc.rel_name.clone(), idx);
                merged.push(file_acc);
            }
        }
    }
    (merged, inst_covered, inst_total)
}

/// Computes the worker count for parallel coverage processing given `total_files`.
///
/// # Arguments
///
/// - `usize` - Number of tracked source files to process.
///
/// # Returns
///
/// - `usize` - Number of worker threads (`>= 1`).
#[inline(always)]
pub(crate) fn coverage_worker_count(total_files: usize) -> usize {
    if total_files < COV_PARALLEL_FILE_THRESHOLD {
        return 1;
    }
    let scaled: usize = (total_files / COV_FILES_PER_WORKER).max(1);
    available_parallelism()
        .map(|n: NonZeroUsize| n.get())
        .unwrap_or(1)
        .min(scaled)
        .min(total_files)
}

/// Summarizes a slice of merged per-file coverage accumulators into totals and per-file stats.
///
/// # Arguments
///
/// - `&[MergedFileAccum]` - Slice of per-file coverage accumulators.
/// - `&HashMap<PathBuf, HashSet<usize>>` - Changed 1-based lines per canonical file path.
///
/// # Returns
///
/// - `FileSummaryBatch` - Partial totals and per-file statistics for the slice.
pub(crate) fn summarize_merged_slice(
    slice: &[MergedFileAccum],
    changed_lines: &HashMap<PathBuf, HashSet<usize>>,
) -> FileSummaryBatch {
    let mut batch: FileSummaryBatch = FileSummaryBatch {
        files: Vec::with_capacity(slice.len()),
        ..FileSummaryBatch::default()
    };
    for accum in slice {
        let mut f_lc: usize = 0;
        let mut f_lcov: usize = 0;
        let mut missed_lines: Vec<usize> = Vec::new();
        for (ln, &cnt) in accum.lines.iter().enumerate() {
            if cnt != LINE_COUNT_UNSET {
                f_lc += 1;
                if cnt > 0 {
                    f_lcov += 1;
                } else {
                    missed_lines.push(ln);
                }
            }
        }
        let f_bc: usize = accum.branches.len() * 2;
        let f_bcov: usize = accum
            .branches
            .values()
            .map(|&(tc, fc): &(usize, usize)| usize::from(tc > 0) + usize::from(fc > 0))
            .sum();
        let f_rc: usize = accum.regions.len();
        let f_rcov: usize = accum
            .regions
            .values()
            .filter(|&&cnt: &&usize| cnt > 0)
            .count();
        let f_fc: usize = accum.functions.len();
        let f_fcov: usize = accum
            .functions
            .values()
            .filter(|&&cnt: &&usize| cnt > 0)
            .count();
        batch.lines_total += f_lc;
        batch.lines_covered += f_lcov;
        batch.branches_total += f_bc;
        batch.branches_covered += f_bcov;
        batch.regions_total += f_rc;
        batch.regions_covered += f_rcov;
        batch.functions_total += f_fc;
        batch.functions_covered += f_fcov;
        let mut missed_branches: Vec<[usize; 4]> = accum
            .branches
            .iter()
            .filter_map(
                |(&(ls, cs, _, _), &(tc, fc)): (&(usize, usize, usize, usize), &(usize, usize))| {
                    if tc == 0 || fc == 0 {
                        Some([ls, cs, tc, fc])
                    } else {
                        None
                    }
                },
            )
            .collect();
        missed_branches.sort_unstable();
        if let Some(diff_set) = changed_lines.get(&accum.resolved_file) {
            let mut sorted_diff: Vec<usize> = diff_set.iter().copied().collect();
            sorted_diff.sort_unstable();
            for &ln in &sorted_diff {
                if let Some(&cnt) = accum.lines.get(ln)
                    && cnt != LINE_COUNT_UNSET
                {
                    batch.inc_lines_total += 1;
                    if cnt > 0 {
                        batch.inc_lines_covered += 1;
                    }
                }
            }
            for (&(ls, _, _, _), &(tc, fc)) in &accum.branches {
                if diff_set.contains(&ls) {
                    batch.inc_branches_total += 2;
                    if tc > 0 {
                        batch.inc_branches_covered += 1;
                    }
                    if fc > 0 {
                        batch.inc_branches_covered += 1;
                    }
                }
            }
            for (&(ls, _, le, _), &cnt) in &accum.regions {
                if range_intersects_sorted(&sorted_diff, ls, le) {
                    batch.inc_regions_total += 1;
                    if cnt > 0 {
                        batch.inc_regions_covered += 1;
                    }
                }
            }
            for (&(ls, _, le, _), &cnt) in &accum.functions {
                if range_intersects_sorted(&sorted_diff, ls, le) {
                    batch.inc_functions_total += 1;
                    if cnt > 0 {
                        batch.inc_functions_covered += 1;
                    }
                }
            }
        }
        batch.files.push(FileCoverageStat {
            path: accum.rel_name.clone(),
            lines_covered: f_lcov,
            lines_total: f_lc,
            branches_covered: f_bcov,
            branches_total: f_bc,
            regions_covered: f_rcov,
            regions_total: f_rc,
            functions_covered: f_fcov,
            functions_total: f_fc,
            missed_lines,
            missed_branches,
        });
    }
    batch
}

/// Merges partial [`FileSummaryBatch`] results produced by parallel workers into a single batch.
///
/// # Arguments
///
/// - `Vec<FileSummaryBatch>` - Worker batches to fold.
/// - `usize` - Total number of files across all batches for exact preallocation.
///
/// # Returns
///
/// - `FileSummaryBatch` - Combined totals and concatenated per-file statistics.
pub(crate) fn merge_summary_batches(
    batches: Vec<FileSummaryBatch>,
    total_files: usize,
) -> FileSummaryBatch {
    let mut merged: FileSummaryBatch = FileSummaryBatch {
        files: Vec::with_capacity(total_files),
        ..FileSummaryBatch::default()
    };
    for part in batches {
        merged.lines_covered += part.lines_covered;
        merged.lines_total += part.lines_total;
        merged.branches_covered += part.branches_covered;
        merged.branches_total += part.branches_total;
        merged.regions_covered += part.regions_covered;
        merged.regions_total += part.regions_total;
        merged.functions_covered += part.functions_covered;
        merged.functions_total += part.functions_total;
        merged.inc_lines_covered += part.inc_lines_covered;
        merged.inc_lines_total += part.inc_lines_total;
        merged.inc_branches_covered += part.inc_branches_covered;
        merged.inc_branches_total += part.inc_branches_total;
        merged.inc_regions_covered += part.inc_regions_covered;
        merged.inc_regions_total += part.inc_regions_total;
        merged.inc_functions_covered += part.inc_functions_covered;
        merged.inc_functions_total += part.inc_functions_total;
        merged.files.extend(part.files);
    }
    merged
}

/// Evaluates one metric against an optional threshold and records any gate failure.
///
/// # Arguments
///
/// - `&str` - Metric identifier.
/// - `usize` - Covered item count.
/// - `usize` - Total item count.
/// - `Option<f64>` - Optional required percentage threshold.
/// - `&mut Vec<String>` - Accumulator for failed gate descriptions.
///
/// # Returns
///
/// - `MetricCoverage` - Computed coverage metric summary.
pub(crate) fn evaluate_metric(
    label: &str,
    covered: usize,
    total: usize,
    threshold: Option<f64>,
    failed_gates: &mut Vec<String>,
) -> MetricCoverage {
    let (percent, ok): (f64, bool) =
        CoverageRunner::check_optional_threshold(covered, total, threshold);
    if !ok {
        let req: f64 = threshold.unwrap_or(100.0);
        failed_gates.push(format!(
            "{label}: {covered}/{total} ({percent:.2}% < {req:.2}%)"
        ));
    }
    MetricCoverage::new(covered, total, percent)
}

/// Resolves excluded Cargo package names by matching directory prefixes or direct package names.
///
/// # Arguments
///
/// - `&Path` - Canonical workspace root directory.
/// - `&[String]` - Raw `--exclude` specifications.
///
/// # Returns
///
/// - `Vec<String>` - Package names to pass to `cargo llvm-cov --exclude`.
pub(crate) fn resolve_excluded_package_names(repo_root: &Path, excludes: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(excludes.len());
    for ex in excludes {
        let trimmed: &str = ex.trim_end_matches('/');
        let sub_manifest: PathBuf = repo_root.join(trimmed).join(CARGO_TOML);
        if let Ok(content) = fs::read_to_string(&sub_manifest)
            && let Ok(parsed) = from_str::<Value>(&content)
            && let Some(pkg_name) = parsed
                .get(TOML_PACKAGE)
                .and_then(|p: &Value| p.get(TOML_NAME))
                .and_then(Value::as_str)
        {
            out.push(pkg_name.to_owned());
            continue;
        }
        out.push(trimmed.to_owned());
    }
    out
}

/// Checks whether custom `cargo_args` already specify an explicit Cargo target-selection flag.
///
/// # Arguments
///
/// - `&[String]` - Extra `cargo llvm-cov` flags supplied by the caller.
///
/// # Returns
///
/// - `bool` - `true` when an explicit target selector is already present.
pub(crate) fn has_explicit_target_selector(cargo_args: &[String]) -> bool {
    cargo_args.iter().any(|arg: &String| {
        matches!(
            arg.as_str(),
            CARGO_FLAG_LIB
                | CARGO_FLAG_BINS
                | CARGO_FLAG_BIN
                | CARGO_FLAG_TEST_TARGET
                | CARGO_FLAG_TESTS
                | CARGO_FLAG_DOC
                | CARGO_FLAG_DOCTESTS
                | CARGO_FLAG_EXAMPLES
                | CARGO_FLAG_BENCHES
                | CARGO_FLAG_ALL_TARGETS
        )
    })
}

/// Extracts the value of a passthrough `--flag <VAL>` or `--flag=<VAL>` from `cargo_args`.
///
/// # Arguments
///
/// - `&[String]` - Extra `cargo llvm-cov` flags supplied by the caller.
/// - `&str` - Flag name to locate.
///
/// # Returns
///
/// - `Option<String>` - Extracted flag value if present.
pub(crate) fn extract_cargo_flag_value(cargo_args: &[String], flag: &str) -> Option<String> {
    let mut idx: usize = 0;
    while idx < cargo_args.len() {
        let arg: &str = cargo_args[idx].as_str();
        if arg == flag {
            return cargo_args.get(idx + 1).cloned();
        }
        if let Some(rest) = arg.strip_prefix(flag)
            && let Some(inline_val) = rest.strip_prefix('=')
        {
            return Some(inline_val.to_owned());
        }
        idx += 1;
    }
    None
}

/// Checks whether custom `cargo_args` already contain a specific flag (exact or `--flag=...`).
///
/// # Arguments
///
/// - `&[String]` - Extra `cargo llvm-cov` flags supplied by the caller.
/// - `&str` - Flag name to detect.
///
/// # Returns
///
/// - `bool` - `true` when `flag` is already present.
pub(crate) fn has_flag(cargo_args: &[String], flag: &str) -> bool {
    cargo_args.iter().any(|arg: &String| {
        arg == flag
            || arg
                .strip_prefix(flag)
                .is_some_and(|rest: &str| rest.starts_with('='))
    })
}

/// Applies unoptimized debuginfo profile overrides to ensure accurate instrumentation even when
/// a workspace manifest customizes `[profile.dev]` for speed or stripping.
///
/// # Arguments
///
/// - `&mut Command` - Target Cargo command.
pub(crate) fn apply_profile_overrides(cmd: &mut Command) {
    cmd.env(ENV_CARGO_INCREMENTAL, ENV_VAL_ZERO)
        .env(ENV_DEV_OPT_LEVEL, ENV_VAL_ZERO)
        .env(ENV_DEV_LTO, ENV_VAL_OFF)
        .env(ENV_DEV_DEBUG, ENV_VAL_TWO)
        .env(ENV_DEV_STRIP, ENV_VAL_NONE)
        .env(ENV_DEV_OVERFLOW_CHECKS, ENV_VAL_FALSE)
        .env(ENV_DEV_DEBUG_ASSERTIONS, ENV_VAL_TRUE)
        .env(ENV_TEST_OPT_LEVEL, ENV_VAL_ZERO)
        .env(ENV_TEST_LTO, ENV_VAL_OFF)
        .env(ENV_TEST_DEBUG, ENV_VAL_TWO)
        .env(ENV_TEST_STRIP, ENV_VAL_NONE)
        .env(ENV_TEST_OVERFLOW_CHECKS, ENV_VAL_FALSE)
        .env(ENV_TEST_DEBUG_ASSERTIONS, ENV_VAL_TRUE);
}

/// Returns whether any incremental coverage threshold is explicitly enabled.
///
/// # Arguments
///
/// - `&CoverageOptions` - Coverage options.
///
/// # Returns
///
/// - `bool` - `true` if at least one incremental metric gate is set.
pub(crate) fn has_incremental_gate(options: &CoverageOptions) -> bool {
    options.try_get_inc_line_threshold().is_some()
        || options.try_get_inc_branch_threshold().is_some()
        || options.try_get_inc_region_threshold().is_some()
        || options.try_get_inc_function_threshold().is_some()
}
