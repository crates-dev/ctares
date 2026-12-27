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
    let mut batch_strs: Vec<&str> = Vec::with_capacity(256);
    let mut batch_fixed: Vec<[u8; 18]> = Vec::with_capacity(256);
    let mut bi: usize = 0;
    while bi < 256 {
        let s: &str = ids[bi & 3];
        batch_strs.push(s);
        let mut arr: [u8; 18] = [0u8; 18];
        arr.copy_from_slice(s.as_bytes());
        batch_fixed.push(arr);
        bi += 1;
    }
    let mut out_bools: Vec<bool> = Vec::with_capacity(256);
    let b_iters: usize = 20_000;
    let t3: Instant = Instant::now();
    let mut b_cnt: usize = 0;
    let mut b_i: usize = 0;
    while b_i < b_iters {
        ChineseIdCard::validate_batch_into(black_box(&batch_strs), &mut out_bools);
        b_cnt += usize::from(out_bools[0]);
        b_i += 1;
    }
    let batch_per_id_ns: f64 = t3.elapsed().as_nanos() as f64 / (b_iters * 256) as f64;
    let t4: Instant = Instant::now();
    let mut f_i: usize = 0;
    while f_i < b_iters {
        ChineseIdCard::validate_fixed_batch_into(black_box(&batch_fixed), &mut out_bools);
        b_cnt += usize::from(out_bools[0]);
        f_i += 1;
    }
    let fixed_per_id_ns: f64 = t4.elapsed().as_nanos() as f64 / (b_iters * 256) as f64;
    let t5: Instant = Instant::now();
    let mut s_i: usize = 0;
    while s_i < b_iters {
        out_bools.clear();
        for &s in black_box(&batch_strs) {
            out_bools.push(ChineseIdCard::is_valid_id_number(s));
        }
        b_cnt += usize::from(out_bools[0]);
        s_i += 1;
    }
    let scalar_per_id_ns: f64 = t5.elapsed().as_nanos() as f64 / (b_iters * 256) as f64;
    let mut out_parsed: Vec<Option<ChineseIdInfo>> = Vec::with_capacity(256);
    let t6: Instant = Instant::now();
    let mut p_i: usize = 0;
    while p_i < b_iters {
        ChineseIdCard::parse_batch_into(black_box(&batch_strs), &mut out_parsed);
        b_cnt += usize::from(out_parsed[0].is_some());
        p_i += 1;
    }
    let parse_batch_per_id_ns: f64 = t6.elapsed().as_nanos() as f64 / (b_iters * 256) as f64;
    let t7: Instant = Instant::now();
    let mut pf_i: usize = 0;
    while pf_i < b_iters {
        ChineseIdCard::parse_fixed_batch_into(black_box(&batch_fixed), &mut out_parsed);
        b_cnt += usize::from(out_parsed[0].is_some());
        pf_i += 1;
    }
    let parse_fixed_per_id_ns: f64 = t7.elapsed().as_nanos() as f64 / (b_iters * 256) as f64;
    assert!(b_cnt > 0);
    println!(
        "[bench chinese-id] parse={parse_ns:.2}ns/op mask={mask_ns:.2}ns/op mask_into={mask_into_ns:.2}ns/op single={scalar_per_id_ns:.2}ns/id batch={batch_per_id_ns:.2}ns/id fixed_batch={fixed_per_id_ns:.2}ns/id parse_batch={parse_batch_per_id_ns:.2}ns/id parse_fixed={parse_fixed_per_id_ns:.2}ns/id"
    );
}

