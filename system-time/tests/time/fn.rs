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

fn parse_locale_like<T>(_witness: T, locale: &str) -> Result<T, T::Err>
where
    T: FromStr,
{
    T::from_str(locale)
}

fn default_like<T>(_witness: T) -> T
where
    T: Default,
{
    T::default()
}

#[test]
fn test_lang_parse_display_and_offsets() {
    let cases: [(&str, &str, u64); 17] = [
        ("en_US.UTF-8", "English (US)", 0),
        ("zh_CN.UTF-8", "中文 (中国)", 28_800),
        ("fr_FR.UTF-8", "Français (France)", 3_600),
        ("de_DE.UTF-8", "Deutsch (Deutschland)", 3_600),
        ("es_ES.UTF-8", "Español (España)", 3_600),
        ("it_IT.UTF-8", "Italiano (Italia)", 3_600),
        ("ja_JP.UTF-8", "日本語 (日本)", 32_400),
        ("ko_KR.UTF-8", "한국어 (한국)", 32_400),
        ("pt_PT.UTF-8", "Português (Portugal)", 3_600),
        ("ru_RU.UTF-8", "Русский (Россия)", 10_800),
        ("ar_SA.UTF-8", "العربية (السعودية)", 10_800),
        ("hi_IN.UTF-8", "हिन्दी (भारत)", 19_800),
        ("th_TH.UTF-8", "ภาษาไทย (ประเทศไทย)", 25_200),
        ("vi_VN.UTF-8", "Tiếng Việt (Việt Nam)", 25_200),
        ("nl_NL.UTF-8", "Nederlands (Nederland)", 3_600),
        ("sv_SE.UTF-8", "Svenska (Sverige)", 3_600),
        ("fi_FI.UTF-8", "Suomi (Suomi)", 3_600),
    ];
    for (locale, display_name, offset) in cases {
        assert_eq!(
            parse_locale_like(from_env_var(), locale)
                .unwrap()
                .to_string(),
            display_name
        );
        assert_eq!(
            parse_locale_like(from_env_var(), locale).unwrap().value(),
            offset
        );
    }
    assert!(parse_locale_like(from_env_var(), "short").is_err());
    assert!(parse_locale_like(from_env_var(), "en_US.ASCII").is_err());
    assert!(parse_locale_like(from_env_var(), "xx_XX.UTF-8").is_err());
    assert_eq!(default_like(from_env_var()).value(), 28_800);
}

#[test]
fn test_cold_thread_cache_paths() {
    let h1: thread::JoinHandle<()> = thread::spawn(|| {
        let ms1: u64 = millis();
        let ms2: u64 = millis();
        thread::sleep(Duration::from_millis(2));
        let ms3: u64 = millis();
        let ms4: u64 = millis();
        assert!(ms1 < 1_000);
        assert!(ms2 < 1_000);
        assert!(ms3 < 1_000);
        assert!(ms4 < 1_000);
    });
    let h2: thread::JoinHandle<()> = thread::spawn(|| {
        let y: u64 = year();
        let m: u64 = month();
        let d: u64 = day();
        assert!(y >= 2020);
        assert!((1..=12).contains(&m));
        assert!((1..=31).contains(&d));
    });
    let h3: thread::JoinHandle<()> = thread::spawn(|| {
        let d1: String = date();
        let d2: String = date();
        let d3: String = date();
        assert_eq!(d1.len(), 10);
        assert_eq!(d2.len(), 10);
        assert_eq!(d3.len(), 10);
    });
    let h4: thread::JoinHandle<()> = thread::spawn(|| {
        let g1: String = gmt();
        let g2: String = gmt();
        let g3: String = gmt();
        assert_eq!(g1.len(), 29);
        assert_eq!(g2.len(), 29);
        assert_eq!(g3.len(), 29);
    });
    let h5: thread::JoinHandle<()> = thread::spawn(|| {
        let c1: (u64, u64, u64, u64, u64, u64, u64, u64) = calculate_time();
        let c2: (u64, u64, u64, u64, u64, u64, u64, u64) = calculate_time();
        assert!(c1.0 >= 2020);
        assert!(c2.0 >= 2020);
    });
    h1.join().unwrap();
    h2.join().unwrap();
    h3.join().unwrap();
    h4.join().unwrap();
    h5.join().unwrap();
}
