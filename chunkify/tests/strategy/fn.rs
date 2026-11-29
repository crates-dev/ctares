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