#[test]
fn test_validate_batch_and_fixed_batch_edge_cases() {
    let mut out: Vec<bool> = vec![true, false];
    ChineseIdCard::validate_batch_into(&[], &mut out);
    assert!(out.is_empty());
    ChineseIdCard::validate_fixed_batch_into(&[], &mut out);
    assert!(out.is_empty());
    let leap_id: String = format!(
        "11010120240229001{}",
        ChineseIdCard::compute_check_char("11010120240229001").unwrap()
    );
    let y2k_id: String = format!(
        "11010120000229001{}",
        ChineseIdCard::compute_check_char("11010120000229001").unwrap()
    );
    let mixed: [&str; 10] = [
        "110101202311012176",
        "11010519491231002X",
        "110101202311012171",
        "11010a202311012176",
        "short",
        "1101012023110121a6",
        &leap_id,
        &y2k_id,
        "110101202311012176",
        "too_short",
    ];
    ChineseIdCard::validate_batch_into(&mixed, &mut out);
    assert_eq!(
        out,
        vec![
            true, true, false, false, false, false, true, true, true, false
        ]
    );
    let mut leap_arr: [u8; 18] = [0u8; 18];
    leap_arr.copy_from_slice(leap_id.as_bytes());
    let fixed: [[u8; 18]; 6] = [
        *b"110101202311012176",
        *b"11010519491231002X",
        *b"110101202311012171",
        *b"11010a202311012176",
        *b"1101012023110121a6",
        leap_arr,
    ];
    ChineseIdCard::validate_fixed_batch_into(&fixed, &mut out);
    assert_eq!(out, vec![true, true, false, false, false, true]);
}

