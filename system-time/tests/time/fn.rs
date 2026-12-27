use super::*;

#[test]
fn test_lang() {
    println!("test_lang: {}", Lang::from_env_var());
}

#[test]
fn test_now_time() {
    println!("test_now_time: {}", SystemClock::time());
}

#[test]
fn test_methods() {
    println!("Current Time: {}", SystemClock::time());
    println!("Current Date: {}", SystemClock::date());
    println!("GMT Date: {}", SystemClock::gmt());
    println!("Timestamp (s): {}", SystemClock::timestamp());
    println!("Timestamp (ms): {}", SystemClock::timestamp_millis());
    println!("Timestamp (μs): {}", SystemClock::timestamp_micros());
    println!("Current Year: {}", SystemClock::year());
    println!("Current Month: {}", SystemClock::month());
    println!("Current Day: {}", SystemClock::day());
    println!("Current Hour: {}", SystemClock::hour());
    println!("Current Minute: {}", SystemClock::minute());
    println!("Current Second: {}", SystemClock::second());
    println!("Current Millis: {}", SystemClock::millis());
    println!("Current Micros: {}", SystemClock::micros());
    println!("Is Leap Year (1949): {}", SystemClock::is_leap_year(1949));
    println!(
        "Calculate Current Time: {:?}",
        SystemClock::calculate_time()
    );
    println!(
        "Compute Date (10000 days): {:?}",
        SystemClock::compute_date(10000)
    );
    println!("Current Time with Millis: {}", SystemClock::time_millis());
    println!("Current Time with Micros: {}", SystemClock::time_micros());
}

#[test]
fn test_compute_date_and_leap_year_vectors() {
    assert_eq!(SystemClock::compute_date(0), (1970, 1, 1));
    assert_eq!(SystemClock::compute_date(789), (1972, 2, 29));
    assert_eq!(SystemClock::compute_date(10000), (1997, 5, 19));
    assert_eq!(SystemClock::compute_date(11016), (2000, 2, 29));
    assert_eq!(SystemClock::compute_date(20786), (2026, 11, 29));
    assert_eq!(SystemClock::compute_date(47540), (2100, 2, 28));
    assert_eq!(SystemClock::compute_date(47541), (2100, 3, 1));
    assert_eq!(SystemClock::compute_date(157113), (2400, 2, 29));
    assert!(!SystemClock::is_leap_year(1900));
    assert!(!SystemClock::is_leap_year(1970));
    assert!(SystemClock::is_leap_year(1972));
    assert!(SystemClock::is_leap_year(2000));
    assert!(SystemClock::is_leap_year(2024));
    assert!(!SystemClock::is_leap_year(2100));
    assert!(SystemClock::is_leap_year(2400));
}

#[test]
fn test_formatted_time_shapes() {
    let d: String = SystemClock::date();
    assert_eq!(d.len(), 10);
    assert_eq!(&d[4..5], "-");
    assert_eq!(&d[7..8], "-");
    let t: String = SystemClock::time();
    assert_eq!(t.len(), 19);
    assert_eq!(&t[10..11], " ");
    assert_eq!(&t[13..14], ":");
    assert_eq!(&t[16..17], ":");
    let tm: String = SystemClock::time_millis();
    assert_eq!(tm.len(), 23);
    assert_eq!(&tm[19..20], ".");
    let tu: String = SystemClock::time_micros();
    assert_eq!(tu.len(), 26);
    assert_eq!(&tu[19..20], ".");
    let g: String = SystemClock::gmt();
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
            parse_locale_like(Lang::from_env_var(), locale)
                .unwrap()
                .to_string(),
            display_name
        );
        assert_eq!(
            parse_locale_like(Lang::from_env_var(), locale)
                .unwrap()
                .value(),
            offset
        );
    }
    assert!(parse_locale_like(Lang::from_env_var(), "short").is_err());
    assert!(parse_locale_like(Lang::from_env_var(), "en_US.ASCII").is_err());
    assert!(parse_locale_like(Lang::from_env_var(), "xx_XX.UTF-8").is_err());
    assert_eq!(default_like(Lang::from_env_var()).value(), 28_800);
}

