use super::*;

#[test]
fn test_lang() {
    println!("test_lang: {}", from_env_var());
}

#[test]
fn test_now_time() {
    println!("test_now_time: {}", time());
}

#[test]
fn test_methods() {
    println!("Current Time: {}", time());
    println!("Current Date: {}", date());
    println!("GMT Date: {}", gmt());
    println!("Timestamp (s): {}", timestamp());
    println!("Timestamp (ms): {}", timestamp_millis());
    println!("Timestamp (μs): {}", timestamp_micros());
    println!("Current Year: {}", year());
    println!("Current Month: {}", month());
    println!("Current Day: {}", day());
    println!("Current Hour: {}", hour());
    println!("Current Minute: {}", minute());
    println!("Current Second: {}", second());
    println!("Current Millis: {}", millis());
    println!("Current Micros: {}", micros());
    println!("Is Leap Year (1949): {}", is_leap_year(1949));
    println!("Calculate Current Time: {:?}", calculate_time());
    println!("Compute Date (10000 days): {:?}", compute_date(10000));
    println!("Current Time with Millis: {}", time_millis());
    println!("Current Time with Micros: {}", time_micros());
}

#[test]
fn test_compute_date_and_leap_year_vectors() {
    assert_eq!(compute_date(0), (1970, 1, 1));
    assert_eq!(compute_date(789), (1972, 2, 29));
    assert_eq!(compute_date(10000), (1997, 5, 19));
    assert_eq!(compute_date(11016), (2000, 2, 29));
    assert_eq!(compute_date(20786), (2026, 11, 29));
    assert_eq!(compute_date(47540), (2100, 2, 28));
    assert_eq!(compute_date(47541), (2100, 3, 1));
    assert_eq!(compute_date(157113), (2400, 2, 29));
    assert!(!is_leap_year(1900));
    assert!(!is_leap_year(1970));
    assert!(is_leap_year(1972));
    assert!(is_leap_year(2000));
    assert!(is_leap_year(2024));
    assert!(!is_leap_year(2100));
    assert!(is_leap_year(2400));
}

#[test]
fn test_formatted_time_shapes() {
    let d: String = date();
    assert_eq!(d.len(), 10);
    assert_eq!(&d[4..5], "-");
    assert_eq!(&d[7..8], "-");
    let t: String = time();
    assert_eq!(t.len(), 19);
    assert_eq!(&t[10..11], " ");
    assert_eq!(&t[13..14], ":");
    assert_eq!(&t[16..17], ":");
    let tm: String = time_millis();
    assert_eq!(tm.len(), 23);
    assert_eq!(&tm[19..20], ".");
    let tu: String = time_micros();
    assert_eq!(tu.len(), 26);
    assert_eq!(&tu[19..20], ".");
    let g: String = gmt();
    assert_eq!(g.len(), 29);
    assert!(g.ends_with(" GMT"));
}