#[test]
fn test_parse_batch_and_fixed_batch_comprehensive() {
    let mut out: Vec<Option<ChineseIdInfo>> = vec![ChineseIdCard::parse("110101202311012176")];
    ChineseIdCard::parse_batch_into(&[], &mut out);
    assert!(out.is_empty());
    ChineseIdCard::parse_fixed_batch_into(&[], &mut out);
    assert!(out.is_empty());
    fn make_id(prefix: &str) -> String {
        let chk: char = ChineseIdCard::compute_check_char(prefix).unwrap();
        format!("{prefix}{chk}")
    }
    let leap_2024: String = make_id("11010120240229001");
    let leap_2000: String = make_id("11010120000229002");
    let nonleap_2023: String = make_id("11010120230229001");
    let nonleap_1900: String = make_id("11010119000229001");
    let nonleap_2100: String = make_id("11010121000229001");
    let bad_mon_0: String = make_id("11010120230001001");
    let bad_mon_13: String = make_id("11010120231301001");
    let bad_day_0: String = make_id("11010120230500001");
    let bad_yr_low: String = make_id("11010118990101001");
    let bad_yr_hi: String = make_id("11010121010101001");
    let candidates: [&str; 17] = [
        "110101202311012176",
        "11010519491231002X",
        &leap_2024,
        &leap_2000,
        &nonleap_2023,
        &nonleap_1900,
        &nonleap_2100,
        &bad_mon_0,
        &bad_mon_13,
        &bad_day_0,
        &bad_yr_low,
        &bad_yr_hi,
        "110101202311012171",
        "11010a202311012176",
        "1101012023110121a6",
        "short",
        "110101202311012176",
    ];
    ChineseIdCard::parse_batch_into(&candidates, &mut out);
    assert_eq!(out.len(), candidates.len());
    for (idx, &cand) in candidates.iter().enumerate() {
        assert_eq!(out[idx], ChineseIdCard::parse(cand));
    }
    let mut fixed: Vec<[u8; 18]> = Vec::new();
    for &cand in &candidates {
        if cand.len() == 18 {
            let mut arr: [u8; 18] = [0u8; 18];
            arr.copy_from_slice(cand.as_bytes());
            fixed.push(arr);
        }
    }
    ChineseIdCard::parse_fixed_batch_into(&fixed, &mut out);
    assert_eq!(out.len(), fixed.len());
    for (idx, arr) in fixed.iter().enumerate() {
        let s: &str = from_utf8(arr).unwrap();
        assert_eq!(out[idx], ChineseIdCard::parse(s));
    }
    let fixed_short: [[u8; 18]; 5] = [
        *b"110101202311012176",
        *b"11010519491231002X",
        *b"110101202311012176",
        *b"11010519491231002X",
        *b"110101202311012171",
    ];
    ChineseIdCard::parse_fixed_batch_into(&fixed_short, &mut out);
    assert_eq!(out[0], ChineseIdCard::parse("110101202311012176"));
    assert_eq!(out[1], ChineseIdCard::parse("11010519491231002X"));
    assert_eq!(out[4], None);
    let dbg_str: String = format!("{:?}", out[0].unwrap());
    assert!(dbg_str.contains("region_code"));
    assert!(dbg_str.contains("birth_year"));
    let pos0_short: [&str; 4] = [
        "s",
        "110101202311012176",
        "110101202311012176",
        "110101202311012176",
    ];
    let pos1_short: [&str; 4] = [
        "110101202311012176",
        "s",
        "110101202311012176",
        "110101202311012176",
    ];
    let pos2_short: [&str; 4] = [
        "110101202311012176",
        "110101202311012176",
        "s",
        "110101202311012176",
    ];
    let pos3_short: [&str; 4] = [
        "110101202311012176",
        "110101202311012176",
        "110101202311012176",
        "s",
    ];
    let tail_edges: [&str; 3] = [&bad_mon_0, &bad_day_0, "short"];
    let slow_edges: [&str; 4] = ["11010a202311012176", &bad_mon_0, &bad_day_0, &bad_yr_low];
    for grp in [
        &pos0_short[..],
        &pos1_short[..],
        &pos2_short[..],
        &pos3_short[..],
        &tail_edges[..],
        &slow_edges[..],
    ] {
        ChineseIdCard::parse_batch_into(grp, &mut out);
        assert_eq!(out.len(), grp.len());
        for (idx, &cand) in grp.iter().enumerate() {
            assert_eq!(out[idx], ChineseIdCard::parse(cand));
        }
    }
    let slow_8: [&str; 8] = [
        "110101202311012176",
        "11010519491231002X",
        "11010a202311012176",
        &leap_2024,
        &nonleap_1900,
        &bad_mon_0,
        "1101012023110121a6",
        &leap_2000,
    ];
    let short_in_8: [&str; 8] = [
        "110101202311012176",
        "11010519491231002X",
        "short",
        &leap_2024,
        &nonleap_2100,
        &bad_day_0,
        &bad_yr_hi,
        "110101202311012176",
    ];
    let twelve_valid: [&str; 12] = [
        "110101202311012176",
        "11010519491231002X",
        &leap_2024,
        &leap_2000,
        &nonleap_2023,
        &nonleap_1900,
        &nonleap_2100,
        &bad_mon_13,
        "110101202311012176",
        "11010519491231002X",
        &leap_2024,
        &bad_yr_low,
    ];
    for grp in [&slow_8[..], &short_in_8[..], &twelve_valid[..]] {
        ChineseIdCard::parse_batch_into(grp, &mut out);
        assert_eq!(out.len(), grp.len());
        for (idx, &cand) in grp.iter().enumerate() {
            assert_eq!(out[idx], ChineseIdCard::parse(cand));
        }
    }
    let mut fixed_13: Vec<[u8; 18]> = Vec::with_capacity(13);
    for &cand in &twelve_valid {
        let mut arr: [u8; 18] = [0u8; 18];
        arr.copy_from_slice(cand.as_bytes());
        fixed_13.push(arr);
    }
    fixed_13.push(*b"110101202311012176");
    ChineseIdCard::parse_fixed_batch_into(&fixed_13, &mut out);
    assert_eq!(out.len(), fixed_13.len());
    for (idx, arr) in fixed_13.iter().enumerate() {
        assert_eq!(out[idx], ChineseIdCard::parse(from_utf8(arr).unwrap()));
    }
}

