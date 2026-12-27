use super::*;

#[tokio::test]
async fn handle() {
    let chunk_strategy: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        "./uploads",
        "abcdefg",
        "test.txt",
        1,
        |file_id: &str, chunk_index: usize| format!("{file_id}.{chunk_index}"),
    )
    .unwrap();
    chunk_strategy.save_chunk(b"test", 0).await.unwrap();
    chunk_strategy.merge_chunks().await.unwrap();
}

#[tokio::test]
async fn test_out_of_order_duplicate_and_incomplete_merge() {
    let base_dir: PathBuf = temp_dir().join(format!("chunkify_reg_test_{}", process::id()));
    let _: io::Result<()> = remove_dir_all(&base_dir);
    let base_str: String = base_dir.to_string_lossy().into_owned();
    let strategy: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "doc_01",
        "combined.bin",
        4,
        |file_id: &str, chunk_index: usize| format!("{file_id}.{chunk_index}"),
    )
    .unwrap();
    strategy.save_chunk(b"CCCC", 2).await.unwrap();
    strategy.save_chunk(b"AAAA", 0).await.unwrap();
    strategy.save_chunk(b"DDDD", 3).await.unwrap();
    strategy.save_chunk(b"CCCC", 2).await.unwrap();
    let incomplete: Result<(), ChunkStrategyError> = strategy.merge_chunks().await;
    assert!(matches!(incomplete, Err(ChunkStrategyError::Merge)));
    let err_text: String = format!("{}", incomplete.unwrap_err());
    assert_eq!(err_text, "Failed to complete the file merge operation");
    strategy.save_chunk(b"BBBB", 1).await.unwrap();
    strategy.merge_chunks().await.unwrap();
    let merged: Vec<u8> = read(base_dir.join("combined.bin")).unwrap();
    assert_eq!(merged, b"AAAABBBBCCCCDDDD");
    let _: io::Result<()> = remove_dir_all(&base_dir);
}

#[tokio::test]
async fn test_chunkify_errors_display_and_overflow_bitmap() {
    let errors: [ChunkStrategyError; 15] = [
        ChunkStrategyError::MissingFileId,
        ChunkStrategyError::InvalidChunkIndex,
        ChunkStrategyError::MissingChunkIndex,
        ChunkStrategyError::InvalidTotalChunks,
        ChunkStrategyError::MissingTotalChunks,
        ChunkStrategyError::MissingFileName,
        ChunkStrategyError::EmptyChunkData,
        ChunkStrategyError::CreateDirectory(String::from("d")),
        ChunkStrategyError::CreateChunkFile(String::from("c")),
        ChunkStrategyError::WriteChunk(String::from("w")),
        ChunkStrategyError::CreateOutputFile(String::from("o")),
        ChunkStrategyError::ReadChunk(String::from("r")),
        ChunkStrategyError::WriteOutput(String::from("wo")),
        ChunkStrategyError::Merge,
        ChunkStrategyError::IndexOutOfBounds(5, 3),
    ];
    for err in errors {
        let text: String = format!("{err}");
        assert!(!text.is_empty());
        let bytes: Vec<u8> = Vec::from(err);
        assert_eq!(bytes, text.into_bytes());
    }
    let oob_new: Result<ChunkStrategy<'_>, ChunkStrategyError> = ChunkStrategy::new(
        2,
        "./uploads",
        "oob_new",
        "out.bin",
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    );
    assert!(matches!(
        oob_new,
        Err(ChunkStrategyError::IndexOutOfBounds(2, 2))
    ));
    let base: PathBuf = temp_dir().join(format!("chunkify_cov_a_{}", process::id()));
    let _: io::Result<()> = remove_dir_all(&base);
    let base_str: String = base.to_string_lossy().into_owned();
    let s66: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "many66",
        "many66.bin",
        66,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    let oob_save: Result<(), ChunkStrategyError> = s66.save_chunk(b"x", 66).await;
    assert!(matches!(
        oob_save,
        Err(ChunkStrategyError::IndexOutOfBounds(66, 66))
    ));
    let mut i: usize = 0;
    while i < 66 {
        s66.save_chunk(b"ab", i).await.unwrap();
        i += 1;
    }
    s66.save_chunk(b"ab", 65).await.unwrap();
    s66.merge_chunks().await.unwrap();
    let merged66: Vec<u8> = read(base.join("many66.bin")).unwrap();
    let reuse_a: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "reuse_id",
        "reuse.bin",
        3,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    reuse_a.save_chunk(b"aa", 0).await.unwrap();
    let reuse_mismatch: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "reuse_id",
        "reuse.bin",
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    let mismatch_err: Result<(), ChunkStrategyError> = reuse_mismatch.merge_chunks().await;
    let reuse_b: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "reuse_id",
        "reuse.bin",
        70,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    reuse_b.save_chunk(b"bb", 0).await.unwrap();
    let reuse_c: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "reuse_id",
        "reuse.bin",
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    reuse_c.save_chunk(b"cc", 0).await.unwrap();
    reuse_c.save_chunk(b"dd", 1).await.unwrap();
    reuse_c.merge_chunks().await.unwrap();
    let merged_reuse: Vec<u8> = read(base.join("reuse.bin")).unwrap();
    let _: io::Result<()> = remove_dir_all(&base);
    assert_eq!(merged66.len(), 132);
    assert!(matches!(mismatch_err, Err(ChunkStrategyError::Merge)));
    assert_eq!(merged_reuse, b"ccdd");
}

