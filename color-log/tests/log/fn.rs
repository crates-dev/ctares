use super::*;

#[tokio::test]
async fn test() {
    let log: FileLogger = FileLogger::new("./logs", 1_024_000);
    let trace_str: String = String::from("custom trace message");
    log.trace(trace_str, |trace: String| {
        let write_data: String = format!("User trace func => {trace:#?}\n");
        write_data
    });
    let debug_str: String = String::from("custom debug message");
    log.debug(debug_str, |debug: String| {
        let write_data: String = format!("User debug func => {debug:#?}\n");
        write_data
    });
    let info_str: String = String::from("custom info message");
    log.info(info_str, |info: String| {
        let write_data: String = format!("User info func => {info:?}\n");
        write_data
    });
    let warn_str: String = String::from("custom warn message");
    log.warn(warn_str, |warn: String| {
        let write_data: String = format!("User warn func => {warn:#?}\n");
        write_data
    });
    let error_str: String = String::from("custom error message");
    log.error(error_str, |error: String| {
        let write_data: String = format!("User error func => {error:?}\n");
        write_data
    });
    let async_trace_str: String = String::from("custom async trace message");
    log.async_trace(async_trace_str, |trace: String| {
        let write_data: String = format!("User trace func => {trace:#?}\n");
        write_data
    })
    .await;
    let async_debug_str: String = String::from("custom async debug message");
    log.async_debug(async_debug_str, |debug: String| {
        let write_data: String = format!("User debug func => {debug:#?}\n");
        write_data
    })
    .await;
    let async_info_str: String = String::from("custom async info message");
    log.async_info(async_info_str, |info: String| {
        let write_data: String = format!("User info func => {info:?}\n");
        write_data
    })
    .await;
    let async_warn_str: String = String::from("custom async warn message");
    log.async_warn(async_warn_str, |warn: String| {
        let write_data: String = format!("User warn func => {warn:#?}\n");
        write_data
    })
    .await;
    let async_error_str: String = String::from("custom async error message");
    log.async_error(async_error_str, |error: String| {
        let write_data: String = format!("User error func => {error:?}\n");
        write_data
    })
    .await;
}

#[tokio::test]
async fn test_more_log_first() {
    let log: FileLogger = FileLogger::new("./logs", DISABLE_LOG_FILE_SIZE);
    log.trace("trace data => ", |trace: &str| {
        let write_data: String = format!("User trace func => {trace:#?}\n");
        write_data
    });
    log.debug("debug data => ", |debug: &str| {
        let write_data: String = format!("User debug func => {debug:#?}\n");
        write_data
    });
    log.info("info data => ", |info: &str| {
        let write_data: String = format!("User info func => {info:?}\n");
        write_data
    });
    log.warn("warn data => ", |warn: &str| {
        let write_data: String = format!("User warn func => {warn:#?}\n");
        write_data
    });
    log.error("error data => ", |error: &str| {
        let write_data: String = format!("User error func => {error:?}\n");
        write_data
    });
    log.async_trace("async trace data => ", |trace: &str| {
        let write_data: String = format!("User trace func => {trace:#?}\n");
        write_data
    })
    .await;
    log.async_debug("async debug data => ", |debug: &str| {
        let write_data: String = format!("User debug func => {debug:#?}\n");
        write_data
    })
    .await;
    log.async_info("async info data => ", |info: &str| {
        let write_data: String = format!("User info func => {info:?}\n");
        write_data
    })
    .await;
    log.async_warn("async warn data => ", |warn: &str| {
        let write_data: String = format!("User warn func => {warn:#?}\n");
        write_data
    })
    .await;
    log.async_error("async error data => ", |error: &str| {
        let write_data: String = format!("User error func => {error:?}\n");
        write_data
    })
    .await;
    log.trace("disabled", FileLogger::common_log)
        .debug("disabled", FileLogger::common_log)
        .info("disabled", FileLogger::common_log)
        .warn("disabled", FileLogger::common_log)
        .error("disabled", FileLogger::common_log);
    log.async_trace("disabled", FileLogger::common_log).await;
    log.async_debug("disabled", FileLogger::common_log).await;
    log.async_info("disabled", FileLogger::common_log).await;
    log.async_warn("disabled", FileLogger::common_log).await;
    log.async_error("disabled", FileLogger::common_log).await;
    let long_single: String = FileLogger::common_log("0123456789abcdef0123456789abcdef");
    assert!(long_single.ends_with("0123456789abcdef0123456789abcdef\n"));
    let long_multi: String =
        FileLogger::common_log("0123456789abcdef0123456789abcdef\nsecond_line_here");
    assert_eq!(long_multi.lines().count(), 2);
}

#[tokio::test]
async fn test_more_log_second() {
    for _ in 0..10 {
        let log: FileLogger = FileLogger::new("./logs", 512_000);
        log.trace("trace data!\n", FileLogger::common_log);
        log.async_trace("async trace data!\n", FileLogger::common_log)
            .await;
        log.debug("debug data!\n", FileLogger::common_log);
        log.async_debug("async debug data!\n", FileLogger::common_log)
            .await;
        log.info("info data!\n", FileLogger::common_log);
        log.async_info("async info data!\n", FileLogger::common_log)
            .await;
        log.warn("warn data!\n", FileLogger::common_log);
        log.async_warn("async warn data!\n", FileLogger::common_log)
            .await;
        log.error("error data!\n", FileLogger::common_log);
        log.async_error("async error data!\n", FileLogger::common_log)
            .await;
    }
}

#[tokio::test]
async fn test_set_log_level_dirs() {
    let mut log: FileLogger = FileLogger::new("./test_logs", 1_024_000);
    log.set_trace_dir("custom_trace")
        .set_debug_dir("custom_debug")
        .set_info_dir("custom_info")
        .set_warn_dir("custom_warn")
        .set_error_dir("custom_error");
    assert_eq!(log.get_trace_dir(), "custom_trace");
    assert_eq!(log.get_debug_dir(), "custom_debug");
    assert_eq!(log.get_info_dir(), "custom_info");
    assert_eq!(log.get_warn_dir(), "custom_warn");
    assert_eq!(log.get_error_dir(), "custom_error");
    log.trace("test trace message", FileLogger::common_log);
    log.debug("test debug message", FileLogger::common_log);
    log.info("test info message", FileLogger::common_log);
    log.warn("test warn message", FileLogger::common_log);
    log.error("test error message", FileLogger::common_log);
    log.async_trace("async test trace message", FileLogger::common_log)
        .await;
    log.async_debug("async test debug message", FileLogger::common_log)
        .await;
    log.async_info("async test info message", FileLogger::common_log)
        .await;
    log.async_warn("async test warn message", FileLogger::common_log)
        .await;
    log.async_error("async test error message", FileLogger::common_log)
        .await;
}

