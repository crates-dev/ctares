use super::*;

#[tokio::test]
async fn test_broadcast() {
    let broadcast: Broadcast<usize> = Broadcast::new(10);
    let mut rec1: Receiver<usize> = broadcast.subscribe();
    let mut rec2: Receiver<usize> = broadcast.subscribe();
    broadcast.send(20).unwrap();
    assert_eq!(rec1.recv().await, Ok(20));
    assert_eq!(rec2.recv().await, Ok(20));
}

#[tokio::test]
async fn test_broadcast_default_and_receiver_count() {
    let broadcast: Broadcast<usize> = Broadcast::default();
    assert_eq!(broadcast.receiver_count(), 0);
    let mut rec: Receiver<usize> = broadcast.subscribe();
    assert_eq!(broadcast.receiver_count(), 1);
    assert_eq!(broadcast.send(7).unwrap(), 1);
    assert_eq!(rec.recv().await, Ok(7));
}