#[tokio::test]
async fn test_chunkify_cache_pool_streaming_and_io_errors() {
    let base: PathBuf = temp_dir().join(format!("chunkify_cov_b_{}", process::id()));
    let _: io::Result<()> = remove_dir_all(&base);
    let base_str: String = base.to_string_lossy().into_owned();
    let pool_64k: Vec<u8> = vec![1u8; 64 * 1024];
    let s_64k: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "pool64",
        "pool64.bin",
        1,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_64k.save_chunk(&pool_64k, 0).await.unwrap();
    s_64k.merge_chunks().await.unwrap();
    let pool_128k: Vec<u8> = vec![2u8; 128 * 1024];
    let s_128k: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "pool128",
        "pool128.bin",
        1,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_128k.save_chunk(&pool_128k, 0).await.unwrap();
    s_128k.merge_chunks().await.unwrap();
    let pool_16k: Vec<u8> = vec![3u8; 16 * 1024];
    let s_16k: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "pool16",
        "pool16.bin",
        1,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    let s_128k_overlap: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "pool128ov",
        "pool128ov.bin",
        1,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_16k.save_chunk(&pool_16k, 0).await.unwrap();
    s_128k_overlap.save_chunk(&pool_128k, 0).await.unwrap();
    s_128k_overlap.merge_chunks().await.unwrap();
    s_16k.merge_chunks().await.unwrap();
    let big_768k: Vec<u8> = vec![4u8; 768 * 1024];
    let s_over_pool: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "overpool",
        "overpool.bin",
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_over_pool.save_chunk(&big_768k, 0).await.unwrap();
    s_over_pool.save_chunk(&big_768k, 1).await.unwrap();
    s_over_pool.merge_chunks().await.unwrap();
    let over_cache: Vec<u8> = vec![5u8; 64 * 1024 * 1024 + 1];
    let s_over_cache: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "overcache",
        "overcache.bin",
        1,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_over_cache.save_chunk(&over_cache, 0).await.unwrap();
    s_over_cache.merge_chunks().await.unwrap();
    let exact_32k: Vec<u8> = vec![6u8; 32 * 1024];
    let s_exact64k: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "exact64k",
        "exact64k.bin",
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_exact64k.save_chunk(&exact_32k, 1).await.unwrap();
    s_exact64k.save_chunk(&exact_32k, 0).await.unwrap();
    s_exact64k.merge_chunks().await.unwrap();
    let nested_dir: PathBuf = base.join("nested_root");
    let nested_str: String = nested_dir.to_string_lossy().into_owned();
    let s_nested: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &nested_str,
        "nest",
        "nest.bin",
        1,
        |id: &str, idx: usize| format!("sub/{id}.{idx}"),
    )
    .unwrap();
    s_nested.save_chunk(b"hi", 0).await.unwrap();
    s_nested.merge_chunks().await.unwrap();
    let ro_nested_dir: PathBuf = base.join("ro_nested_dir");
    create_dir_all(&ro_nested_dir).unwrap();
    set_permissions(&ro_nested_dir, Permissions::from_mode(0o555)).unwrap();
    let ro_nested_str: String = ro_nested_dir.to_string_lossy().into_owned();
    let s_nested_err: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &ro_nested_str,
        "nesterr",
        "nesterr.bin",
        1,
        |id: &str, idx: usize| format!("missing_nested/{id}.{idx}"),
    )
    .unwrap();
    let r_nested_err: Result<(), ChunkStrategyError> = s_nested_err.save_chunk(b"x", 0).await;
    set_permissions(&ro_nested_dir, Permissions::from_mode(0o755)).unwrap();
    let empty_rel_dir: PathBuf = base.join("empty_rel_new");
    let empty_rel_str: String = empty_rel_dir.to_string_lossy().into_owned();
    let s_empty_rel: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &empty_rel_str,
        "erel",
        "out.bin",
        1,
        |_: &str, _: usize| String::new(),
    )
    .unwrap();
    let r_empty_rel_1: Result<(), ChunkStrategyError> = s_empty_rel.save_chunk(b"x", 0).await;
    let r_empty_rel_2: Result<(), ChunkStrategyError> = s_empty_rel.save_chunk(b"x", 0).await;
    let dot_rel_dir: PathBuf = base.join("dot_rel_new");
    let dot_rel_str: String = dot_rel_dir.to_string_lossy().into_owned();
    let s_dot_rel: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &dot_rel_str,
        "drel",
        "out.bin",
        1,
        |_: &str, _: usize| String::from("."),
    )
    .unwrap();
    let r_dot_rel: Result<(), ChunkStrategyError> = s_dot_rel.save_chunk(b"x", 0).await;
    let ro_dir: PathBuf = base.join("ro_dir");
    create_dir_all(&ro_dir).unwrap();
    set_permissions(&ro_dir, Permissions::from_mode(0o555)).unwrap();
    let ro_child_str: String = ro_dir.join("missing_sub").to_string_lossy().into_owned();
    let s_ro: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &ro_child_str,
        "ro",
        "ro.bin",
        1,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    let r_ro: Result<(), ChunkStrategyError> = s_ro.save_chunk(b"x", 0).await;
    set_permissions(&ro_dir, Permissions::from_mode(0o755)).unwrap();
    let unwritable_name: &str = if Path::new("/dev/full").exists() {
        "full"
    } else {
        "urandom"
    };
    let unwritable_abs: String = format!("/dev/{unwritable_name}");
    let s_write_err: ChunkStrategy<'_> =
        ChunkStrategy::new(0, "/dev", "werr", "out.bin", 1, move |_: &str, _: usize| {
            unwritable_name.to_owned()
        })
        .unwrap();
    let r_write_err: Result<(), ChunkStrategyError> = s_write_err.save_chunk(b"x", 0).await;
    let s_rm_loop_err: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "rmloop",
        "rmloop.bin",
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_rm_loop_err.save_chunk(b"a", 0).await.unwrap();
    s_rm_loop_err.save_chunk(b"b", 1).await.unwrap();
    remove_file(base.join("rmloop.1")).unwrap();
    let r_rm_loop_err: Result<(), ChunkStrategyError> = s_rm_loop_err.merge_chunks().await;
    let s_ren_notfound: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "rennf",
        "rennf.bin",
        1,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_ren_notfound.save_chunk(b"a", 0).await.unwrap();
    remove_file(base.join("rennf.0")).unwrap();
    let r_ren_notfound: Result<(), ChunkStrategyError> = s_ren_notfound.merge_chunks().await;
    let s_ren_dir_err: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "rendir",
        "rendir_out",
        1,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_ren_dir_err.save_chunk(b"a", 0).await.unwrap();
    create_dir_all(base.join("rendir_out")).unwrap();
    let r_ren_dir_err: Result<(), ChunkStrategyError> = s_ren_dir_err.merge_chunks().await;
    let s_exdev_ok: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "exdevok",
        "/dev/null",
        1,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_exdev_ok.save_chunk(b"ok", 0).await.unwrap();
    let r_exdev_ok: Result<(), ChunkStrategyError> = s_exdev_ok.merge_chunks().await;
    let s_exdev_werr: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "exdevwerr",
        &unwritable_abs,
        1,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_exdev_werr.save_chunk(b"ok", 0).await.unwrap();
    let r_exdev_werr: Result<(), ChunkStrategyError> = s_exdev_werr.merge_chunks().await;
    let ro_sub: PathBuf = base.join("ro_sub_rm");
    create_dir_all(&ro_sub).unwrap();
    let ro_sub_str: String = ro_sub.to_string_lossy().into_owned();
    let s_exdev_rm_err: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &ro_sub_str,
        "exdevrm",
        "/dev/null",
        1,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_exdev_rm_err.save_chunk(b"ok", 0).await.unwrap();
    set_permissions(&ro_sub, Permissions::from_mode(0o555)).unwrap();
    let r_exdev_rm_err: Result<(), ChunkStrategyError> = s_exdev_rm_err.merge_chunks().await;
    set_permissions(&ro_sub, Permissions::from_mode(0o755)).unwrap();
    let s_same_ok: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "sameok",
        "sameok.0",
        1,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_same_ok.save_chunk(b"same", 0).await.unwrap();
    let r_same_ok: Result<(), ChunkStrategyError> = s_same_ok.merge_chunks().await;
    let s_same_rm_err: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "samerm",
        "samerm.0",
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_same_rm_err.save_chunk(b"a", 0).await.unwrap();
    s_same_rm_err.save_chunk(b"b", 1).await.unwrap();
    remove_file(base.join("samerm.1")).unwrap();
    let r_same_rm_err: Result<(), ChunkStrategyError> = s_same_rm_err.merge_chunks().await;
    let s_stream_create_err: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "scerr",
        "scerr_out",
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_stream_create_err.save_chunk(b"b", 1).await.unwrap();
    s_stream_create_err.save_chunk(b"a", 0).await.unwrap();
    create_dir_all(base.join("scerr_out")).unwrap();
    let r_stream_create_err: Result<(), ChunkStrategyError> =
        s_stream_create_err.merge_chunks().await;
    let s_stream_open_err: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "soerr",
        "soerr.bin",
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_stream_open_err.save_chunk(b"b", 1).await.unwrap();
    s_stream_open_err.save_chunk(b"a", 0).await.unwrap();
    remove_file(base.join("soerr.0")).unwrap();
    let r_stream_open_err: Result<(), ChunkStrategyError> = s_stream_open_err.merge_chunks().await;
    let s_stream_read_err: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "srerr",
        "srerr.bin",
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_stream_read_err.save_chunk(b"b", 1).await.unwrap();
    s_stream_read_err.save_chunk(b"a", 0).await.unwrap();
    remove_file(base.join("srerr.0")).unwrap();
    create_dir_all(base.join("srerr.0")).unwrap();
    let r_stream_read_err: Result<(), ChunkStrategyError> = s_stream_read_err.merge_chunks().await;
    let s_overwrite_long: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "ovw_long",
        "ovw.bin",
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_overwrite_long.save_chunk(b"0123456789", 0).await.unwrap();
    s_overwrite_long.save_chunk(b"abcdefghij", 1).await.unwrap();
    s_overwrite_long.merge_chunks().await.unwrap();
    let s_overwrite_short: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "ovw_short",
        "ovw.bin",
        1,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_overwrite_short.save_chunk(b"tiny", 0).await.unwrap();
    s_overwrite_short.merge_chunks().await.unwrap();
    assert_eq!(read(base.join("ovw.bin")).unwrap(), b"tiny");
    let s_same_cerr: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "samecerr",
        "samecerr_out",
        1,
        |_: &str, _: usize| String::from("samecerr_out"),
    )
    .unwrap();
    s_same_cerr.save_chunk(b"a", 0).await.unwrap();
    remove_file(base.join("samecerr_out")).unwrap();
    create_dir_all(base.join("samecerr_out")).unwrap();
    let r_same_cerr: Result<(), ChunkStrategyError> = s_same_cerr.merge_chunks().await;
    let big_65k: Vec<u8> = vec![0x5Au8; 65 * 1024];
    let s_stream_werr_mid: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "swmid",
        &unwritable_abs,
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_stream_werr_mid.save_chunk(b"z", 1).await.unwrap();
    s_stream_werr_mid.save_chunk(&big_65k, 0).await.unwrap();
    let r_stream_werr_mid: Result<(), ChunkStrategyError> = s_stream_werr_mid.merge_chunks().await;
    let s_stream_werr_tail: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &base_str,
        "swtail",
        &unwritable_abs,
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    s_stream_werr_tail.save_chunk(b"b", 1).await.unwrap();
    s_stream_werr_tail.save_chunk(b"a", 0).await.unwrap();
    let r_stream_werr_tail: Result<(), ChunkStrategyError> =
        s_stream_werr_tail.merge_chunks().await;
    let _: io::Result<()> = remove_dir_all(&base);
    assert!(matches!(
        r_nested_err,
        Err(ChunkStrategyError::WriteChunk(_))
    ));
    assert!(matches!(
        r_empty_rel_1,
        Err(ChunkStrategyError::WriteChunk(_))
    ));
    assert!(matches!(
        r_empty_rel_2,
        Err(ChunkStrategyError::WriteChunk(_))
    ));
    assert!(matches!(r_dot_rel, Err(ChunkStrategyError::WriteChunk(_))));
    assert!(matches!(r_ro, Err(ChunkStrategyError::CreateDirectory(_))));
    assert!(matches!(
        r_write_err,
        Err(ChunkStrategyError::WriteChunk(_))
    ));
    assert!(matches!(
        r_rm_loop_err,
        Err(ChunkStrategyError::ReadChunk(_))
    ));
    assert!(matches!(
        r_ren_notfound,
        Err(ChunkStrategyError::ReadChunk(_))
    ));
    assert!(matches!(
        r_ren_dir_err,
        Err(ChunkStrategyError::CreateOutputFile(_))
    ));
    assert!(r_exdev_ok.is_ok());
    assert!(matches!(
        r_exdev_werr,
        Err(ChunkStrategyError::WriteOutput(_))
    ));
    assert!(matches!(
        r_exdev_rm_err,
        Err(ChunkStrategyError::ReadChunk(_))
    ));
    assert!(r_same_ok.is_ok());
    assert!(matches!(
        r_same_rm_err,
        Err(ChunkStrategyError::ReadChunk(_))
    ));
    assert!(matches!(
        r_stream_create_err,
        Err(ChunkStrategyError::CreateOutputFile(_))
    ));
    assert!(matches!(
        r_stream_open_err,
        Err(ChunkStrategyError::ReadChunk(_))
    ));
    assert!(matches!(
        r_stream_read_err,
        Err(ChunkStrategyError::ReadChunk(_))
    ));
    assert!(matches!(
        r_same_cerr,
        Err(ChunkStrategyError::CreateOutputFile(_))
    ));
    assert!(matches!(
        r_stream_werr_mid,
        Err(ChunkStrategyError::WriteOutput(_))
    ));
    assert!(matches!(
        r_stream_werr_tail,
        Err(ChunkStrategyError::WriteOutput(_))
    ));
}