#[tokio::test]
async fn test_log_level_dir_constants() {
    let log: FileLogger = FileLogger::default();
    assert_eq!(log.get_trace_dir(), TRACE_DIR);
    assert_eq!(log.get_debug_dir(), DEBUG_DIR);
    assert_eq!(log.get_info_dir(), INFO_DIR);
    assert_eq!(log.get_warn_dir(), WARN_DIR);
    assert_eq!(log.get_error_dir(), ERROR_DIR);
}

#[tokio::test]
async fn test_log_level_dir_method_chaining() {
    let mut log: FileLogger = FileLogger::new("./logs", 512_000);
    let log_ref: &mut FileLogger = log
        .set_trace_dir("chain_trace")
        .set_debug_dir("chain_debug")
        .set_info_dir("chain_info")
        .set_warn_dir("chain_warn")
        .set_error_dir("chain_error");
    assert_eq!(log_ref.get_trace_dir(), "chain_trace");
    assert_eq!(log_ref.get_debug_dir(), "chain_debug");
    assert_eq!(log_ref.get_info_dir(), "chain_info");
    assert_eq!(log_ref.get_warn_dir(), "chain_warn");
    assert_eq!(log_ref.get_error_dir(), "chain_error");
}

#[tokio::test]
async fn test_log_level_dirs_with_special_characters() {
    let mut log: FileLogger = FileLogger::new("./logs/special", 1_024_000);
    log.set_trace_dir("trace-2024")
        .set_debug_dir("debug_test")
        .set_info_dir("info.logs")
        .set_warn_dir("warn/logs")
        .set_error_dir("error_logs");
    log.trace("special trace message", FileLogger::common_log);
    log.async_trace("async special trace message", FileLogger::common_log)
        .await;
    log.debug("special debug message", FileLogger::common_log);
    log.async_debug("async special debug message", FileLogger::common_log)
        .await;
    log.info("special info message", FileLogger::common_log);
    log.async_info("async special info message", FileLogger::common_log)
        .await;
    log.warn("special warn message", FileLogger::common_log);
    log.async_warn("async special warn message", FileLogger::common_log)
        .await;
    log.error("special error message", FileLogger::common_log);
    log.async_error("async special error message", FileLogger::common_log)
        .await;
}

#[tokio::test]
async fn test_log_level_dirs_edge_cases() {
    let mut log: FileLogger = FileLogger::new("./logs", 512_000);
    log.set_trace_dir("")
        .set_debug_dir("")
        .set_info_dir("")
        .set_warn_dir("")
        .set_error_dir("");
    assert_eq!(log.get_trace_dir(), "");
    assert_eq!(log.get_debug_dir(), "");
    assert_eq!(log.get_info_dir(), "");
    assert_eq!(log.get_warn_dir(), "");
    assert_eq!(log.get_error_dir(), "");
    log.trace("empty dir trace", FileLogger::common_log);
    log.debug("empty dir debug", FileLogger::common_log);
    log.info("empty dir info", FileLogger::common_log);
    log.warn("empty dir warn", FileLogger::common_log);
    log.error("empty dir error", FileLogger::common_log);
    log.set_trace_dir("valid_trace")
        .set_debug_dir("valid_debug")
        .set_info_dir("valid_info")
        .set_warn_dir("valid_warn")
        .set_error_dir("valid_error");
    let long_dir_name: String = "a".repeat(200);
    log.set_trace_dir(&long_dir_name);
    assert_eq!(log.get_trace_dir().as_str(), long_dir_name.as_str());
}

#[test]
fn test_common_log_formatting_and_rotation() {
    assert_eq!(FileLogger::common_log(""), "");
    let one_line: String = FileLogger::common_log("single");
    assert_eq!(one_line.len(), 27);
    assert!(one_line.ends_with(" single\n"));
    let multi: String = FileLogger::common_log("first\nsecond\nthird");
    let lines: Vec<&str> = multi.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].ends_with(" first"));
    assert!(lines[1].ends_with(" second"));
    assert!(lines[2].ends_with(" third"));
    assert_eq!(&lines[0][..19], &lines[1][..19]);
    assert_eq!(&lines[1][..19], &lines[2][..19]);
    let base_dir: PathBuf = temp_dir().join(format!("color_log_rot_test_{}", process::id()));
    let _: io::Result<()> = remove_dir_all(&base_dir);
    let base_str: String = base_dir.to_string_lossy().into_owned();
    let logger: FileLogger = FileLogger::new(&base_str, 16);
    logger.info(
        "first payload exceeding sixteen bytes",
        FileLogger::common_log,
    );
    logger.info("second payload triggers rotation", FileLogger::common_log);
    let info_dir: PathBuf = base_dir.join(INFO_DIR);
    let date_dir: PathBuf = read_dir(&info_dir).unwrap().next().unwrap().unwrap().path();
    let file_count: usize = read_dir(&date_dir).unwrap().count();
    assert_eq!(file_count, 2);
    let _: io::Result<()> = remove_dir_all(&base_dir);
}