#[test]
fn test_cold_thread_cache_paths() {
    let h1: thread::JoinHandle<()> = thread::spawn(|| {
        let ms1: u64 = SystemClock::millis();
        let ms2: u64 = SystemClock::millis();
        thread::sleep(Duration::from_millis(2));
        let ms3: u64 = SystemClock::millis();
        thread::sleep(Duration::from_millis(2));
        let ms4: u64 = SystemClock::millis();
        assert!(ms1 < 1_000);
        assert!(ms2 < 1_000);
        assert!(ms3 < 1_000);
        assert!(ms4 < 1_000);
    });
    let h2: thread::JoinHandle<()> = thread::spawn(|| {
        let y: u64 = SystemClock::year();
        let m: u64 = SystemClock::month();
        let d: u64 = SystemClock::day();
        assert!(y >= 2020);
        assert!((1..=12).contains(&m));
        assert!((1..=31).contains(&d));
    });
    let h3: thread::JoinHandle<()> = thread::spawn(|| {
        let d1: String = SystemClock::date();
        let d2: String = SystemClock::date();
        let d3: String = SystemClock::date();
        assert_eq!(d1.len(), 10);
        assert_eq!(d2.len(), 10);
        assert_eq!(d3.len(), 10);
    });
    let h4: thread::JoinHandle<()> = thread::spawn(|| {
        let g1: String = SystemClock::gmt();
        let g2: String = SystemClock::gmt();
        let g3: String = SystemClock::gmt();
        assert_eq!(g1.len(), 29);
        assert_eq!(g2.len(), 29);
        assert_eq!(g3.len(), 29);
    });
    let h5: thread::JoinHandle<()> = thread::spawn(|| {
        let c1: (u64, u64, u64, u64, u64, u64, u64, u64) = SystemClock::calculate_time();
        thread::sleep(Duration::from_millis(2));
        let c2: (u64, u64, u64, u64, u64, u64, u64, u64) = SystemClock::calculate_time();
        let c3: (u64, u64, u64, u64, u64, u64, u64, u64) = SystemClock::calculate_time();
        let c4: (u64, u64, u64, u64, u64, u64, u64, u64) = SystemClock::calculate_time();
        assert!(c1.0 >= 2020);
        assert!(c2.0 >= 2020);
        assert!(c3.0 >= 2020);
        assert!(c4.0 >= 2020);
    });
    h1.join().unwrap();
    h2.join().unwrap();
    h3.join().unwrap();
    h4.join().unwrap();
    h5.join().unwrap();
}