#[tokio::test]
async fn test_chunk_strategy_progress_missing_and_cancel() {
    let dir: PathBuf = temp_dir().join(format!("chunkify_cancel_progress_{}", process::id()));
    let _: io::Result<()> = remove_dir_all(&dir);
    let dir_str: String = dir.to_string_lossy().into_owned();
    let strategy: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &dir_str,
        "cancel_file_1",
        "out.bin",
        4,
        |id: &str, idx: usize| format!("{id}.part{idx}"),
    )
    .unwrap();
    assert_eq!(strategy.uploaded_count(), 0);
    assert_eq!(strategy.missing_chunks(), vec![0, 1, 2, 3]);
    assert_eq!(strategy.cancel_upload(), 0);
    strategy.save_chunk(b"aa", 0).await.unwrap();
    strategy.save_chunk(b"cc", 2).await.unwrap();
    assert_eq!(strategy.uploaded_count(), 2);
    assert_eq!(strategy.missing_chunks(), vec![1, 3]);
    let mismatched: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &dir_str,
        "cancel_file_1",
        "out.bin",
        5,
        |id: &str, idx: usize| format!("{id}.part{idx}"),
    )
    .unwrap();
    assert_eq!(mismatched.uploaded_count(), 0);
    assert_eq!(mismatched.missing_chunks(), vec![0, 1, 2, 3, 4]);
    remove_file(dir.join("cancel_file_1.part2")).unwrap();
    let removed: usize = strategy.cancel_upload();
    assert_eq!(removed, 1);
    assert_eq!(strategy.uploaded_count(), 0);
    assert_eq!(strategy.missing_chunks(), vec![0, 1, 2, 3]);
    let big_strategy: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        &dir_str,
        "big_missing_1",
        "big.bin",
        66,
        |id: &str, idx: usize| format!("{id}.part{idx}"),
    )
    .unwrap();
    big_strategy.save_chunk(b"x", 65).await.unwrap();
    let big_missing: Vec<usize> = big_strategy.missing_chunks();
    assert_eq!(big_missing.len(), 65);
    assert!(!big_missing.contains(&65));
    assert_eq!(big_strategy.cancel_upload(), 1);
    let offset_strategy: ChunkStrategy<'_> = ChunkStrategy::new(
        64,
        &dir_str,
        "offset_missing_1",
        "offset.bin",
        75,
        |id: &str, idx: usize| format!("{id}.part{idx}"),
    )
    .unwrap();
    offset_strategy.save_chunk(b"x", 66).await.unwrap();
    offset_strategy.save_chunk(b"y", 72).await.unwrap();
    let offset_missing: Vec<usize> = offset_strategy.missing_chunks();
    assert_eq!(offset_missing, vec![64, 65, 67, 68, 69, 70, 71, 73, 74]);
    assert_eq!(offset_strategy.cancel_upload(), 2);
    let exact64: ChunkStrategy<'_> = ChunkStrategy::new(
        60,
        &dir_str,
        "exact64_missing",
        "exact64.bin",
        64,
        |id: &str, idx: usize| format!("{id}.part{idx}"),
    )
    .unwrap();
    exact64.save_chunk(b"a", 61).await.unwrap();
    assert_eq!(exact64.missing_chunks(), vec![60, 62, 63]);
    assert_eq!(exact64.cancel_upload(), 1);
    let _: io::Result<()> = remove_dir_all(&dir);
}