#[test]
fn test_color_log_edge_paths_and_cache_eviction() {
    let cr_line: String = FileLogger::common_log("carriage\r");
    assert!(cr_line.ends_with(" carriage\n"));
    let handled: String = FileLogger::log_handler("handled_msg");
    assert!(handled.ends_with(" handled_msg\n"));
    let root: PathBuf = temp_dir().join(format!("color_log_cov_full_{}", process::id()));
    let _: io::Result<()> = remove_dir_all(&root);
    let root_str: String = root.to_string_lossy().into_owned();
    let probe: FileLogger = FileLogger::new(&root_str, 16);
    probe.info("seed_to_discover_utc_date_dir", FileLogger::common_log);
    let probe_info: PathBuf = root.join(INFO_DIR);
    let date_entry: PathBuf = read_dir(&probe_info)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let date_name: String = date_entry
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let mut slash_logger: FileLogger = FileLogger::new(&root_str, 8);
    slash_logger.set_info_dir("/slash_dir");
    slash_logger.info("exceeding eight bytes first", FileLogger::common_log);
    slash_logger.info("exceeding eight bytes second", FileLogger::common_log);
    let weird_dir: PathBuf = root.join("weird_scan").join(&date_name);
    create_dir_all(&weird_dir).unwrap();
    write(weird_dir.join("nodot"), b"x").unwrap();
    write(weird_dir.join(format!("{date_name}.5")), b"x").unwrap();
    write(weird_dir.join(format!("{date_name}.abc.log")), b"x").unwrap();
    write(
        weird_dir.join(format!("{date_name}.999999999999999999999999999999.log")),
        b"x",
    )
    .unwrap();
    write(weird_dir.join(format!("{date_name}..log")), b"x").unwrap();
    write(
        weird_dir.join(format!("{date_name}.10.log")),
        b"already_over_limit_bytes",
    )
    .unwrap();
    let mut weird_logger: FileLogger = FileLogger::new(&root_str, 8);
    weird_logger.set_info_dir("weird_scan");
    weird_logger.info("triggers_cold_rotate_to_11", FileLogger::common_log);
    let rotated_11_exists: bool = weird_dir.join(format!("{date_name}.11.log")).exists();
    let blocked_init_dir: PathBuf = root.join("blocked_init").join(&date_name);
    create_dir_all(blocked_init_dir.join(format!("{date_name}.1.log"))).unwrap();
    let mut blocked_init_logger: FileLogger = FileLogger::new(&root_str, 4096);
    blocked_init_logger.set_info_dir("blocked_init");
    blocked_init_logger.info("open_fails_eisdir", FileLogger::common_log);
    let fallback_ok_dir: PathBuf = root.join("rot_fallback_ok").join(&date_name);
    create_dir_all(&fallback_ok_dir).unwrap();
    let mut fallback_ok_logger: FileLogger = FileLogger::new(&root_str, 8);
    fallback_ok_logger.set_info_dir("rot_fallback_ok");
    fallback_ok_logger.info("first_exceeds_limit_bytes", FileLogger::common_log);
    create_dir_all(fallback_ok_dir.join(format!("{date_name}.2.log"))).unwrap();
    write(fallback_ok_dir.join(format!("{date_name}.3.log")), b"").unwrap();
    fallback_ok_logger.info("falls_back_to_3", FileLogger::common_log);
    let fallback_3_exists: bool = fallback_ok_dir.join(format!("{date_name}.3.log")).exists();
    let fallback_fail_dir: PathBuf = root.join("rot_fallback_fail").join(&date_name);
    create_dir_all(&fallback_fail_dir).unwrap();
    let mut fallback_fail_logger: FileLogger = FileLogger::new(&root_str, 65_536);
    fallback_fail_logger.set_info_dir("rot_fallback_fail");
    let big_first: String = "x".repeat(66_000);
    fallback_fail_logger.info(&big_first, FileLogger::common_log);
    create_dir_all(fallback_fail_dir.join(format!("{date_name}.2.log"))).unwrap();
    fallback_fail_logger.info("fallback_also_fails_evict", FileLogger::common_log);
    let mut evict_idx: usize = 0;
    while evict_idx < 66 {
        let mut evict_logger: FileLogger = FileLogger::new(&root_str, 1024);
        let dir_name: String = format!("evict_{evict_idx}");
        evict_logger.set_info_dir(&dir_name);
        evict_logger.info("ok", FileLogger::common_log);
        evict_idx += 1;
    }
    let _: io::Result<()> = remove_dir_all(&root);
    assert!(rotated_11_exists);
    assert!(fallback_3_exists);
}

#[test]
fn test_common_log_into_single_and_multiline_simd() {
    let mut out: String = String::from("stale-buffer-content");
    FileLogger::common_log_into("", &mut out);
    assert!(out.is_empty());
    let mut fresh_single: String = String::new();
    let fresh_res: String = thread::spawn(|| {
        let mut local_buf: String = String::new();
        FileLogger::common_log_into("plain single line", &mut local_buf);
        assert!(local_buf.ends_with("plain single line\n"));
        FileLogger::common_log_into("second", &mut local_buf);
        local_buf
    })
    .join()
    .unwrap();
    assert!(fresh_res.ends_with("second\n"));
    FileLogger::common_log_into("plain single line", &mut fresh_single);
    assert!(fresh_single.ends_with("plain single line\n"));
    FileLogger::common_log_into("second", &mut fresh_single);
    assert!(fresh_single.ends_with("second\n"));
    FileLogger::common_log_into("single line message\r", &mut out);
    assert!(out.ends_with("single line message\n"));
    assert_eq!(out.len(), 20 + "single line message".len() + 1);
    let long_multi: String = (0..12usize)
        .map(|i: usize| format!("line-{i:02}-payload-0123456789abcdef"))
        .collect::<Vec<String>>()
        .join("\n");
    let mut fresh_multi: String = String::new();
    FileLogger::common_log_into(&long_multi, &mut fresh_multi);
    assert_eq!(fresh_multi.lines().count(), 12);
    FileLogger::common_log_into(&long_multi, &mut fresh_multi);
    assert_eq!(fresh_multi.lines().count(), 12);
    let crlf_multi: &str = "alpha\r\n\nbeta\r\ngamma\r\n";
    FileLogger::common_log_into(crlf_multi, &mut out);
    assert_eq!(out.lines().count(), 4);
    assert!(out.contains("alpha\n"));
    assert!(out.contains("beta\n"));
    assert!(out.contains("gamma\n"));
    let dense_short_lines: String = "a\nb\n".repeat(40);
    let mut grow_buf: String = String::new();
    FileLogger::common_log_into(&dense_short_lines, &mut grow_buf);
    assert_eq!(grow_buf.lines().count(), 80);
    let gap_and_hi_nl: String = format!("h\n{}\n0123456789abcdef0123\ntail_end", "x".repeat(40));
    FileLogger::common_log_into(&gap_and_hi_nl, &mut grow_buf);
    assert_eq!(grow_buf.lines().count(), 4);
    assert!(grow_buf.ends_with("tail_end\n"));
    let long_first_nl: String = format!("{}\n{}", "p".repeat(36), "q".repeat(16));
    FileLogger::common_log_into(&long_first_nl, &mut grow_buf);
    assert_eq!(grow_buf.lines().count(), 2);
}

#[test]
fn test_common_log_into_100_lines_benchmark() {
    let payload: String = (0..100usize)
        .map(|i: usize| format!("request_id={i:04} status=200 latency_us=42 path=/api/v1/orders"))
        .collect::<Vec<String>>()
        .join("\n");
    let mut out: String = String::with_capacity(payload.len() + 3_000);
    let iters: usize = 5_000;
    let start: Instant = Instant::now();
    let mut bytes_total: usize = 0;
    let mut i: usize = 0;
    while i < iters {
        FileLogger::common_log_into(black_box(&payload), &mut out);
        bytes_total += out.len();
        i += 1;
    }
    let ns: f64 = start.elapsed().as_nanos() as f64 / iters as f64;
    assert!(bytes_total > 0);
    println!("[bench color-log] common_log_into_100_lines={ns:.2}ns/op");
}