#[test]
fn test_zero_alloc_bytes_format_and_benchmark() {
    let db: [u8; 10] = SystemClock::date_bytes();
    assert_eq!(db[4], b'-');
    assert_eq!(db[7], b'-');
    let tb: [u8; 19] = SystemClock::time_bytes();
    assert_eq!(tb[10], b' ');
    assert_eq!(tb[13], b':');
    assert_eq!(tb[16], b':');
    let gb: [u8; 29] = SystemClock::gmt_bytes();
    assert_eq!(&gb[25..29], b" GMT");
    let tmb: [u8; 23] = SystemClock::time_millis_bytes();
    assert_eq!(tmb[19], b'.');
    let tub: [u8; 26] = SystemClock::time_micros_bytes();
    assert_eq!(tub[19], b'.');
    let mut gmt_dst: [u8; 29] = [0u8; 29];
    SystemClock::write_gmt_into(&mut gmt_dst);
    assert_eq!(&gmt_dst[25..29], b" GMT");
    let mut rfc_dst: [u8; 20] = [0u8; 20];
    SystemClock::write_rfc3339_into(&mut rfc_dst);
    let rfc_arr: [u8; 20] = SystemClock::rfc3339_bytes();
    let rfc_str: String = SystemClock::rfc3339();
    assert_eq!(rfc_dst[10], b'T');
    assert_eq!(rfc_dst[19], b'Z');
    assert_eq!(rfc_arr[10], b'T');
    assert_eq!(rfc_arr[19], b'Z');
    assert_eq!(rfc_str.len(), 20);
    assert!(rfc_str.ends_with('Z'));
    let mut rfc_us_dst: [u8; 27] = [0u8; 27];
    SystemClock::write_rfc3339_micros_into(&mut rfc_us_dst);
    let rfc_us_arr: [u8; 27] = SystemClock::rfc3339_micros_bytes();
    let rfc_us_str: String = SystemClock::rfc3339_micros();
    assert_eq!(rfc_us_dst[10], b'T');
    assert_eq!(rfc_us_dst[19], b'.');
    assert_eq!(rfc_us_dst[26], b'Z');
    assert_eq!(rfc_us_arr[10], b'T');
    assert_eq!(rfc_us_arr[19], b'.');
    assert_eq!(rfc_us_arr[26], b'Z');
    assert_eq!(rfc_us_str.len(), 27);
    assert!(rfc_us_str.ends_with('Z'));
    thread::sleep(Duration::from_millis(2));
    let rfc_us_after: [u8; 27] = SystemClock::rfc3339_micros_bytes();
    assert_eq!(rfc_us_after[26], b'Z');
    for _ in 0..64 {
        let hit: [u8; 27] = SystemClock::rfc3339_micros_bytes();
        assert_eq!(hit[26], b'Z');
    }
    let mut date_dst: [u8; 10] = [0u8; 10];
    SystemClock::write_date_into(&mut date_dst);
    assert_eq!(date_dst[4], b'-');
    assert_eq!(date_dst[7], b'-');
    let mut time_dst: [u8; 19] = [0u8; 19];
    SystemClock::write_time_into(&mut time_dst);
    assert_eq!(time_dst[10], b' ');
    let mut millis_dst: [u8; 23] = [0u8; 23];
    SystemClock::write_time_millis_into(&mut millis_dst);
    assert_eq!(millis_dst[19], b'.');
    let mut micros_dst: [u8; 26] = [0u8; 26];
    SystemClock::write_time_micros_into(&mut micros_dst);
    assert_eq!(micros_dst[19], b'.');
    let iters: usize = 500_000;
    let start_str: Instant = Instant::now();
    let mut acc: usize = 0;
    for _ in 0..iters {
        let s: String = black_box(SystemClock::gmt());
        acc = acc.wrapping_add(s.as_bytes()[0] as usize);
    }
    let gmt_str_ns: f64 = start_str.elapsed().as_nanos() as f64 / iters as f64;
    let start_bytes: Instant = Instant::now();
    for _ in 0..iters {
        let b: [u8; 29] = black_box(SystemClock::gmt_bytes());
        acc = acc.wrapping_add(b[0] as usize);
    }
    let gmt_bytes_ns: f64 = start_bytes.elapsed().as_nanos() as f64 / iters as f64;
    let start_us_str: Instant = Instant::now();
    for _ in 0..iters {
        let s: String = black_box(SystemClock::time_micros());
        acc = acc.wrapping_add(s.as_bytes()[25] as usize);
    }
    let micros_str_ns: f64 = start_us_str.elapsed().as_nanos() as f64 / iters as f64;
    let start_us_bytes: Instant = Instant::now();
    for _ in 0..iters {
        let b: [u8; 26] = black_box(SystemClock::time_micros_bytes());
        acc = acc.wrapping_add(b[25] as usize);
    }
    let micros_bytes_ns: f64 = start_us_bytes.elapsed().as_nanos() as f64 / iters as f64;
    let start_rfc: Instant = Instant::now();
    for _ in 0..iters {
        let s: String = black_box(SystemClock::rfc3339());
        acc = acc.wrapping_add(s.as_bytes()[0] as usize);
    }
    let rfc_str_ns: f64 = start_rfc.elapsed().as_nanos() as f64 / iters as f64;
    let start_rfc_bytes: Instant = Instant::now();
    for _ in 0..iters {
        let b: [u8; 20] = black_box(SystemClock::rfc3339_bytes());
        acc = acc.wrapping_add(b[0] as usize);
    }
    let rfc_bytes_ns: f64 = start_rfc_bytes.elapsed().as_nanos() as f64 / iters as f64;
    let start_ms_bytes: Instant = Instant::now();
    for _ in 0..iters {
        let b: [u8; 23] = black_box(SystemClock::time_millis_bytes());
        acc = acc.wrapping_add(b[22] as usize);
    }
    let millis_bytes_ns: f64 = start_ms_bytes.elapsed().as_nanos() as f64 / iters as f64;
    black_box(acc);
    println!(
        "[bench system-time] gmt_string={gmt_str_ns:.2}ns/op gmt_bytes={gmt_bytes_ns:.2}ns/op rfc3339_string={rfc_str_ns:.2}ns/op rfc3339_bytes={rfc_bytes_ns:.2}ns/op time_millis_bytes={millis_bytes_ns:.2}ns/op time_micros_string={micros_str_ns:.2}ns/op time_micros_bytes={micros_bytes_ns:.2}ns/op"
    );
}