#[test]
fn test_mask_batch_and_fixed_batch_comprehensive() {
    let mut masked: Vec<[u8; 18]> = Vec::new();
    let mut valid: Vec<bool> = Vec::new();
    ChineseIdCard::mask_batch_into(&[], &mut masked, &mut valid);
    assert!(masked.is_empty());
    assert!(valid.is_empty());
    ChineseIdCard::mask_fixed_batch_into(&[], &mut masked, &mut valid);
    assert!(masked.is_empty());
    assert!(valid.is_empty());
    let sample_ids: [&str; 19] = [
        "110101202311012176",
        "11010519491231002X",
        "110101202311012171",
        "11010a202311012176",
        "1101012023110121a6",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "short",
        "110101202311012176",
        "11010519491231002X",
    ];
    ChineseIdCard::mask_batch_into(&sample_ids, &mut masked, &mut valid);
    assert_eq!(masked.len(), sample_ids.len());
    assert_eq!(valid.len(), sample_ids.len());
    for (idx, &cand) in sample_ids.iter().enumerate() {
        match ChineseIdCard::mask(cand) {
            Some(expected) => {
                assert!(valid[idx]);
                assert_eq!(&masked[idx][..], expected.as_bytes());
            }
            None => {
                assert!(!valid[idx]);
            }
        }
    }
    let mut fixed_18: Vec<[u8; 18]> = Vec::new();
    for &cand in &sample_ids {
        if cand.len() == 18 {
            let mut arr: [u8; 18] = [0u8; 18];
            arr.copy_from_slice(cand.as_bytes());
            fixed_18.push(arr);
        }
    }
    ChineseIdCard::mask_fixed_batch_into(&fixed_18, &mut masked, &mut valid);
    assert_eq!(masked.len(), fixed_18.len());
    assert_eq!(valid.len(), fixed_18.len());
    for (idx, arr) in fixed_18.iter().enumerate() {
        let s: &str = from_utf8(arr).unwrap();
        match ChineseIdCard::mask(s) {
            Some(expected) => {
                assert!(valid[idx]);
                assert_eq!(&masked[idx][..], expected.as_bytes());
            }
            None => {
                assert!(!valid[idx]);
            }
        }
    }
    let all_valid_17: [[u8; 18]; 17] = [*b"110101202311012176"; 17];
    ChineseIdCard::mask_fixed_batch_into(&all_valid_17, &mut masked, &mut valid);
    assert_eq!(valid, vec![true; 17]);
    assert!(masked.iter().all(|m: &[u8; 18]| m == b"110101********2176"));
    let mut val_out: Vec<bool> = Vec::new();
    ChineseIdCard::validate_fixed_batch_into(&all_valid_17, &mut val_out);
    assert_eq!(val_out, vec![true; 17]);
    let all_valid_str: [&str; 17] = ["110101202311012176"; 17];
    ChineseIdCard::validate_batch_into(&all_valid_str, &mut val_out);
    assert_eq!(val_out, vec![true; 17]);
    let short_in_8_mask: [&str; 8] = [
        "110101202311012176",
        "11010519491231002X",
        "short",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
    ];
    ChineseIdCard::mask_batch_into(&short_in_8_mask, &mut masked, &mut valid);
    assert_eq!(valid, vec![true, true, false, true, true, true, true, true]);
    assert_eq!(&masked[0][..], b"110101********2176");
    let bad_in_4_mask: [&str; 4] = [
        "110101202311012176",
        "short",
        "11010a202311012176",
        "11010519491231002X",
    ];
    ChineseIdCard::mask_batch_into(&bad_in_4_mask, &mut masked, &mut valid);
    assert_eq!(valid, vec![true, false, false, true]);
    assert_eq!(&masked[3][..], b"110105********002X");
    let bad_fixed_8: [[u8; 18]; 8] = [
        *b"110101202311012176",
        *b"11010a202311012176",
        *b"11010519491231002X",
        *b"1101012023110121a6",
        *b"110101202311012171",
        *b"110101202311012176",
        *b"11010519491231002X",
        *b"110101202311012176",
    ];
    ChineseIdCard::validate_fixed_batch_into(&bad_fixed_8, &mut val_out);
    assert_eq!(
        val_out,
        vec![true, false, true, false, false, true, true, true]
    );
    ChineseIdCard::mask_fixed_batch_into(&bad_fixed_8, &mut masked, &mut valid);
    assert_eq!(
        valid,
        vec![true, false, true, false, false, true, true, true]
    );
    let mut parsed_17: Vec<Option<ChineseIdInfo>> = Vec::new();
    ChineseIdCard::parse_fixed_batch_into(&all_valid_17, &mut parsed_17);
    assert_eq!(parsed_17.len(), 17);
    assert!(
        parsed_17
            .iter()
            .all(|p: &Option<ChineseIdInfo>| p.is_some())
    );
    let twelve_str: [&str; 12] = ["110101202311012176"; 12];
    ChineseIdCard::validate_batch_into(&twelve_str, &mut val_out);
    assert_eq!(val_out, vec![true; 12]);
}