#[test]
fn test_common_log_into_all_line_length_buckets_and_large_input() {
    let mut input: String = String::new();
    let lens: [usize; 14] = [0, 1, 2, 3, 4, 7, 8, 15, 16, 31, 32, 64, 65, 128];
    for &n in &lens {
        input.push_str(&"x".repeat(n));
        input.push('\n');
    }
    input.push_str(&"y".repeat(80));
    input.push_str("\r\n");
    let mut i: usize = 0;
    while i < 90 {
        input.push_str("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n");
        i += 1;
    }
    input.push_str("final_without_nl");
    let mut out: String = String::new();
    FileLogger::common_log_into(&input, &mut out);
    let out_lines: Vec<&str> = out.lines().collect();
    assert_eq!(out_lines.len(), lens.len() + 1 + 90 + 1);
    assert!(out_lines[0].len() == 20);
    assert!(out_lines[1].ends_with(" x"));
    assert!(out_lines[13].ends_with(&"x".repeat(128)));
    assert!(out_lines[14].ends_with(&"y".repeat(80)));
    assert!(out_lines[out_lines.len() - 1].ends_with(" final_without_nl"));
    let single_nl_input: String = (0..10usize)
        .map(|k: usize| format!("line_{k:02}_{}", "z".repeat(54)))
        .collect::<Vec<String>>()
        .join("\n");
    let mut tight_buf: String = String::with_capacity(single_nl_input.len() + 106);
    FileLogger::common_log_into(&single_nl_input, &mut tight_buf);
    assert_eq!(tight_buf.lines().count(), 10);
    let leading_nl_64: String = format!("\n{}", "a".repeat(70));
    FileLogger::common_log_into(&leading_nl_64, &mut tight_buf);
    assert_eq!(tight_buf.lines().count(), 2);
    let single_crlf_64: String = format!("{}\r\n{}", "a".repeat(30), "b".repeat(40));
    FileLogger::common_log_into(&single_crlf_64, &mut tight_buf);
    let crlf_lines: Vec<&str> = tight_buf.lines().collect();
    assert_eq!(crlf_lines.len(), 2);
    assert!(crlf_lines[0].ends_with(&"a".repeat(30)));
    assert!(!crlf_lines[0].ends_with('\r'));
}

#[test]
fn test_common_log_lines_into_and_benchmark() {
    let mut out: String = String::from("stale");
    FileLogger::common_log_lines_into(&[], &mut out);
    assert!(out.is_empty());
    let sample: [&str; 13] = [
        "",
        "a",
        "ab\r",
        "abcd",
        "0123456789",
        "0123456789abcdef",
        "0123456789abcdef0123456789abcdef0123456789",
        "0123456789abcdef0123456789abcdef01234567\r",
        "0123456789abcdef0123456789abcdef01234567\r",
        "0123456789abcdef0123456789abcdef0123456789",
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef_long",
        "odd_tail_0123456789abcdef0123456789abcdef",
    ];
    let mut fresh: String = String::new();
    FileLogger::common_log_lines_into(&sample, &mut fresh);
    let fresh_lines: Vec<&str> = fresh.lines().collect();
    assert_eq!(fresh_lines.len(), sample.len());
    assert_eq!(fresh_lines[0].len(), 20);
    assert!(fresh_lines[1].ends_with(" a"));
    assert!(fresh_lines[2].ends_with(" ab"));
    assert!(!fresh_lines[2].ends_with('\r'));
    assert!(fresh_lines[3].ends_with(" abcd"));
    assert!(fresh_lines[4].ends_with(" 0123456789"));
    assert!(fresh_lines[5].ends_with(" 0123456789abcdef"));
    assert!(!fresh_lines[7].ends_with('\r'));
    assert!(fresh_lines[11].ends_with("_long"));
    assert!(fresh_lines[12].ends_with("odd_tail_0123456789abcdef0123456789abcdef"));
    let owned_lines: Vec<String> = (0..100usize)
        .map(|i: usize| format!("request_id={i:04} status=200 latency_us=42 path=/api/v1/orders"))
        .collect();
    let line_refs: Vec<&str> = owned_lines.iter().map(String::as_str).collect();
    let mut reuse: String = String::with_capacity(10_000);
    let iters: usize = 5_000;
    let start: Instant = Instant::now();
    let mut total: usize = 0;
    let mut k: usize = 0;
    while k < iters {
        FileLogger::common_log_lines_into(black_box(&line_refs), &mut reuse);
        total += reuse.len();
        k += 1;
    }
    let ns: f64 = start.elapsed().as_nanos() as f64 / iters as f64;
    assert!(total > 0);
    assert_eq!(reuse.lines().count(), 100);
    println!("[bench color-log] common_log_lines_into_100={ns:.2}ns/op");
}

#[test]
fn test_file_logger_write_vectored_and_rotation() {
    let disabled: FileLogger = FileLogger::new("./logs", DISABLE_LOG_FILE_SIZE);
    let _: &FileLogger = disabled.write_vectored(disabled.get_info_dir(), &[b"ignored\n"]);
    let root: PathBuf = temp_dir().join(format!("color_log_vec_test_{}", process::id()));
    let _: io::Result<()> = remove_dir_all(&root);
    let root_str: String = root.to_string_lossy().into_owned();
    let logger: FileLogger = FileLogger::new(&root_str, 4096);
    let _: &FileLogger = logger.write_vectored(logger.get_info_dir(), &[]);
    let _: &FileLogger = logger.write_vectored(logger.get_info_dir(), &[b"", b""]);
    let chunks_small: [&[u8]; 3] = [b"alpha\n", b"", b"beta\n"];
    let _: &FileLogger = logger.write_vectored(logger.get_info_dir(), &chunks_small);
    let exact_64_chunks: Vec<&[u8]> = vec![b"x\n"; 64];
    let _: &FileLogger = logger.write_vectored(logger.get_info_dir(), &exact_64_chunks);
    let many_chunks: Vec<&[u8]> = vec![b"line\n"; 70];
    let _: &FileLogger = logger.write_vectored(logger.get_info_dir(), &many_chunks);
    let rot_logger: FileLogger = FileLogger::new(&root_str, 16);
    let mut rot_mut: FileLogger = rot_logger;
    rot_mut.set_info_dir("vec_rot");
    let _: &FileLogger = rot_mut.write_vectored(
        rot_mut.get_info_dir(),
        &[b"first_chunk_exceeding_16_bytes\n"],
    );
    let _: &FileLogger =
        rot_mut.write_vectored(rot_mut.get_info_dir(), &[b"second_chunk_rotated\n"]);
    let info_dir: PathBuf = root.join("vec_rot");
    let date_dir: PathBuf = read_dir(&info_dir).unwrap().next().unwrap().unwrap().path();
    let file_count: usize = read_dir(&date_dir).unwrap().count();
    assert_eq!(file_count, 2);
    let _: io::Result<()> = remove_dir_all(&root);
}

