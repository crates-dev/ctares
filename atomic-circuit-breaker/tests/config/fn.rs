use super::*;

#[test]
fn test_config_validation_and_error_display() {
    let default_cfg: CircuitBreakerConfig = CircuitBreakerConfig::default();
    assert!(default_cfg.validate().is_ok());
    let no_trip: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(None)
        .with_failure_threshold(None);
    assert_eq!(
        no_trip.validate(),
        Err(CircuitBreakerError::NoTripCondition)
    );
    assert_eq!(
        CircuitBreaker::new(no_trip).unwrap_err(),
        CircuitBreakerError::NoTripCondition
    );
    assert_eq!(
        CircuitBreakerConfig::new().with_window_ns(0).validate(),
        Err(CircuitBreakerError::ZeroWindow)
    );
    assert_eq!(
        CircuitBreakerConfig::new().with_window(Duration::ZERO),
        Err(CircuitBreakerError::ZeroWindow)
    );
    assert_eq!(
        CircuitBreakerConfig::new().with_cooldown_ns(0).validate(),
        Err(CircuitBreakerError::ZeroCooldown)
    );
    assert_eq!(
        CircuitBreakerConfig::new().with_cooldown(Duration::ZERO),
        Err(CircuitBreakerError::ZeroCooldown)
    );
    assert_eq!(
        CircuitBreakerConfig::new()
            .with_failure_threshold(Some(0))
            .validate(),
        Err(CircuitBreakerError::InvalidThreshold)
    );
    assert_eq!(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(0))
            .validate(),
        Err(CircuitBreakerError::InvalidThreshold)
    );
    assert_eq!(
        CircuitBreakerConfig::new().with_failure_rate(0.0),
        Err(CircuitBreakerError::InvalidFailureRate)
    );
    assert_eq!(
        CircuitBreakerConfig::new().with_failure_rate(1.1),
        Err(CircuitBreakerError::InvalidFailureRate)
    );
    assert_eq!(
        CircuitBreakerConfig::new().with_failure_rate(f64::NAN),
        Err(CircuitBreakerError::InvalidFailureRate)
    );
    assert_eq!(
        CircuitBreakerConfig::new()
            .with_failure_rate_bps(Some(FAILURE_RATE_BPS_SCALE + 1))
            .validate(),
        Err(CircuitBreakerError::InvalidFailureRate)
    );
    assert_eq!(
        CircuitBreakerConfig::new()
            .with_half_open_max_probes(0)
            .validate(),
        Err(CircuitBreakerError::InvalidHalfOpenConfig)
    );
    assert_eq!(
        CircuitBreakerConfig::new()
            .with_half_open_max_probes(2)
            .with_half_open_success_threshold(3)
            .validate(),
        Err(CircuitBreakerError::InvalidHalfOpenConfig)
    );
    assert_eq!(CircuitState::Closed.to_string(), "closed");
    assert_eq!(CircuitState::Open.to_string(), "open");
    assert_eq!(CircuitState::HalfOpen.to_string(), "half-open");
    assert!(!CircuitBreakerError::NoTripCondition.to_string().is_empty());
    assert!(!CircuitBreakerError::InvalidThreshold.to_string().is_empty());
    assert!(
        !CircuitBreakerError::InvalidFailureRate
            .to_string()
            .is_empty()
    );
    assert!(!CircuitBreakerError::ZeroWindow.to_string().is_empty());
    assert!(!CircuitBreakerError::ZeroCooldown.to_string().is_empty());
    assert!(
        !CircuitBreakerError::InvalidHalfOpenConfig
            .to_string()
            .is_empty()
    );
    assert!(!CircuitBreakerError::DurationOverflow.to_string().is_empty());
    assert_eq!(
        CircuitBreakerConfig::new().with_window(Duration::MAX),
        Err(CircuitBreakerError::DurationOverflow)
    );
    assert_eq!(
        CircuitBreakerConfig::new().with_cooldown(Duration::MAX),
        Err(CircuitBreakerError::DurationOverflow)
    );
    assert_eq!(
        CircuitBreakerConfig::new()
            .with_half_open_max_probes(2)
            .with_half_open_success_threshold(0)
            .validate(),
        Err(CircuitBreakerError::InvalidHalfOpenConfig)
    );
    assert_eq!(
        CircuitBreakerConfig::new()
            .with_failure_rate_bps(Some(0))
            .validate(),
        Err(CircuitBreakerError::InvalidFailureRate)
    );
    let inner_err: CallError<&str> = CallError::Inner("downstream failure");
    assert_eq!(inner_err.to_string(), "downstream failure");
    let def_clock: CircuitClock = CircuitClock::default();
    let t0: u64 = def_clock.now_ns();
    let t1: u64 = def_clock.now_ns();
    assert!(t1 >= t0);
    thread::sleep(Duration::from_millis(2));
    let t2: u64 = def_clock.now_ns();
    let t3: u64 = def_clock.now_ns();
    assert!(t2 > t0);
    assert!(t3 >= t2);
    thread::sleep(Duration::from_millis(2));
    let t4: u64 = def_clock.now_ns();
    assert!(t4 > t2);
    let from_clock: CircuitClock = CircuitClock::from_instant(Instant::now());
    let _: u64 = from_clock.now_ns();
}
