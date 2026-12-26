use super::*;

#[tokio::test]
async fn test_broadcast() {
    let broadcast: Broadcast<usize> = Broadcast::new(10);
    let mut rec1: BroadcastReceiver<usize> = broadcast.subscribe();
    let mut rec2: BroadcastReceiver<usize> = broadcast.subscribe();
    broadcast.send(20).unwrap();
    assert_eq!(rec1.recv().await, Ok(20));
    assert_eq!(rec2.recv().await, Ok(20));
}

#[tokio::test]
async fn test_broadcast_default_and_receiver_count() {
    let broadcast: Broadcast<usize> = Broadcast::default();
    assert_eq!(broadcast.receiver_count(), 0);
    assert!(broadcast.send(1).is_err());
    let mut rec: BroadcastReceiver<usize> = broadcast.subscribe();
    assert_eq!(broadcast.receiver_count(), 1);
    assert!(rec.is_empty());
    assert_eq!(rec.len(), 0);
    assert_eq!(broadcast.send(7).unwrap(), 1);
    assert!(!rec.is_empty());
    assert_eq!(rec.len(), 1);
    let rec_clone: BroadcastReceiver<usize> = rec.resubscribe();
    assert_eq!(broadcast.receiver_count(), 2);
    assert!(rec.same_channel(&rec_clone));
    assert_eq!(rec.recv().await, Ok(7));
    drop(rec_clone);
    assert_eq!(broadcast.receiver_count(), 1);
    drop(rec);
    assert_eq!(broadcast.receiver_count(), 0);
}

#[test]
fn test_broadcast_blocking_recv_and_concurrent_receiver_count() {
    let broadcast: Broadcast<usize> = Broadcast::new(8);
    let mut rec: BroadcastReceiver<usize> = broadcast.subscribe();
    assert_eq!(broadcast.send(99).unwrap(), 1);
    assert_eq!(rec.blocking_recv(), Ok(99));
    drop(rec);
    assert_eq!(broadcast.receiver_count(), 0);
    assert_eq!(broadcast.send_batch([1usize, 2usize]), 0);
    let mut rx_opt: Option<BroadcastReceiver<usize>> = Some(broadcast.subscribe());
    let sent_count: usize = broadcast.send_batch((0..2usize).inspect(|idx: &usize| {
        if *idx == 1 {
            drop(rx_opt.take());
        }
    }));
    assert_eq!(sent_count, 1);
}
