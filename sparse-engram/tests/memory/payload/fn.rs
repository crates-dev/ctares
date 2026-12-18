use super::*;

#[test]
fn episode_payload_default_and_tags_are_canonical() {
    let default_payload: EpisodePayload = EpisodePayload::default();
    assert_eq!(default_payload, EpisodePayload::Raw);
    assert_eq!(EpisodePayload::Raw.to_tag(), 0);
    assert_eq!(EpisodePayload::Symbol(7).to_tag(), 1);
    assert_eq!(EpisodePayload::Text(11).to_tag(), 2);
    let triple: EpisodePayload = EpisodePayload::Triple {
        subject: 1,
        relation: 2,
        object: 3,
    };
    assert_eq!(triple.to_tag(), 3);
    let scalar: EpisodePayload = EpisodePayload::Scalar {
        channel: 4,
        value_milli: -2_500,
    };
    assert_eq!(scalar.to_tag(), 4);
    let labelled: EpisodePayload = EpisodePayload::Labelled {
        label: Some(5),
        class_id: 9,
    };
    assert_eq!(labelled.to_tag(), 5);
}