#[test]
fn test_common_log_lines_fixed_width_and_buffered_ring() {
    let mut out_fixed: String = String::new();
    let mut out_ref: String = String::new();
    FileLogger::common_log_lines_fixed_width_into(&[], &mut out_fixed);
    assert!(out_fixed.is_empty());
    let lines_owned: Vec<String> = (0..101usize)
        .map(|idx: usize| format!("GET /api/v1/items/{idx:04} status=200 ok=yes!"))
        .collect();
    let line_refs: Vec<&str> = lines_owned.iter().map(String::as_str).collect();
    assert_eq!(line_refs[0].len(), 41);
    FileLogger::common_log_lines_fixed_width_into(&line_refs, &mut out_fixed);
    FileLogger::common_log_lines_into(&line_refs, &mut out_ref);
    assert_eq!(out_fixed.len(), out_ref.len());
    assert_eq!(out_fixed.lines().count(), 101);
    FileLogger::common_log_lines_fixed_width_into(&line_refs, &mut out_fixed);
    assert_eq!(out_fixed.lines().count(), 101);
    let mixed_head: [&str; 5] = [
        line_refs[0],
        line_refs[1],
        line_refs[2],
        "short",
        line_refs[4],
    ];
    FileLogger::common_log_lines_fixed_width_into(&mixed_head, &mut out_fixed);
    assert_eq!(out_fixed.lines().count(), 5);
    let cr_in_quad: [&str; 4] = [
        line_refs[0],
        line_refs[1],
        line_refs[2],
        "GET /api/v1/items/0003 status=200 ok=yes\r",
    ];
    FileLogger::common_log_lines_fixed_width_into(&cr_in_quad, &mut out_fixed);
    assert_eq!(out_fixed.lines().count(), 4);
    let cr_quad_0: [&str; 4] = [
        "GET /api/v1/items/0000 status=200 ok=yes\r",
        line_refs[1],
        line_refs[2],
        line_refs[3],
    ];
    FileLogger::common_log_lines_fixed_width_into(&cr_quad_0, &mut out_fixed);
    assert_eq!(out_fixed.lines().count(), 4);
    let cr_quad_1: [&str; 4] = [
        line_refs[0],
        "GET /api/v1/items/0001 status=200 ok=yes\r",
        line_refs[2],
        line_refs[3],
    ];
    FileLogger::common_log_lines_fixed_width_into(&cr_quad_1, &mut out_fixed);
    assert_eq!(out_fixed.lines().count(), 4);
    let cr_quad_2: [&str; 4] = [
        line_refs[0],
        line_refs[1],
        "GET /api/v1/items/0002 status=200 ok=yes\r",
        line_refs[3],
    ];
    FileLogger::common_log_lines_fixed_width_into(&cr_quad_2, &mut out_fixed);
    assert_eq!(out_fixed.lines().count(), 4);
    let mixed_tail: [&str; 5] = [
        line_refs[0],
        line_refs[1],
        line_refs[2],
        line_refs[3],
        "tail",
    ];
    FileLogger::common_log_lines_fixed_width_into(&mixed_tail, &mut out_fixed);
    assert_eq!(out_fixed.lines().count(), 5);
    let cr_tail: [&str; 5] = [
        line_refs[0],
        line_refs[1],
        line_refs[2],
        line_refs[3],
        "GET /api/v1/items/0004 status=200 ok=yes\r",
    ];
    FileLogger::common_log_lines_fixed_width_into(&cr_tail, &mut out_fixed);
    assert_eq!(out_fixed.lines().count(), 5);
    let short_lines: [&str; 2] = ["short_a", "short_b"];
    FileLogger::common_log_lines_fixed_width_into(&short_lines, &mut out_fixed);
    assert_eq!(out_fixed.lines().count(), 2);
    let disabled: FileLogger = FileLogger::new("./logs", DISABLE_LOG_FILE_SIZE);
    let _: &FileLogger = disabled.write_buffered(disabled.get_info_dir(), b"skip\n");
    let _: &FileLogger = disabled.flush_buffered();
    let root: PathBuf = temp_dir().join(format!("color_log_ring_test_{}", process::id()));
    let _: io::Result<()> = remove_dir_all(&root);
    let root_str: String = root.to_string_lossy().into_owned();
    let logger: FileLogger = FileLogger::new(&root_str, 1_024_000);
    let _: &FileLogger = logger.write_buffered(logger.get_info_dir(), b"");
    let _: &FileLogger = logger.flush_buffered();
    let mut i: usize = 0;
    while i < 64 {
        let _: &FileLogger =
            logger.write_buffered(logger.get_info_dir(), b"buffered_record_line\n");
        i += 1;
    }
    let _: &FileLogger = logger.write_buffered(logger.get_warn_dir(), b"switched_dir\n");
    let overflow_chunk: Vec<u8> = vec![b'A'; 5000];
    let _: &FileLogger = logger.write_buffered(logger.get_warn_dir(), &overflow_chunk);
    let _: &FileLogger = logger.write_buffered(logger.get_warn_dir(), &overflow_chunk);
    let oversized_chunk: Vec<u8> = vec![b'B'; 9000];
    let _: &FileLogger = logger.write_buffered(logger.get_warn_dir(), &oversized_chunk);
    let _: &FileLogger = logger.write_buffered(logger.get_warn_dir(), &oversized_chunk);
    let _: &FileLogger = logger.write_buffered(logger.get_warn_dir(), b"pending_before_flush\n");
    let _: &FileLogger = logger.flush_buffered();
    let _: &FileLogger = logger.flush_buffered();
    let root_clone: String = root_str.clone();
    let handle: JoinHandle<()> = thread::spawn(move || {
        let thread_logger: FileLogger = FileLogger::new(&root_clone, 1_024_000);
        let _: &FileLogger =
            thread_logger.write_buffered(thread_logger.get_debug_dir(), b"drop_flush_record\n");
    });
    handle.join().unwrap();
    let debug_dir: PathBuf = root.join("debug");
    let date_dir: PathBuf = read_dir(&debug_dir)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let log_file: PathBuf = read_dir(&date_dir).unwrap().next().unwrap().unwrap().path();
    let content: String = read_to_string(log_file).unwrap();
    assert!(content.contains("drop_flush_record\n"));
    let _: io::Result<()> = remove_dir_all(&root);
}