#[test]
fn test_utf8_chunker_count_boundary_and_splits() {
    assert_eq!(Utf8Chunker::count_chars(""), 0);
    assert_eq!(Utf8Chunker::count_chars("hello"), 5);
    let ascii_long: String = "abcdefghij0123456789".repeat(50);
    assert_eq!(Utf8Chunker::count_chars(&ascii_long), ascii_long.len());
    let mixed: String = "Hello, 世界! 🚀 Привет мир — café naïve 日本語テスト🔥✨".repeat(20);
    assert_eq!(Utf8Chunker::count_chars(&mixed), mixed.chars().count());
    let huge_utf8: String = "aé中🚀".repeat(2000);
    assert_eq!(
        Utf8Chunker::count_chars(&huge_utf8),
        huge_utf8.chars().count()
    );
    assert_eq!(Utf8Chunker::count_chars("0123456789abcdef123"), 19);
    let sample: &str = "aé中🚀z";
    assert_eq!(Utf8Chunker::floor_char_boundary(sample, 0), 0);
    assert_eq!(Utf8Chunker::floor_char_boundary(sample, 1), 1);
    assert_eq!(Utf8Chunker::floor_char_boundary(sample, 2), 1);
    assert_eq!(Utf8Chunker::floor_char_boundary(sample, 3), 3);
    assert_eq!(Utf8Chunker::floor_char_boundary(sample, 4), 3);
    assert_eq!(Utf8Chunker::floor_char_boundary(sample, 5), 3);
    assert_eq!(Utf8Chunker::floor_char_boundary(sample, 6), 6);
    assert_eq!(Utf8Chunker::floor_char_boundary(sample, 7), 6);
    assert_eq!(Utf8Chunker::floor_char_boundary(sample, 8), 6);
    assert_eq!(Utf8Chunker::floor_char_boundary(sample, 9), 6);
    assert_eq!(Utf8Chunker::floor_char_boundary(sample, 10), 10);
    assert_eq!(Utf8Chunker::floor_char_boundary(sample, 99), sample.len());
    assert!(Utf8Chunker::split_by_bytes("", 4).is_empty());
    assert!(Utf8Chunker::split_by_bytes(sample, 0).is_empty());
    assert_eq!(
        Utf8Chunker::split_by_bytes(sample, 2),
        vec!["a", "é", "中", "🚀", "z"]
    );
    assert_eq!(Utf8Chunker::split_by_bytes("🚀", 2), vec!["🚀"]);
    assert_eq!(
        Utf8Chunker::split_by_bytes(sample, 4),
        vec!["aé", "中", "🚀", "z"]
    );
    assert_eq!(Utf8Chunker::split_by_bytes(sample, 64), vec![sample]);
    let mut byte_chunks: Vec<&str> = Vec::new();
    Utf8Chunker::split_by_bytes_into(&mixed, 17, &mut byte_chunks);
    assert_eq!(byte_chunks.concat(), mixed);
    for chunk in &byte_chunks {
        assert!(!chunk.is_empty());
    }
    assert!(Utf8Chunker::split_by_chars("", 4).is_empty());
    assert!(Utf8Chunker::split_by_chars(sample, 0).is_empty());
    assert_eq!(
        Utf8Chunker::split_by_chars(sample, 1),
        vec!["a", "é", "中", "🚀", "z"]
    );
    assert_eq!(
        Utf8Chunker::split_by_chars(sample, 2),
        vec!["aé", "中🚀", "z"]
    );
    assert_eq!(Utf8Chunker::split_by_chars(sample, 10), vec![sample]);
    let mut char_chunks: Vec<&str> = Vec::new();
    for step in [1usize, 3, 7, 16, 17, 32, 63, 64, 100] {
        Utf8Chunker::split_by_chars_into(&mixed, step, &mut char_chunks);
        assert_eq!(char_chunks.concat(), mixed);
        for (idx, chunk) in char_chunks.iter().enumerate() {
            let c: usize = chunk.chars().count();
            if idx + 1 < char_chunks.len() {
                assert_eq!(c, step);
            } else {
                assert!(c > 0 && c <= step);
            }
        }
    }
    Utf8Chunker::split_by_chars_into(&ascii_long, 37, &mut char_chunks);
    assert_eq!(char_chunks.concat(), ascii_long);
    assert_eq!(char_chunks[0].len(), 37);
    let two_byte_120: String = "é".repeat(60);
    Utf8Chunker::split_by_chars_into(&two_byte_120, 97, &mut char_chunks);
    assert_eq!(char_chunks, vec![two_byte_120.as_str()]);
    let long_utf8_advance: String = "Hello世界🚀! ".repeat(60);
    Utf8Chunker::split_by_chars_into(&long_utf8_advance, 300, &mut char_chunks);
    assert_eq!(char_chunks.concat(), long_utf8_advance);
    assert_eq!(char_chunks[0].chars().count(), 300);
    Utf8Chunker::split_by_chars_into(&long_utf8_advance, 300, &mut char_chunks);
    assert_eq!(char_chunks.concat(), long_utf8_advance);
    let two_byte_500: String = "é".repeat(250);
    Utf8Chunker::split_by_chars_into(&two_byte_500, 400, &mut char_chunks);
    assert_eq!(char_chunks, vec![two_byte_500.as_str()]);
}

