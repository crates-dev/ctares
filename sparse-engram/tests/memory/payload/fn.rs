use super::*;

#[test]
fn episode_payload_default_is_raw() {
    let default_payload: EpisodePayload = EpisodePayload::default();
    assert_eq!(default_payload, EpisodePayload::Raw);
}