#[test]
fn test_common_log_lines_fixed_width_44_to_59_bytes() {
    let mut out_fixed: String = String::new();
    let mut out_ref: String = String::new();
    let lines_52: Vec<String> = (0..101)
        .map(|i: usize| format!("GET /api/v1/orders/detail/{i:04} 200 OK 12ms req=abcde"))
        .collect();
    let refs_52: Vec<&str> = lines_52.iter().map(String::as_str).collect();
    assert_eq!(refs_52[0].len(), 52);
    FileLogger::common_log_lines_fixed_width_into(&refs_52, &mut out_fixed);
    FileLogger::common_log_lines_into(&refs_52, &mut out_ref);
    assert_eq!(out_fixed.len(), out_ref.len());
    assert_eq!(out_fixed.lines().count(), 101);
    for (a, b) in out_fixed.lines().zip(out_ref.lines()) {
        assert_eq!(&a[20..], &b[20..]);
    }
    FileLogger::common_log_lines_fixed_width_into(&refs_52, &mut out_fixed);
    assert_eq!(out_fixed.lines().count(), 101);
    let edge_44: [&str; 5] =
        ["a".repeat(44).as_str(); 5].map(|_: &str| "01234567890123456789012345678901234567890123");
    let edge_59: [&str; 5] = ["01234567890123456789012345678901234567890123456789012345678"; 5];
    for grp in [&edge_44[..], &edge_59[..]] {
        FileLogger::common_log_lines_fixed_width_into(grp, &mut out_fixed);
        FileLogger::common_log_lines_into(grp, &mut out_ref);
        assert_eq!(out_fixed.len(), out_ref.len());
        for (a, b) in out_fixed.lines().zip(out_ref.lines()) {
            assert_eq!(&a[20..], &b[20..]);
        }
    }
    let cr_44_q0: [&str; 4] = [
        "0123456789012345678901234567890123456789012\r",
        edge_44[1],
        edge_44[2],
        edge_44[3],
    ];
    let cr_44_q1: [&str; 4] = [
        edge_44[0],
        "0123456789012345678901234567890123456789012\r",
        edge_44[2],
        edge_44[3],
    ];
    let cr_44_q2: [&str; 4] = [
        edge_44[0],
        edge_44[1],
        "0123456789012345678901234567890123456789012\r",
        edge_44[3],
    ];
    let cr_44_q3: [&str; 4] = [
        edge_44[0],
        edge_44[1],
        edge_44[2],
        "0123456789012345678901234567890123456789012\r",
    ];
    let mix_44_q: [&str; 4] = [edge_44[0], edge_44[1], "short", edge_44[3]];
    let mix_44_tail: [&str; 5] = [edge_44[0], edge_44[1], edge_44[2], edge_44[3], "short"];
    let cr_44_tail: [&str; 5] = [
        edge_44[0],
        edge_44[1],
        edge_44[2],
        edge_44[3],
        "0123456789012345678901234567890123456789012\r",
    ];
    for grp in [
        &cr_44_q0[..],
        &cr_44_q1[..],
        &cr_44_q2[..],
        &cr_44_q3[..],
        &mix_44_q[..],
        &mix_44_tail[..],
        &cr_44_tail[..],
    ] {
        FileLogger::common_log_lines_fixed_width_into(grp, &mut out_fixed);
        assert_eq!(out_fixed.lines().count(), grp.len());
    }
    let edge_24: [&str; 5] = ["INFO  req=000001 ok done"; 5];
    FileLogger::common_log_lines_fixed_width_into(&edge_24, &mut out_fixed);
    FileLogger::common_log_lines_into(&edge_24, &mut out_ref);
    assert_eq!(out_fixed.len(), out_ref.len());
    for (a, b) in out_fixed.lines().zip(out_ref.lines()) {
        assert_eq!(&a[20..], &b[20..]);
    }
    let mut small_cap: String = String::new();
    FileLogger::common_log_lines_fixed_width_into(&edge_24, &mut small_cap);
    assert_eq!(small_cap.lines().count(), 5);
    let cr_24_q0: [&str; 4] = [
        "INFO  req=000001 ok don\r",
        edge_24[1],
        edge_24[2],
        edge_24[3],
    ];
    let cr_24_q1: [&str; 4] = [
        edge_24[0],
        "INFO  req=000001 ok don\r",
        edge_24[2],
        edge_24[3],
    ];
    let cr_24_q2: [&str; 4] = [
        edge_24[0],
        edge_24[1],
        "INFO  req=000001 ok don\r",
        edge_24[3],
    ];
    let cr_24_q3: [&str; 4] = [
        edge_24[0],
        edge_24[1],
        edge_24[2],
        "INFO  req=000001 ok don\r",
    ];
    let mix_24_q: [&str; 4] = [edge_24[0], edge_24[1], "short", edge_24[3]];
    let mix_24_tail: [&str; 5] = [edge_24[0], edge_24[1], edge_24[2], edge_24[3], "short"];
    let cr_24_tail: [&str; 5] = [
        edge_24[0],
        edge_24[1],
        edge_24[2],
        edge_24[3],
        "INFO  req=000001 ok don\r",
    ];
    for grp in [
        &cr_24_q0[..],
        &cr_24_q1[..],
        &cr_24_q2[..],
        &cr_24_q3[..],
        &mix_24_q[..],
        &mix_24_tail[..],
        &cr_24_tail[..],
    ] {
        FileLogger::common_log_lines_fixed_width_into(grp, &mut out_fixed);
        assert_eq!(out_fixed.lines().count(), grp.len());
    }
    let cr_pairs_24: [&str; 4] = [
        "INFO  req=000001 ok don\r",
        edge_24[0],
        edge_24[0],
        "INFO  req=000001 ok don\r",
    ];
    FileLogger::common_log_lines_into(&cr_pairs_24, &mut out_ref);
    assert_eq!(out_ref.lines().count(), 4);
    let cr_pairs_44: [&str; 4] = [
        "0123456789012345678901234567890123456789012\r",
        edge_44[0],
        edge_44[0],
        "0123456789012345678901234567890123456789012\r",
    ];
    FileLogger::common_log_lines_into(&cr_pairs_44, &mut out_ref);
    assert_eq!(out_ref.lines().count(), 4);
    let mut mixed_in: String = String::new();
    for i in 0..8usize {
        mixed_in.push_str(&format!("short line {i:02} ok!\n"));
        mixed_in.push_str(&format!("medium line length 35 bytes #{i:02} ok\n"));
        mixed_in.push_str(&format!(
            "longer line hitting 52 bytes bucket for test idx={i:02}!!\n"
        ));
    }
    FileLogger::common_log_into(mixed_in.as_str(), &mut out_ref);
    assert_eq!(out_ref.lines().count(), 24);
}