#[test]
fn test_gear_chunker_cdc_and_multi_block_fingerprints() {
    let default_chunker: GearChunker = GearChunker::default();
    assert_eq!(default_chunker.get_min_size(), DEFAULT_GEAR_MIN_SIZE);
    assert_eq!(default_chunker.get_avg_size(), DEFAULT_GEAR_AVG_SIZE);
    assert_eq!(default_chunker.get_max_size(), DEFAULT_GEAR_MAX_SIZE);
    let small: GearChunker = GearChunker::new(8, 32, 128);
    assert_eq!(small.next_chunk_len(&[]), 0);
    assert_eq!(small.next_chunk_len(b"tiny"), 4);
    let mut bounds: Vec<usize> = Vec::new();
    small.chunk_boundaries_into(&[], &mut bounds);
    assert!(bounds.is_empty());
    let mut slices: Vec<&[u8]> = Vec::new();
    small.split_into(&[], &mut slices);
    assert!(slices.is_empty());
    let mut data: Vec<u8> = Vec::with_capacity(65_536);
    let mut seed: u64 = 0x1234_5678_9abc_def0;
    let mut idx: usize = 0;
    while idx < 65_536 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        data.push((seed >> 56) as u8);
        idx += 1;
    }
    small.chunk_boundaries_into(&data, &mut bounds);
    small.chunk_boundaries_into(&data, &mut bounds);
    assert!(!bounds.is_empty());
    assert_eq!(*bounds.last().unwrap(), data.len());
    small.split_into(&data, &mut slices);
    small.split_into(&data, &mut slices);
    assert_eq!(slices.len(), bounds.len());
    let mut reconstructed: Vec<u8> = Vec::with_capacity(data.len());
    let mut prev: usize = 0;
    for (chunk_idx, (&end, &slice)) in bounds.iter().zip(slices.iter()).enumerate() {
        let len: usize = end - prev;
        assert_eq!(slice.len(), len);
        if chunk_idx + 1 < bounds.len() {
            assert!(len >= small.get_min_size());
            assert!(len <= small.get_max_size());
        } else {
            assert!(len > 0 && len <= small.get_max_size());
        }
        reconstructed.extend_from_slice(slice);
        prev = end;
    }
    assert_eq!(reconstructed, data);
    let strict_hit: GearChunker = GearChunker::new(4, 16, 64);
    let mut b2: Vec<usize> = Vec::new();
    strict_hit.chunk_boundaries_into(&data[..8192], &mut b2);
    assert_eq!(*b2.last().unwrap(), 8192);
    let max_hit: GearChunker = GearChunker::new(16, 32, 32);
    assert_eq!(max_hit.next_chunk_len(&data[..64]), 32);
    let tail_cut: GearChunker = GearChunker::new(1, 4, 7);
    let mut b_tail: Vec<usize> = Vec::new();
    tail_cut.chunk_boundaries_into(&data[..512], &mut b_tail);
    assert_eq!(*b_tail.last().unwrap(), 512);
    let mut fps: Vec<u64> = Vec::new();
    GearChunker::fingerprint_blocks_into(&[], &mut fps);
    assert!(fps.is_empty());
    let blocks: Vec<&[u8]> = vec![
        &data[0..1],
        &data[1..4],
        &data[4..19],
        &data[19..147],
        &data[147..403],
        &data[403..410],
        &data[410..425],
        &data[425..937],
        &data[937..950],
    ];
    GearChunker::fingerprint_blocks_into(&blocks, &mut fps);
    GearChunker::fingerprint_blocks_into(&blocks, &mut fps);
    assert_eq!(fps.len(), blocks.len());
    for (&block, &fp) in blocks.iter().zip(fps.iter()) {
        assert_eq!(fp, GearChunker::fingerprint(block));
    }
    let short_blocks: Vec<&[u8]> = vec![&data[0..3], &data[3..8]];
    GearChunker::fingerprint_blocks_into(&short_blocks, &mut fps);
    assert_eq!(fps.len(), 2);
    assert_eq!(fps[0], GearChunker::fingerprint(short_blocks[0]));
    assert_eq!(fps[1], GearChunker::fingerprint(short_blocks[1]));
    let long_blocks: Vec<&[u8]> = (0..13usize)
        .map(|k: usize| &data[k * 64..k * 64 + 40 + (k % 7)])
        .collect();
    GearChunker::fingerprint_blocks_into(&long_blocks, &mut fps);
    assert_eq!(fps.len(), 13);
    for (&block, &fp) in long_blocks.iter().zip(fps.iter()) {
        assert_eq!(fp, GearChunker::fingerprint(block));
    }
    let tiny_quad: Vec<&[u8]> = vec![&data[0..3], &data[3..6], &data[6..9], &data[9..12]];
    GearChunker::fingerprint_blocks_into(&tiny_quad, &mut fps);
    assert_eq!(fps.len(), 4);
    for (&block, &fp) in tiny_quad.iter().zip(fps.iter()) {
        assert_eq!(fp, GearChunker::fingerprint(block));
    }
    let tiny_oct: Vec<&[u8]> = (0..8usize)
        .map(|k: usize| &data[k * 3..k * 3 + 3])
        .collect();
    GearChunker::fingerprint_blocks_into(&tiny_oct, &mut fps);
    assert_eq!(fps.len(), 8);
    for (&block, &fp) in tiny_oct.iter().zip(fps.iter()) {
        assert_eq!(fp, GearChunker::fingerprint(block));
    }
}

