use super::*;

#[test]
fn test_is_valid_id_number() {
    let valid: bool = ChineseIdCard::is_valid_id_number("110101202311012176");
    assert!(valid);
    let un_valid: bool = ChineseIdCard::is_invalid_id_number("110101202311012171");
    assert!(un_valid);
}

#[test]
fn test_id_edge_cases_and_utf8_safety() {
    assert!(ChineseIdCard::is_valid_id_number("11010519491231002X"));
    assert!(!ChineseIdCard::is_valid_id_number("11010519491231002x"));
    assert!(ChineseIdCard::is_valid_id_number(String::from(
        "11010519491231002X"
    )));
    assert!(!ChineseIdCard::is_valid_id_number("11010120231101217"));
    assert!(!ChineseIdCard::is_valid_id_number("1101012023110121760"));
    assert!(!ChineseIdCard::is_valid_id_number("11010a202311012176"));
    let utf8_18_bytes: &str = "你好你好你好";
    assert_eq!(utf8_18_bytes.len(), 18);
    assert!(!ChineseIdCard::is_valid_id_number(utf8_18_bytes));
    assert!(ChineseIdCard::is_invalid_id_number(utf8_18_bytes));
}

#[test]
fn test_all_input_types_and_digit_positions() {
    struct WrapStr<'a>(&'a str);
    impl fmt::Display for WrapStr<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.0)
        }
    }
    struct WrapStringRef<'a>(&'a String);
    impl fmt::Display for WrapStringRef<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.0)
        }
    }
    struct WrapCow<'a>(Cow<'a, str>);
    impl fmt::Display for WrapCow<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }
    assert!(!ChineseIdCard::is_valid_id_number("11010120a311012176"));
    assert!(!ChineseIdCard::is_valid_id_number("1101012023110121a6"));
    let owned: String = String::from("110101202311012176");
    assert!(ChineseIdCard::is_valid_id_number(&owned));
    assert!(ChineseIdCard::is_valid_id_number(Cow::Borrowed(
        "110101202311012176"
    )));
    let cow_owned: Cow<'_, str> = Cow::Owned(String::from("11010519491231002X"));
    assert!(ChineseIdCard::is_valid_id_number(cow_owned));
    assert!(ChineseIdCard::is_valid_id_number(WrapStr(
        "110101202311012176"
    )));
    assert!(ChineseIdCard::is_valid_id_number(WrapStringRef(&owned)));
    assert!(ChineseIdCard::is_valid_id_number(WrapCow(Cow::Borrowed(
        "110101202311012176"
    ))));
    assert!(ChineseIdCard::is_valid_id_number(110101202311012176u64));
    assert!(ChineseIdCard::is_valid_id_number(110101202311012176u128));
}