#[test]
fn test_common_log_lines_fixed_width_60_to_91_bytes_r66() {
    let mut out_fixed: String = String::new();
    let mut out_ref: String = String::new();
    for width in [60usize, 68, 75, 76, 84, 91] {
        let lines: Vec<String> = (0..17usize)
            .map(|i: usize| {
                let prefix: String = format!("INFO idx={i:02} ");
                format!("{prefix}{}", "x".repeat(width - prefix.len()))
            })
            .collect();
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        assert_eq!(refs[0].len(), width);
        FileLogger::common_log_lines_fixed_width_into(&refs, &mut out_fixed);
        FileLogger::common_log_lines_into(&refs, &mut out_ref);
        assert_eq!(out_fixed.len(), out_ref.len());
        assert_eq!(out_fixed.lines().count(), 17);
        for (a, b) in out_fixed.lines().zip(out_ref.lines()) {
            assert_eq!(&a[20..], &b[20..]);
        }
        let mut fresh: String = String::new();
        FileLogger::common_log_lines_fixed_width_into(&refs, &mut fresh);
        assert_eq!(fresh.lines().count(), 17);
        let cr_line: String = format!("{}\r", "y".repeat(width - 1));
        let cr_q0: [&str; 4] = [&cr_line, refs[1], refs[2], refs[3]];
        let cr_q1: [&str; 4] = [refs[0], &cr_line, refs[2], refs[3]];
        let cr_q2: [&str; 4] = [refs[0], refs[1], &cr_line, refs[3]];
        let cr_q3: [&str; 4] = [refs[0], refs[1], refs[2], &cr_line];
        let mix_q: [&str; 4] = [refs[0], refs[1], "short", refs[3]];
        let mix_t: [&str; 5] = [refs[0], refs[1], refs[2], refs[3], "short"];
        let cr_t: [&str; 5] = [refs[0], refs[1], refs[2], refs[3], &cr_line];
        for grp in [
            &cr_q0[..],
            &cr_q1[..],
            &cr_q2[..],
            &cr_q3[..],
            &mix_q[..],
            &mix_t[..],
            &cr_t[..],
        ] {
            FileLogger::common_log_lines_fixed_width_into(grp, &mut out_fixed);
            assert_eq!(out_fixed.lines().count(), grp.len());
        }
        let cr_pairs: [&str; 4] = [&cr_line, refs[0], refs[0], &cr_line];
        FileLogger::common_log_lines_into(&cr_pairs, &mut out_ref);
        assert_eq!(out_ref.lines().count(), 4);
    }
}

#[test]
fn test_common_log_into_64_to_91b_fast_and_fallbacks_r73() {
    let mut out: String = String::new();
    let line72: String = "a".repeat(72);
    let line84: String = "b".repeat(84);
    let mut doc72: String = String::new();
    let mut doc84: String = String::new();
    for _ in 0usize..16 {
        doc72.push_str(&line72);
        doc72.push('\n');
        doc84.push_str(&line84);
        doc84.push('\n');
    }
    FileLogger::common_log_into(&doc72, &mut out);
    assert_eq!(out.lines().count(), 16);
    for line in out.lines() {
        assert_eq!(&line[20..], line72.as_str());
    }
    FileLogger::common_log_into(&doc84, &mut out);
    assert_eq!(out.lines().count(), 16);
    for line in out.lines() {
        assert_eq!(&line[20..], line84.as_str());
    }
    let crlf72: String = format!("{}\r\n{}\r\n{}\r\n", line72, line72, line72);
    FileLogger::common_log_into(&crlf72, &mut out);
    assert_eq!(out.lines().count(), 3);
    for line in out.lines() {
        assert_eq!(&line[20..], line72.as_str());
    }
    let double_nl: String = format!("{}\n\n{}\n{}", line72, line72, "z".repeat(120));
    FileLogger::common_log_into(&double_nl, &mut out);
    assert_eq!(out.lines().count(), 4);
    let mut tight: String = String::with_capacity(doc72.len() + 140);
    FileLogger::common_log_into(&doc72, &mut tight);
    assert_eq!(tight.lines().count(), 16);
    let over91: String = format!("{}\n{}\n", "q".repeat(100), "r".repeat(100));
    FileLogger::common_log_into(&over91, &mut out);
    assert_eq!(out.lines().count(), 2);
}

#[test]
fn test_common_log_wide_lines_92_to_192b_pairs_and_fixed_r81() {
    let mut out: String = String::new();
    for &width in &[92usize, 112, 123, 128, 143, 192] {
        let base: String = "x".repeat(width);
        let even_lines: Vec<&str> = vec![base.as_str(); 8];
        FileLogger::common_log_lines_fixed_width_into(&even_lines, &mut out);
        assert_eq!(out.lines().count(), 8);
        for line in out.lines() {
            assert_eq!(&line[20..], base.as_str());
        }
        let odd_lines: Vec<&str> = vec![base.as_str(); 5];
        let mut fresh: String = String::new();
        FileLogger::common_log_lines_fixed_width_into(&odd_lines, &mut fresh);
        assert_eq!(fresh.lines().count(), 5);
        for line in fresh.lines() {
            assert_eq!(&line[20..], base.as_str());
        }
        let cr_line: String = format!("{}\r", "y".repeat(width - 1));
        let short_line: String = "z".repeat(width - 10);
        let pair_p0_cr: Vec<&str> = vec![
            base.as_str(),
            base.as_str(),
            cr_line.as_str(),
            base.as_str(),
        ];
        FileLogger::common_log_lines_fixed_width_into(&pair_p0_cr, &mut out);
        assert_eq!(out.lines().count(), 4);
        let pair_p1_cr: Vec<&str> = vec![
            base.as_str(),
            base.as_str(),
            base.as_str(),
            cr_line.as_str(),
        ];
        FileLogger::common_log_lines_fixed_width_into(&pair_p1_cr, &mut out);
        assert_eq!(out.lines().count(), 4);
        let pair_s0_short: Vec<&str> = vec![
            base.as_str(),
            base.as_str(),
            short_line.as_str(),
            base.as_str(),
        ];
        FileLogger::common_log_lines_fixed_width_into(&pair_s0_short, &mut out);
        assert_eq!(out.lines().count(), 4);
        let pair_s1_short: Vec<&str> = vec![
            base.as_str(),
            base.as_str(),
            base.as_str(),
            short_line.as_str(),
        ];
        FileLogger::common_log_lines_fixed_width_into(&pair_s1_short, &mut out);
        assert_eq!(out.lines().count(), 4);
        let tail_cr: Vec<&str> = vec![base.as_str(), base.as_str(), cr_line.as_str()];
        FileLogger::common_log_lines_fixed_width_into(&tail_cr, &mut out);
        assert_eq!(out.lines().count(), 3);
        let tail_short: Vec<&str> = vec![base.as_str(), base.as_str(), short_line.as_str()];
        FileLogger::common_log_lines_fixed_width_into(&tail_short, &mut out);
        assert_eq!(out.lines().count(), 3);
        FileLogger::common_log_lines_into(&even_lines, &mut out);
        assert_eq!(out.lines().count(), 8);
        FileLogger::common_log_lines_into(&pair_p0_cr, &mut out);
        assert_eq!(out.lines().count(), 4);
        FileLogger::common_log_lines_into(&pair_p1_cr, &mut out);
        assert_eq!(out.lines().count(), 4);
        FileLogger::common_log_lines_into(&pair_s0_short, &mut out);
        assert_eq!(out.lines().count(), 4);
    }
}