#[test]
fn test_utf8_split_by_bytes_4way_ascii_and_multibyte_boundaries_r59() {
    let ascii_long: String = "0123456789abcdef".repeat(16);
    let mut out: Vec<&str> = Vec::new();
    Utf8Chunker::split_by_bytes_into(&ascii_long, 16, &mut out);
    assert_eq!(out.len(), 16);
    assert_eq!(out.concat(), ascii_long);
    let mixed_utf8: String = format!("{}{}{}", "é".repeat(40), "a".repeat(64), "€".repeat(30));
    Utf8Chunker::split_by_bytes_into(&mixed_utf8, 7, &mut out);
    assert_eq!(out.concat(), mixed_utf8);
    let chunker: GearChunker = GearChunker::new(8, 16, 64);
    let mut raw: Vec<u8> = vec![0u8; 4096];
    let mut x: u64 = 0xfeed_face_cafe_babe;
    for b in &mut raw {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *b = (x >> 56) as u8;
    }
    let mut parts: Vec<&[u8]> = Vec::new();
    chunker.split_into(&raw, &mut parts);
    let total: usize = parts.iter().map(|s: &&[u8]| s.len()).sum();
    assert_eq!(total, raw.len());
}

#[test]
fn test_utf8_split_by_chars_simd_ascii_cooldown_and_advance_r61() {
    for &mc in &[16usize, 17, 18, 20, 40, 80] {
        let pure_ascii: String = "a".repeat(mc * 5 + 3);
        let mut local_out: Vec<&str> = Vec::new();
        Utf8Chunker::split_by_chars_into(&pure_ascii, mc, &mut local_out);
        assert_eq!(local_out.concat(), pure_ascii);
        assert_eq!(local_out[0].len(), mc);
    }
    let mut out: Vec<&str> = Vec::new();
    let non_ascii_64: String = format!("{}é{}", "a".repeat(10), "b".repeat(120));
    Utf8Chunker::split_by_chars_into(&non_ascii_64, 16, &mut out);
    assert_eq!(out.concat(), non_ascii_64);
    let non_ascii_16_tail: String = format!("{}é{}", "a".repeat(66), "b".repeat(80));
    Utf8Chunker::split_by_chars_into(&non_ascii_16_tail, 20, &mut out);
    assert_eq!(out.concat(), non_ascii_16_tail);
    let non_ascii_8_tail: String = format!("{}é{}", "a".repeat(66), "b".repeat(80));
    Utf8Chunker::split_by_chars_into(&non_ascii_8_tail, 18, &mut out);
    assert_eq!(out.concat(), non_ascii_8_tail);
    let non_ascii_4_tail: String = format!("{}é{}", "a".repeat(65), "b".repeat(80));
    Utf8Chunker::split_by_chars_into(&non_ascii_4_tail, 17, &mut out);
    assert_eq!(out.concat(), non_ascii_4_tail);
    let cooldown_recover: String = format!("é{}", "a".repeat(16 * 40));
    Utf8Chunker::split_by_chars_into(&cooldown_recover, 16, &mut out);
    assert_eq!(out.concat(), cooldown_recover);
    let utf8_long: String = "é".repeat(200);
    Utf8Chunker::split_by_chars_into(&utf8_long, 40, &mut out);
    assert_eq!(out.len(), 5);
    assert_eq!(out.concat(), utf8_long);
    Utf8Chunker::split_by_chars_into(&utf8_long, 80, &mut out);
    assert_eq!(out.len(), 3);
    assert_eq!(out.concat(), utf8_long);
}

#[test]
fn test_utf8_split_by_chars_stream64_and_bytes_growth_r66() {
    let mut out: Vec<&str> = Vec::new();
    let ascii_200: String = "0123456789abcdef".repeat(13);
    for &step in &[1usize, 4, 8, 12, 15, 64, 70] {
        Utf8Chunker::split_by_chars_into(&ascii_200, step, &mut out);
        assert_eq!(out.concat(), ascii_200);
        for (i, ch) in out.iter().enumerate() {
            let cnt: usize = ch.chars().count();
            if i + 1 < out.len() {
                assert_eq!(cnt, step);
            } else {
                assert!(cnt > 0 && cnt <= step);
            }
        }
    }
    let cjk_200: String = "算法性能核心系统测试分析数据".repeat(20);
    for &step in &[1usize, 5, 12, 32, 80] {
        Utf8Chunker::split_by_chars_into(&cjk_200, step, &mut out);
        assert_eq!(out.concat(), cjk_200);
        for (i, ch) in out.iter().enumerate() {
            let cnt: usize = ch.chars().count();
            if i + 1 < out.len() {
                assert_eq!(cnt, step);
            } else {
                assert!(cnt > 0 && cnt <= step);
            }
        }
    }
    let mixed_boundary: String = format!(
        "{}{}{}{}",
        "a".repeat(64),
        "中".repeat(30),
        "b".repeat(80),
        "🚀".repeat(20)
    );
    for &step in &[7usize, 10, 16, 25] {
        Utf8Chunker::split_by_chars_into(&mixed_boundary, step, &mut out);
        assert_eq!(out.concat(), mixed_boundary);
    }
    let short_str: &str = "a中b文c";
    Utf8Chunker::split_by_chars_into(short_str, 2, &mut out);
    assert_eq!(out, vec!["a中", "b文", "c"]);
    let growth_utf8_then_ascii: String = format!("{}{}", "中".repeat(80), "a".repeat(160));
    let mut fresh_out: Vec<&str> = Vec::new();
    Utf8Chunker::split_by_bytes_into(&growth_utf8_then_ascii, 5, &mut fresh_out);
    assert_eq!(fresh_out.concat(), growth_utf8_then_ascii);
    let growth_utf8_only: String = format!("{}{}", "中".repeat(200), "a".repeat(4));
    let mut fresh_out2: Vec<&str> = Vec::new();
    Utf8Chunker::split_by_bytes_into(&growth_utf8_only, 5, &mut fresh_out2);
    assert_eq!(fresh_out2.concat(), growth_utf8_only);
}