#[test]
fn test_unix_utc_timestamp_accessors_consistency() {
    let secs: u64 = SystemClock::unix_secs();
    let millis: u64 = SystemClock::unix_millis();
    let micros: u64 = SystemClock::unix_micros();
    let nanos: u64 = SystemClock::unix_nanos();
    let secs_after: u64 = SystemClock::unix_secs();
    assert!(secs > 1_500_000_000);
    assert!(millis / 1_000 >= secs && millis / 1_000 <= secs_after + 1);
    assert!(micros / 1_000_000 >= secs && micros / 1_000_000 <= secs_after + 1);
    assert!(nanos / 1_000_000_000 >= secs && nanos / 1_000_000_000 <= secs_after + 1);
    assert!(micros * 1_000 <= nanos + 100_000_000);
    let rfc_us: [u8; 27] = SystemClock::rfc3339_micros_bytes();
    assert_eq!(rfc_us[10], b'T');
    assert_eq!(rfc_us[19], b'.');
    assert_eq!(rfc_us[26], b'Z');
    assert!(rfc_us[20..26].iter().all(|b: &u8| b.is_ascii_digit()));
    thread::sleep(Duration::from_millis(2));
    let nanos_calib_1: u64 = SystemClock::unix_nanos();
    let nanos_calib_2: u64 = SystemClock::unix_nanos();
    assert!(nanos_calib_2 >= nanos_calib_1);
}

#[test]
fn test_compute_date_large_and_cold_unix_micros() {
    let boundary_fast: (u64, u64, u64) = SystemClock::compute_date(1_000_000_000);
    let boundary_large: (u64, u64, u64) = SystemClock::compute_date(1_000_000_001);
    assert_eq!(boundary_fast.0, boundary_large.0);
    assert!(boundary_large.0 > 2_700_000);
    let far_future: (u64, u64, u64) = SystemClock::compute_date(2_000_000_000);
    assert!(far_future.0 > 5_400_000);
    assert!((1..=12).contains(&far_future.1));
    assert!((1..=31).contains(&far_future.2));
    let handle: thread::JoinHandle<()> = thread::spawn(|| {
        let u1: u64 = SystemClock::unix_micros();
        let u2: u64 = SystemClock::unix_micros();
        thread::sleep(Duration::from_millis(2));
        let u3: u64 = SystemClock::unix_micros();
        let m1: u64 = SystemClock::timestamp_millis();
        let m2: u64 = SystemClock::timestamp_micros();
        assert!(u1 > 1_500_000_000_000_000);
        assert!(u2 >= u1);
        assert!(u3 >= u2);
        assert!(m1 > 1_500_000_000_000);
        assert!(m2 > 1_500_000_000_000_000);
    });
    handle.join().unwrap();
}

#[test]
fn test_wave26_compute_date_neri_schneider_boundaries() {
    assert_eq!(SystemClock::compute_date(0), (1970, 1, 1));
    assert_eq!(SystemClock::compute_date(789), (1972, 2, 29));
    assert_eq!(SystemClock::compute_date(11_016), (2000, 2, 29));
    assert_eq!(SystemClock::compute_date(19_782), (2024, 2, 29));
    assert_eq!(SystemClock::compute_date(47_540), (2100, 2, 28));
    assert_eq!(SystemClock::compute_date(47_541), (2100, 3, 1));
    assert_eq!(SystemClock::compute_date(157_113), (2400, 2, 29));
    let d_hi_ext: (u64, u64, u64) = SystemClock::compute_date(1_000_000_000);
    let d_lo_large: (u64, u64, u64) = SystemClock::compute_date(1_000_000_001);
    assert_eq!(d_hi_ext.0, d_lo_large.0);
    assert_eq!(d_hi_ext.1, d_lo_large.1);
    assert_eq!(d_hi_ext.2 + 1, d_lo_large.2);
}

#[test]
fn test_wave29_hw_clock_bias_refresh_coverage() {
    let h: thread::JoinHandle<()> = thread::spawn(|| {
        let m0: [u8; 23] = SystemClock::time_millis_bytes();
        assert_eq!(m0[19], b'.');
        thread::sleep(Duration::from_millis(2));
        let m1: [u8; 23] = SystemClock::time_millis_bytes();
        assert_eq!(m1[19], b'.');
        let u0: [u8; 26] = SystemClock::time_micros_bytes();
        assert_eq!(u0[19], b'.');
        thread::sleep(Duration::from_millis(1));
        let u1: [u8; 26] = SystemClock::time_micros_bytes();
        assert_eq!(u1[19], b'.');
        let r0: [u8; 27] = SystemClock::rfc3339_micros_bytes();
        assert_eq!(r0[26], b'Z');
        thread::sleep(Duration::from_millis(1));
        let r1: [u8; 27] = SystemClock::rfc3339_micros_bytes();
        assert_eq!(r1[26], b'Z');
    });
    h.join().unwrap();
}