#[test]
fn test_id_card_compute_check_char_parse_and_mask() {
    assert_eq!(
        ChineseIdCard::compute_check_char("11010120231101217"),
        Some('6')
    );
    assert_eq!(
        ChineseIdCard::compute_check_char("11010519491231002"),
        Some('X')
    );
    assert_eq!(ChineseIdCard::compute_check_char("short"), None);
    assert_eq!(ChineseIdCard::compute_check_char("11010a20231101217"), None);
    let info_male: ChineseIdInfo = ChineseIdCard::parse("110101202311012176").unwrap();
    assert_eq!(info_male.region_code(), 110_101);
    assert_eq!(info_male.birth_year(), 2023);
    assert_eq!(info_male.birth_month(), 11);
    assert_eq!(info_male.birth_day(), 1);
    assert!(info_male.is_male());
    let info_female: ChineseIdInfo = ChineseIdCard::parse("11010519491231002X").unwrap();
    assert_eq!(info_female.birth_year(), 1949);
    assert_eq!(info_female.birth_month(), 12);
    assert_eq!(info_female.birth_day(), 31);
    assert!(!info_female.is_male());
    assert!(ChineseIdCard::parse("110101202311012171").is_none());
    let leap_prefix: &str = "11010120240229001";
    let leap_chk: char = ChineseIdCard::compute_check_char(leap_prefix).unwrap();
    let leap_id: String = format!("{leap_prefix}{leap_chk}");
    assert!(ChineseIdCard::parse(&leap_id).is_some());
    let bad_date_prefix: &str = "11010120230229001";
    let bad_chk: char = ChineseIdCard::compute_check_char(bad_date_prefix).unwrap();
    let bad_date_id: String = format!("{bad_date_prefix}{bad_chk}");
    assert!(ChineseIdCard::parse(&bad_date_id).is_none());
    let bad_mon_prefix: &str = "11010120231301001";
    let bad_mon_chk: char = ChineseIdCard::compute_check_char(bad_mon_prefix).unwrap();
    assert!(ChineseIdCard::parse(&format!("{bad_mon_prefix}{bad_mon_chk}")).is_none());
    let bad_yr_prefix: &str = "11010118000101001";
    let bad_yr_chk: char = ChineseIdCard::compute_check_char(bad_yr_prefix).unwrap();
    assert!(ChineseIdCard::parse(&format!("{bad_yr_prefix}{bad_yr_chk}")).is_none());
    let leap_2000_prefix: &str = "11010120000229001";
    let leap_2000_chk: char = ChineseIdCard::compute_check_char(leap_2000_prefix).unwrap();
    assert!(ChineseIdCard::parse(&format!("{leap_2000_prefix}{leap_2000_chk}")).is_some());
    let nonleap_1900_prefix: &str = "11010119000229001";
    let nonleap_1900_chk: char = ChineseIdCard::compute_check_char(nonleap_1900_prefix).unwrap();
    assert!(ChineseIdCard::parse(&format!("{nonleap_1900_prefix}{nonleap_1900_chk}")).is_none());
    let nonleap_2100_prefix: &str = "11010121000229001";
    let nonleap_2100_chk: char = ChineseIdCard::compute_check_char(nonleap_2100_prefix).unwrap();
    assert!(ChineseIdCard::parse(&format!("{nonleap_2100_prefix}{nonleap_2100_chk}")).is_none());
    let zero_day_prefix: &str = "11010120230500001";
    let zero_day_chk: char = ChineseIdCard::compute_check_char(zero_day_prefix).unwrap();
    assert!(ChineseIdCard::parse(&format!("{zero_day_prefix}{zero_day_chk}")).is_none());
    let zero_mon_prefix: &str = "11010120230001001";
    let zero_mon_chk: char = ChineseIdCard::compute_check_char(zero_mon_prefix).unwrap();
    assert!(ChineseIdCard::parse(&format!("{zero_mon_prefix}{zero_mon_chk}")).is_none());
    let future_yr_prefix: &str = "11010122000101001";
    let future_yr_chk: char = ChineseIdCard::compute_check_char(future_yr_prefix).unwrap();
    assert!(ChineseIdCard::parse(&format!("{future_yr_prefix}{future_yr_chk}")).is_none());
    assert_eq!(
        ChineseIdCard::mask("110101202311012176").as_deref(),
        Some("110101********2176")
    );
    assert_eq!(ChineseIdCard::mask("invalid"), None);
    let mut mask_buf: String = String::new();
    assert!(ChineseIdCard::mask_into(
        "110101202311012176",
        &mut mask_buf
    ));
    assert_eq!(mask_buf, "110101********2176");
    assert!(ChineseIdCard::mask_into(
        "11010519491231002X",
        &mut mask_buf
    ));
    assert_eq!(mask_buf, "110105********002X");
    assert!(!ChineseIdCard::mask_into("invalid", &mut mask_buf));
    assert!(mask_buf.is_empty());
}

#[test]
fn test_chinese_id_parse_and_mask_benchmark() {
    let ids: [&str; 4] = [
        "110101202311012176",
        "11010519491231002X",
        "110101202402290012",
        "110101200002290011",
    ];
    let iters: usize = 100_000;
    let t0: Instant = Instant::now();
    let mut sum: u64 = 0;
    let mut i: usize = 0;
    while i < iters {
        if let Some(info) = ChineseIdCard::parse(black_box(ids[i & 3])) {
            sum += u64::from(info.region_code());
        }
        i += 1;
    }
    let parse_ns: f64 = t0.elapsed().as_nanos() as f64 / iters as f64;
    let t1: Instant = Instant::now();
    let mut mlen: usize = 0;
    let mut j: usize = 0;
    while j < iters {
        if let Some(masked) = ChineseIdCard::mask(black_box(ids[j & 1])) {
            mlen += masked.len();
        }
        j += 1;
    }
    let mask_ns: f64 = t1.elapsed().as_nanos() as f64 / iters as f64;
    let mut reuse: String = String::with_capacity(18);
    let t2: Instant = Instant::now();
    let mut ilen: usize = 0;
    let mut k: usize = 0;
    while k < iters {
        if ChineseIdCard::mask_into(black_box(ids[k & 1]), &mut reuse) {
            ilen += reuse.len();
        }
        k += 1;
    }
    let mask_into_ns: f64 = t2.elapsed().as_nanos() as f64 / iters as f64;
    assert!(sum > 0 && mlen > 0 && ilen > 0);
    println!(
        "[bench chinese-id] parse={parse_ns:.2}ns/op mask={mask_ns:.2}ns/op mask_into={mask_into_ns:.2}ns/op"
    );
}