#[test]
fn test_split_chars_stream_256_boundary_r67() {
    let mut out: Vec<&str> = Vec::new();
    let mid_utf8: String = "中".repeat(100);
    Utf8Chunker::split_by_chars_into(&mid_utf8, 300, &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0], mid_utf8.as_str());
    let long_utf8: String = "中".repeat(220);
    Utf8Chunker::split_by_chars_into(&long_utf8, 300, &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0], long_utf8.as_str());
}

#[test]
fn test_gear_tail_64b_and_utf8_cjk_4way_r73() {
    let payload: Vec<u8> = (0usize..4096)
        .map(|i: usize| ((i * 131 + 17) & 0xFF) as u8)
        .collect();
    for len in 0usize..=130 {
        let slice: &[u8] = &payload[..len];
        let mut expected: u64 = 0;
        let tail_start: usize = len.saturating_sub(64);
        let tail_fp: u64 = GearChunker::fingerprint(&slice[tail_start..]);
        for &byte in slice {
            let single: [u8; 1] = [byte];
            expected = (expected << 1).wrapping_add(GearChunker::fingerprint(&single));
        }
        assert_eq!(GearChunker::fingerprint(slice), expected);
        assert_eq!(tail_fp, expected);
    }
    let blocks: [&[u8]; 12] = [
        &payload[..0],
        &payload[..17],
        &payload[..63],
        &payload[..64],
        &payload[..65],
        &payload[..128],
        &payload[..512],
        &payload[..4096],
        &payload[10..522],
        &payload[20..4000],
        &payload[30..94],
        &payload[40..88],
    ];
    let mut fps: Vec<u64> = Vec::new();
    GearChunker::fingerprint_blocks_into(&blocks, &mut fps);
    assert_eq!(fps.len(), blocks.len());
    for (idx, &blk) in blocks.iter().enumerate() {
        assert_eq!(fps[idx], GearChunker::fingerprint(blk));
    }
    let cjk: String = "汉字测试".repeat(120);
    let mut chunks: Vec<&str> = Vec::new();
    Utf8Chunker::split_by_bytes_into(&cjk, 48, &mut chunks);
    assert_eq!(chunks.concat(), cjk);
    for &part in &chunks {
        assert!(part.len() <= 48);
    }
    Utf8Chunker::split_by_bytes_into(&cjk, 50, &mut chunks);
    assert_eq!(chunks.concat(), cjk);
    for &part in &chunks {
        assert!(part.len() <= 50);
    }
}

#[test]
fn test_split_by_bytes_unaligned_prealloc_and_chars_ascii_small_r75() {
    let mut prealloc: Vec<&str> = Vec::with_capacity(256);
    let two_b: String = "é".repeat(120);
    Utf8Chunker::split_by_bytes_into(&two_b, 9, &mut prealloc);
    assert_eq!(prealloc.concat(), two_b);
    let three_b: String = "汉".repeat(120);
    Utf8Chunker::split_by_bytes_into(&three_b, 11, &mut prealloc);
    assert_eq!(prealloc.concat(), three_b);
    let four_b: String = "🚀".repeat(120);
    Utf8Chunker::split_by_bytes_into(&four_b, 15, &mut prealloc);
    assert_eq!(prealloc.concat(), four_b);
    let mut fresh: Vec<&str> = Vec::new();
    Utf8Chunker::split_by_bytes_into(&four_b, 15, &mut fresh);
    assert_eq!(fresh.concat(), four_b);
    let ascii_exact: String = "a".repeat(128);
    Utf8Chunker::split_by_chars_into(&ascii_exact, 8, &mut prealloc);
    assert_eq!(prealloc.len(), 16);
    assert_eq!(prealloc.concat(), ascii_exact);
    let ascii_rem: String = "b".repeat(133);
    Utf8Chunker::split_by_chars_into(&ascii_rem, 8, &mut fresh);
    assert_eq!(fresh.len(), 17);
    assert_eq!(fresh.concat(), ascii_rem);
    let alt_fallback: String = "汉汉汉a".repeat(40);
    let mut alt_out: Vec<&str> = Vec::new();
    Utf8Chunker::split_by_bytes_into(&alt_fallback, 5, &mut alt_out);
    assert_eq!(alt_out.concat(), alt_fallback);
    let non_ascii_long: String = format!("é{}", "a".repeat(900));
    for &step in &[300usize, 80, 40, 20, 12] {
        Utf8Chunker::split_by_chars_into(&non_ascii_long, step, &mut fresh);
        assert_eq!(fresh.concat(), non_ascii_long);
    }
    let non_ascii_lead_only: String = format!("é{}é{}", "b".repeat(300), "c".repeat(100));
    Utf8Chunker::split_by_chars_into(&non_ascii_lead_only, 260, &mut fresh);
    assert_eq!(fresh.concat(), non_ascii_lead_only);
    let all_2b_long: String = "é".repeat(400);
    for &step in &[300usize, 80, 40, 20, 12] {
        Utf8Chunker::split_by_chars_into(&all_2b_long, step, &mut fresh);
        assert_eq!(fresh.concat(), all_2b_long);
    }
    let mixed_260_ascii: String = format!("{}é{}", "a".repeat(260), "b".repeat(20));
    Utf8Chunker::split_by_chars_into(&mixed_260_ascii, 270, &mut fresh);
    assert_eq!(fresh.concat(), mixed_260_ascii);
}

