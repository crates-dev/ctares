use super::*;

#[test]
fn test_jump_consistent_hash_distribution_and_monotonicity() {
    assert_eq!(jump_consistent_hash(12345, 0), 0);
    assert_eq!(jump_consistent_hash(12345, 1), 0);
    let mut moved: usize = 0;
    let total: u64 = 10_000;
    for k in 0..total {
        let b10: u32 = jump_consistent_hash(k, 10);
        let b11: u32 = jump_consistent_hash(k, 11);
        assert!(b10 < 10);
        assert!(b11 < 11);
        if b10 != b11 {
            assert_eq!(b11, 10);
            moved += 1;
        }
    }
    assert!(moved > 700 && moved < 1200);
}

#[test]
fn test_consistent_hash_ring_weighted_and_replicas() {
    let mut ring: ConsistentHashRing<&str> = ConsistentHashRing::new(64);
    assert!(ring.is_empty());
    ring.add_node("node-a", "10.0.0.1");
    ring.add_weighted_node("node-b", "10.0.0.2", 2);
    ring.add_node("node-c", "10.0.0.3");
    assert_eq!(ring.len(), 3);
    assert_eq!(ring.virtual_len(), 256);
    let first: &&str = ring.get(b"user:42").unwrap();
    assert_eq!(ring.get(b"user:42"), Some(first));
    let replicas: Vec<&&str> = ring.get_replicas(b"user:42", 3);
    assert_eq!(replicas.len(), 3);
    let unique: HashSet<&&str> = replicas.iter().copied().collect();
    assert_eq!(unique.len(), 3);
    let removed: Option<&str> = ring.remove_node("node-b");
    assert_eq!(removed, Some("10.0.0.2"));
    assert_eq!(ring.len(), 2);
}

#[test]
fn test_maglev_table_balance_and_minimal_disruption() {
    let nodes_a: Vec<(String, usize)> = (0..5usize)
        .map(|i: usize| (format!("srv-{i}"), i))
        .collect();
    let nodes_b: Vec<(String, usize)> = (0..4usize)
        .map(|i: usize| (format!("srv-{i}"), i))
        .collect();
    let mag_a: MaglevHash<usize> = MaglevHash::with_table_size(nodes_a, 1009);
    let mag_b: MaglevHash<usize> = MaglevHash::with_table_size(nodes_b, 1009);
    assert_eq!(mag_a.table_size(), 1009);
    let mut kept: usize = 0;
    let mut stayed_eligible: usize = 0;
    for i in 0..2000usize {
        let key: String = format!("key-{i}");
        let a: usize = *mag_a.get(key.as_bytes()).unwrap();
        let b: usize = *mag_b.get(key.as_bytes()).unwrap();
        if a < 4 {
            stayed_eligible += 1;
            if a == b {
                kept += 1;
            }
        }
    }
    assert!(kept * 100 / stayed_eligible >= 90);
}