#[test]
fn test_fixed_batch_16way_neon_all_branches() {
    let mut valid_25: Vec<[u8; 18]> = vec![*b"110101202311012176"; 25];
    valid_25[1] = *b"11010519491231002X";
    valid_25[17] = *b"11010519491231002X";
    let mut val_out: Vec<bool> = Vec::new();
    let mut parse_out: Vec<Option<ChineseIdInfo>> = Vec::new();
    ChineseIdCard::validate_fixed_batch_into(&valid_25, &mut val_out);
    assert_eq!(val_out, vec![true; 25]);
    ChineseIdCard::parse_fixed_batch_into(&valid_25, &mut parse_out);
    assert_eq!(parse_out.len(), 25);
    assert!(
        parse_out
            .iter()
            .all(|item: &Option<ChineseIdInfo>| item.is_some())
    );
    let mut mixed_digits_16: [[u8; 18]; 16] = [*b"110101202311012176"; 16];
    mixed_digits_16[3] = *b"110101202311012171";
    mixed_digits_16[11] = *b"110101202302292170";
    ChineseIdCard::validate_fixed_batch_into(&mixed_digits_16, &mut val_out);
    assert!(!val_out[3]);
    assert!(val_out[0]);
    ChineseIdCard::parse_fixed_batch_into(&mixed_digits_16, &mut parse_out);
    assert!(parse_out[0].is_some());
    assert!(parse_out[3].is_none());
    assert!(parse_out[11].is_none());
    let mut nondigit_16: [[u8; 18]; 16] = [*b"110101202311012176"; 16];
    nondigit_16[2] = *b"11010a202311012176";
    nondigit_16[14] = *b"1101012023110121a6";
    ChineseIdCard::validate_fixed_batch_into(&nondigit_16, &mut val_out);
    assert!(!val_out[2]);
    assert!(!val_out[14]);
    assert!(val_out[0]);
    assert!(val_out[15]);
    ChineseIdCard::parse_fixed_batch_into(&nondigit_16, &mut parse_out);
    assert!(parse_out[2].is_none());
    assert!(parse_out[14].is_none());
    assert!(parse_out[0].is_some());
    assert!(parse_out[15].is_some());
}

#[test]
fn test_parse_batch_16way_neon_all_branches_r63() {
    let mut out: Vec<Option<ChineseIdInfo>> = Vec::new();
    let valid_25: [&str; 25] = [
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
        "11010519491231002X",
        "110101202311012176",
    ];
    ChineseIdCard::parse_batch_into(&valid_25, &mut out);
    assert_eq!(out.len(), 25);
    assert!(
        out.iter()
            .all(|item: &Option<ChineseIdInfo>| item.is_some())
    );
    let mut mixed_16: [&str; 16] = ["110101202311012176"; 16];
    mixed_16[5] = "short";
    mixed_16[12] = "110101202311012171";
    ChineseIdCard::parse_batch_into(&mixed_16, &mut out);
    assert_eq!(out.len(), 16);
    assert!(out[0].is_some());
    assert!(out[5].is_none());
    assert!(out[12].is_none());
    assert!(out[15].is_some());
}