#[test]
fn test_split_chars_periodic_utf8_all_widths_and_phases_r80() {
    let mut out: Vec<&str> = Vec::new();
    let samples: [String; 8] = [
        format!("é{}", "a".repeat(192)),
        "é".repeat(128),
        format!("a{}", "é".repeat(128)),
        "汉".repeat(128),
        "😀".repeat(96),
        format!("a{}", "😀".repeat(96)),
        format!("aa{}", "😀".repeat(96)),
        format!("aaa{}", "😀".repeat(96)),
    ];
    for sample in &samples {
        for &max_chars in &[2usize, 3, 5, 8, 25, 40] {
            Utf8Chunker::split_by_chars_into(sample, max_chars, &mut out);
            assert_eq!(out.concat(), *sample);
            let mut total_chars: usize = 0;
            for (idx, chunk) in out.iter().enumerate() {
                let c: usize = chunk.chars().count();
                if idx + 1 < out.len() {
                    assert_eq!(c, max_chars);
                } else {
                    assert!(c >= 1 && c <= max_chars);
                }
                total_chars += c;
            }
            assert_eq!(total_chars, sample.chars().count());
        }
    }
}

#[test]
fn test_split_chars_c1_hoisted_prefix_and_ascii_bytes_le8_r81() {
    let mut out: Vec<&str> = Vec::new();
    let mixed: String = "aé汉😀bΩж🚀cd".repeat(20);
    for &max_chars in &[1usize, 2, 5, 12, 33, 70] {
        Utf8Chunker::split_by_chars_into(&mixed, max_chars, &mut out);
        assert_eq!(out.concat(), mixed);
        let expected_chunks: usize = mixed.chars().count().div_ceil(max_chars);
        assert_eq!(out.len(), expected_chunks);
    }
    let emoji_only: String = "😀".repeat(40);
    Utf8Chunker::split_by_chars_into(&emoji_only, 1, &mut out);
    assert_eq!(out.len(), 40);
    assert_eq!(out.concat(), emoji_only);
    let pad_emoji: String = format!("{}a", "😀".repeat(16));
    Utf8Chunker::split_by_chars_into(&pad_emoji, 1, &mut out);
    assert_eq!(out.len(), 17);
    assert_eq!(out.concat(), pad_emoji);
    let ascii_131: String = "0123456789abcdef".repeat(8) + "xyz";
    let ascii_128: String = "0123456789abcdef".repeat(8);
    let ascii_40: String = "0123456789abcdef0123456789abcdef01234567".to_owned();
    for sample in [
        ascii_131.as_str(),
        ascii_128.as_str(),
        ascii_40.as_str(),
        mixed.as_str(),
    ] {
        for &max_bytes in &[1usize, 3, 8, 16] {
            Utf8Chunker::split_by_bytes_into(sample, max_bytes, &mut out);
            assert_eq!(out.concat(), sample);
            for chunk in &out {
                if chunk.chars().count() > 1 {
                    assert!(chunk.len() <= max_bytes);
                }
            }
        }
    }
}

#[test]
fn test_split_by_chars_ascii_16_to_64_and_gt64_r93() {
    let mut out: Vec<&str> = Vec::new();
    let ascii: String = "0123456789abcdef".repeat(32);
    for &max_chars in &[16usize, 24, 32, 64, 80] {
        Utf8Chunker::split_by_chars_into(&ascii, max_chars, &mut out);
        assert_eq!(out.concat(), ascii);
        assert_eq!(out.len(), ascii.len().div_ceil(max_chars));
    }
    let mixed_tail: String = format!(
        "{}{}",
        "a".repeat(340),
        "\u{4F60}\u{597D}\u{4E16}\u{754C}".repeat(8)
    );
    Utf8Chunker::split_by_chars_into(&mixed_tail, 80, &mut out);
    assert_eq!(out.concat(), mixed_tail);
}

#[tokio::test]
async fn test_missing_chunks_overflow_u64_and_unaligned_r99() {
    let dir: PathBuf = temp_dir().join("ctares_chunkify_r99_missing");
    let _: io::Result<()> = remove_dir_all(&dir);
    create_dir_all(&dir).unwrap();
    let dir_str: String = dir.to_string_lossy().to_string();
    let strat_200: ChunkStrategy<'_> = ChunkStrategy::new(
        0,
        "out.bin",
        &dir_str,
        "r99_file_200",
        200,
        |id: &str, idx: usize| format!("{id}_{idx}.chunk"),
    )
    .unwrap();
    for i in 0..64usize {
        strat_200.save_chunk(b"a", i).await.unwrap();
    }
    for i in 64..128usize {
        strat_200.save_chunk(b"b", i).await.unwrap();
    }
    strat_200.save_chunk(b"c", 130).await.unwrap();
    strat_200.save_chunk(b"d", 199).await.unwrap();
    let missing_200: Vec<usize> = strat_200.missing_chunks();
    assert_eq!(missing_200.len(), 70);
    assert_eq!(missing_200[0], 128);
    assert_eq!(missing_200[1], 129);
    assert_eq!(missing_200[2], 131);
    assert_eq!(*missing_200.last().unwrap(), 198);
    let _: usize = strat_200.cancel_upload();
    let strat_unaligned_multi: ChunkStrategy<'_> = ChunkStrategy::new(
        67,
        "out2.bin",
        &dir_str,
        "r99_file_unaligned_multi",
        150,
        |id: &str, idx: usize| format!("{id}_{idx}.chunk"),
    )
    .unwrap();
    strat_unaligned_multi.save_chunk(b"x", 68).await.unwrap();
    strat_unaligned_multi.save_chunk(b"x", 149).await.unwrap();
    let miss_um: Vec<usize> = strat_unaligned_multi.missing_chunks();
    assert_eq!(miss_um.len(), 81);
    assert_eq!(miss_um[0], 67);
    assert_eq!(miss_um[1], 69);
    assert_eq!(*miss_um.last().unwrap(), 148);
    let _: usize = strat_unaligned_multi.cancel_upload();
    let strat_unaligned_single: ChunkStrategy<'_> = ChunkStrategy::new(
        67,
        "out3.bin",
        &dir_str,
        "r99_file_unaligned_single",
        70,
        |id: &str, idx: usize| format!("{id}_{idx}.chunk"),
    )
    .unwrap();
    strat_unaligned_single.save_chunk(b"y", 68).await.unwrap();
    assert_eq!(strat_unaligned_single.missing_chunks(), vec![67, 69]);
    let _: usize = strat_unaligned_single.cancel_upload();
    let _: io::Result<()> = remove_dir_all(&dir);
}
