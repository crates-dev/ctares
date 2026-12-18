use super::*;

#[test]
fn neuromodulator_state_defaults_and_accessors() {
    let mut state: NeuromodulatorState = NeuromodulatorState::default();
    assert_eq!(state.get_ach_bps(), 5_000);
    assert_eq!(state.get_ne_bps(), 2_000);
    assert_eq!(state.get_da_bps(), 0);
    state
        .set_ach_bps(8_000)
        .set_ne_bps(6_500)
        .set_da_bps(-4_200);
    assert_eq!(state.get_ach_bps(), 8_000);
    assert_eq!(state.get_ne_bps(), 6_500);
    assert_eq!(state.get_da_bps(), -4_200);
    let constructed: NeuromodulatorState = NeuromodulatorState::new(100, 200, -300);
    let copied: NeuromodulatorState = constructed;
    assert_eq!(copied, constructed);
}