#[test]
fn test_mask_into_neon_all_branches_r73() {
    let mut buf: String = String::new();
    assert!(ChineseIdCard::mask_into("110101202311012176", &mut buf));
    assert_eq!(buf, "110101********2176");
    assert!(ChineseIdCard::mask_into("11010519491231002X", &mut buf));
    assert_eq!(buf, "110105********002X");
    assert!(!ChineseIdCard::mask_into("12345", &mut buf));
    assert!(buf.is_empty());
    assert!(!ChineseIdCard::mask_into("11010120231101A176", &mut buf));
    assert!(buf.is_empty());
    assert!(!ChineseIdCard::mask_into("1101012023110121X6", &mut buf));
    assert!(buf.is_empty());
    assert!(!ChineseIdCard::mask_into("110101202311012170", &mut buf));
    assert!(buf.is_empty());
}

#[test]
fn test_parse_and_mask_fused_neon_r87() {
    let info_m: ChineseIdInfo = ChineseIdCard::parse("110101202311012176").unwrap();
    assert_eq!(info_m.region_code(), 110101);
    assert_eq!(info_m.birth_year(), 2023);
    assert_eq!(info_m.birth_month(), 11);
    assert_eq!(info_m.birth_day(), 1);
    assert!(info_m.is_male());
    let info_f: ChineseIdInfo = ChineseIdCard::parse("11010519491231002X").unwrap();
    assert_eq!(info_f.region_code(), 110105);
    assert_eq!(info_f.birth_year(), 1949);
    assert_eq!(info_f.birth_month(), 12);
    assert_eq!(info_f.birth_day(), 31);
    assert!(!info_f.is_male());
    let leap_chk: char = ChineseIdCard::compute_check_char("11010120000229001").unwrap();
    let leap_id: String = format!("11010120000229001{leap_chk}");
    let info_leap: ChineseIdInfo = ChineseIdCard::parse(&leap_id).unwrap();
    assert_eq!(info_leap.birth_year(), 2000);
    assert_eq!(info_leap.birth_month(), 2);
    assert_eq!(info_leap.birth_day(), 29);
    let non_leap_chk: char = ChineseIdCard::compute_check_char("11010119000229001").unwrap();
    let non_leap_id: String = format!("11010119000229001{non_leap_chk}");
    assert_eq!(ChineseIdCard::parse(&non_leap_id), None);
    let bad_year_chk: char = ChineseIdCard::compute_check_char("11010118990101001").unwrap();
    let bad_year_id: String = format!("11010118990101001{bad_year_chk}");
    assert_eq!(ChineseIdCard::parse(&bad_year_id), None);
    let bad_month_chk: char = ChineseIdCard::compute_check_char("11010120001301001").unwrap();
    let bad_month_id: String = format!("11010120001301001{bad_month_chk}");
    assert_eq!(ChineseIdCard::parse(&bad_month_id), None);
    let bad_day_chk: char = ChineseIdCard::compute_check_char("11010120000100001").unwrap();
    let bad_day_id: String = format!("11010120000100001{bad_day_chk}");
    assert_eq!(ChineseIdCard::parse(&bad_day_id), None);
    assert_eq!(ChineseIdCard::parse("short"), None);
    assert_eq!(ChineseIdCard::parse("11010120231101A176"), None);
    assert_eq!(ChineseIdCard::parse("1101012023110121X6"), None);
    assert_eq!(ChineseIdCard::parse("110101202311012170"), None);
    assert_eq!(
        ChineseIdCard::mask("110101202311012176"),
        Some(String::from("110101********2176"))
    );
    assert_eq!(
        ChineseIdCard::mask("11010519491231002X"),
        Some(String::from("110105********002X"))
    );
    assert_eq!(ChineseIdCard::mask("short"), None);
    assert_eq!(ChineseIdCard::mask("11010120231101A176"), None);
    assert_eq!(ChineseIdCard::mask("1101012023110121X6"), None);
    assert_eq!(ChineseIdCard::mask("110101202311012170"), None);
}