#[test]
fn test_short_fixed_width_and_single_line_fused_neon_r87() {
    for len in [16usize, 24, 28, 31, 32, 40, 44, 47, 48, 56, 60, 63, 68, 96] {
        let line: String = "x".repeat(len);
        let mut fresh: String = String::new();
        FileLogger::common_log_into(line.as_str(), &mut fresh);
        assert_eq!(fresh.len(), len + 21);
        assert!(fresh.ends_with('\n'));
        let mut reused: String = String::with_capacity(256);
        FileLogger::common_log_into(line.as_str(), &mut reused);
        assert_eq!(reused.len(), len + 21);
        let mut cr_line: String = "y".repeat(len - 1);
        cr_line.push('\r');
        FileLogger::common_log_into(cr_line.as_str(), &mut reused);
        assert_eq!(reused.len(), (len - 1) + 21);
        let mut nl_line: String = "z".repeat(len - 1);
        nl_line.push('\n');
        FileLogger::common_log_into(nl_line.as_str(), &mut reused);
        assert_eq!(reused.len(), (len - 1) + 21);
    }
    let mut mixed_out: String = String::new();
    let mixed: Vec<String> = vec![
        String::new(),
        String::from("ab"),
        String::from("abcd"),
        String::from("abcdefghij"),
        String::from("abc\r"),
        "a".repeat(20),
        "b".repeat(36),
        "c".repeat(52),
        "d".repeat(68),
        "e".repeat(84),
        "f".repeat(104),
    ];
    let mixed_refs: Vec<&str> = mixed.iter().map(|s: &String| s.as_str()).collect();
    FileLogger::common_log_lines_into(&mixed_refs, &mut mixed_out);
    assert_eq!(mixed_out.lines().count(), mixed_refs.len());
    for width in [8usize, 10, 12, 15] {
        let base: String = "k".repeat(width);
        let short_line: String = "s".repeat(width - 1);
        let mut cr_line: String = "r".repeat(width - 1);
        cr_line.push('\r');
        let five: Vec<&str> = vec![
            base.as_str(),
            base.as_str(),
            base.as_str(),
            base.as_str(),
            base.as_str(),
        ];
        let mut fresh: String = String::new();
        FileLogger::common_log_lines_fixed_width_into(&five, &mut fresh);
        assert_eq!(fresh.len(), 5 * (width + 21));
        let mut reused: String = String::with_capacity(512);
        FileLogger::common_log_lines_fixed_width_into(&five, &mut reused);
        assert_eq!(reused.len(), 5 * (width + 21));
        for bad_idx in 0..4usize {
            let mut bad_len: Vec<&str> = vec![base.as_str(); 4];
            bad_len[bad_idx] = short_line.as_str();
            FileLogger::common_log_lines_fixed_width_into(&bad_len, &mut reused);
            assert_eq!(reused.lines().count(), 4);
            let mut bad_cr: Vec<&str> = vec![base.as_str(); 4];
            bad_cr[bad_idx] = cr_line.as_str();
            FileLogger::common_log_lines_fixed_width_into(&bad_cr, &mut reused);
            assert_eq!(reused.lines().count(), 4);
        }
        let tail_bad_len: Vec<&str> = vec![base.as_str(), short_line.as_str()];
        FileLogger::common_log_lines_fixed_width_into(&tail_bad_len, &mut reused);
        assert_eq!(reused.lines().count(), 2);
        let tail_bad_cr: Vec<&str> = vec![base.as_str(), cr_line.as_str()];
        FileLogger::common_log_lines_fixed_width_into(&tail_bad_cr, &mut reused);
        assert_eq!(reused.lines().count(), 2);
    }
}

#[test]
fn test_common_log_lines_fixed_width_1_to_7_bytes_r93() {
    for width in 1..=7usize {
        let base: String = "k".repeat(width);
        let alt_len: String = "x".repeat(width + 1);
        let mut cr_line: String = "r".repeat(width - 1);
        cr_line.push('\r');
        let five: Vec<&str> = vec![base.as_str(); 5];
        let mut fresh: String = String::new();
        FileLogger::common_log_lines_fixed_width_into(&five, &mut fresh);
        let mut expected: String = String::new();
        FileLogger::common_log_lines_into(&five, &mut expected);
        assert_eq!(fresh.len(), expected.len());
        assert_eq!(fresh.lines().count(), 5);
        let mut reused: String = String::with_capacity(512);
        FileLogger::common_log_lines_fixed_width_into(&five, &mut reused);
        assert_eq!(reused.len(), expected.len());
        for bad_idx in 0..4usize {
            let mut bad_len: Vec<&str> = vec![base.as_str(); 4];
            bad_len[bad_idx] = alt_len.as_str();
            FileLogger::common_log_lines_fixed_width_into(&bad_len, &mut reused);
            assert_eq!(reused.lines().count(), 4);
            let mut bad_cr: Vec<&str> = vec![base.as_str(); 4];
            bad_cr[bad_idx] = cr_line.as_str();
            FileLogger::common_log_lines_fixed_width_into(&bad_cr, &mut reused);
            assert_eq!(reused.lines().count(), 4);
        }
        let tail_bad_len: Vec<&str> = vec![base.as_str(), alt_len.as_str()];
        FileLogger::common_log_lines_fixed_width_into(&tail_bad_len, &mut reused);
        assert_eq!(reused.lines().count(), 2);
        let tail_bad_cr: Vec<&str> = vec![base.as_str(), cr_line.as_str()];
        FileLogger::common_log_lines_fixed_width_into(&tail_bad_cr, &mut reused);
        assert_eq!(reused.lines().count(), 2);
    }
    let empty_lines: [&str; 2] = ["", ""];
    let mut empty_out: String = String::new();
    FileLogger::common_log_lines_fixed_width_into(&empty_lines, &mut empty_out);
    assert_eq!(empty_out.lines().count(), 2);
}

#[test]
fn test_common_log_str_short_and_long_multiline_r99() {
    let short_multi: String = FileLogger::common_log("alpha\nbeta\ngamma");
    assert_eq!(short_multi.lines().count(), 3);
    assert!(short_multi.contains("alpha\n"));
    assert!(short_multi.contains("gamma\n"));
    let long_input: String = format!("{}\nsecond line\nthird line", "x".repeat(80));
    let long_multi: String = FileLogger::common_log(&long_input);
    assert_eq!(long_multi.lines().count(), 3);
    assert!(long_multi.contains("second line\n"));
}
