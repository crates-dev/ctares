use super::*;

#[test]
fn test_decode() {
    let mut charset: String = String::new();
    for i in 0..26 {
        let ch: char = (b'a' + i) as char;
        charset.push(ch);
    }
    for i in 0..26 {
        let ch: char = (b'A' + i) as char;
        charset.push(ch);
    }
    for i in 0..10 {
        let ch: char = (b'0' + i) as char;
        charset.push(ch);
    }
    charset.push_str("_=");
    let encode_res: Result<String, DecodeError> = Decode::execute(&charset, "aab0aabLaabZaab0");
    assert_eq!(encode_res.unwrap(), "test");
    let payloads: [&str; 4] = [
        "0123456789abcdef",
        "0123456789abcdef0123456789abcdef",
        "0123456789abcdef0123456789abcdef0123456789abcdefX",
        "hello-world-unicode-payload-你好世界-0123456789abcdef0123456789abcdef",
    ];
    for payload in payloads {
        let encoded: String = Encode::execute(&charset, payload).unwrap();
        let decoded: String = Decode::execute(&charset, &encoded).unwrap();
        assert_eq!(decoded, payload);
    }
    let mut bad_tail: String = Encode::execute(&charset, "0123456789abcdef0123456789").unwrap();
    bad_tail.replace_range(bad_tail.len() - 4..bad_tail.len() - 3, "!");
    let _: String = Decode::execute(&charset, &bad_tail).unwrap();
}

#[test]
fn test_encode_decode_simd_all_lengths_and_error_breaks() {
    let charset: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ+/";
    for len in 0..=260usize {
        let mut text: String = String::with_capacity(len);
        for i in 0..len {
            text.push((b'A' + ((i % 26) as u8)) as char);
        }
        let enc: String = Encode::execute(charset, &text).unwrap();
        let dec: String = Decode::execute(charset, &enc).unwrap();
        assert_eq!(dec, text);
    }
    let long_text: String = "0123456789abcdefghijklmnopqrstuvwxyz".repeat(5);
    let mut bad_128: String = Encode::execute(charset, &long_text).unwrap();
    bad_128.replace_range(4..5, "!");
    let _: String = Decode::execute(charset, &bad_128).unwrap();
    let big_text: String = "0123456789abcdefghijklmnopqrstuvwxyz".repeat(12);
    let big_enc: String = Encode::execute(charset, &big_text).unwrap();
    for offset in [0usize, 1, 2, 3] {
        let mut bad_256: String = big_enc.clone();
        bad_256.replace_range(offset..offset + 1, "!");
        let _: String = Decode::execute(charset, &bad_256).unwrap();
    }
    let mut nul_256: String = big_enc.clone();
    nul_256.replace_range(0..4, "0000");
    let _: String = Decode::execute(charset, &nul_256).unwrap();
    let enc_128_src: String = "0123456789abcdef".repeat(3);
    let enc_128: String = Encode::execute(charset, &enc_128_src).unwrap();
    let mut bad_128_c2: String = enc_128.clone();
    bad_128_c2.replace_range(2..3, "!");
    let _: String = Decode::execute(charset, &bad_128_c2).unwrap();
    let enc_64_src: String = "0123456789abcdef".repeat(2);
    let enc_64: String = Encode::execute(charset, &enc_64_src).unwrap();
    let mut bad_64_c2: String = enc_64.clone();
    bad_64_c2.replace_range(2..3, "!");
    let _: String = Decode::execute(charset, &bad_64_c2).unwrap();
    let enc_tail_src: String = "0123456789abcdef01234567".to_string();
    let enc_tail: String = Encode::execute(charset, &enc_tail_src).unwrap();
    let mut bad_tail_c2: String = enc_tail.clone();
    bad_tail_c2.replace_range(enc_tail.len() - 2..enc_tail.len() - 1, "!");
    let _: String = Decode::execute(charset, &bad_tail_c2).unwrap();
}

#[test]
fn test_execute_into_zero_alloc_and_edge_cases() {
    let charset: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ+/";
    let mut cs: Charset<'_> = Charset::new();
    cs.charset(charset);
    let mut enc_buf: String = String::from("stale-prefix");
    let mut dec_buf: String = String::from("stale-decoded");
    for len in 0..=260usize {
        let mut text: String = String::with_capacity(len);
        for i in 0..len {
            text.push((b'!' + ((i % 90) as u8)) as char);
        }
        cs.encode_into(&text, &mut enc_buf).unwrap();
        assert_eq!(enc_buf, Encode::execute(charset, &text).unwrap());
        cs.decode_into(&enc_buf, &mut dec_buf).unwrap();
        assert_eq!(dec_buf, text);
    }
    let med_text: &str = "0123456789ab";
    Encode::execute_into(charset, med_text, &mut enc_buf).unwrap();
    let mut bad_c2_med: String = enc_buf.clone();
    bad_c2_med.replace_range(2..3, "Z");
    Decode::execute_into(charset, &bad_c2_med, &mut dec_buf).unwrap();
    assert_eq!(dec_buf, Decode::execute(charset, &bad_c2_med).unwrap());
    let mut bad_c3_med: String = enc_buf.clone();
    bad_c3_med.replace_range(3..4, "!");
    Decode::execute_into(charset, &bad_c3_med, &mut dec_buf).unwrap();
    assert_eq!(dec_buf, Decode::execute(charset, &bad_c3_med).unwrap());
    let mut bad_tail_med: String = enc_buf.clone();
    bad_tail_med.replace_range(bad_tail_med.len() - 2..bad_tail_med.len() - 1, "Z");
    Decode::execute_into(charset, &bad_tail_med, &mut dec_buf).unwrap();
    assert_eq!(dec_buf, Decode::execute(charset, &bad_tail_med).unwrap());
    let wide_charset: String = format!("{charset}00");
    let mut fresh_dec: String = String::new();
    Encode::execute_into(&wide_charset, "hello-wide-ascii", &mut enc_buf).unwrap();
    Decode::execute_into(&wide_charset, &enc_buf, &mut fresh_dec).unwrap();
    assert_eq!(fresh_dec, "hello-wide-ascii");
    Decode::execute_into(&wide_charset, &enc_buf, &mut fresh_dec).unwrap();
    assert_eq!(fresh_dec, "hello-wide-ascii");
    let mut uni_charset: String = String::new();
    for i in 0..64u32 {
        uni_charset.push(char::from_u32(0x4E00 + i).unwrap());
    }
    let mut fresh_uni_dec: String = String::new();
    Encode::execute_into(&uni_charset, "hello-unicode", &mut enc_buf).unwrap();
    Decode::execute_into(&uni_charset, &enc_buf, &mut fresh_uni_dec).unwrap();
    assert_eq!(fresh_uni_dec, "hello-unicode");
    Decode::execute_into(&uni_charset, &enc_buf, &mut fresh_uni_dec).unwrap();
    assert_eq!(fresh_uni_dec, "hello-unicode");
    let mut non_ascii_64b: String = String::new();
    for i in 0..32u32 {
        non_ascii_64b.push(char::from_u32(0x00C0 + i).unwrap());
    }
    assert_eq!(non_ascii_64b.len(), 64);
    assert!(Encode::execute_into(&non_ascii_64b, "ab", &mut enc_buf).is_err());
    assert!(Decode::execute_into(&non_ascii_64b, "ab", &mut dec_buf).is_err());
    let unaligned_33: String = format!("{}!", Encode::execute(charset, "01234567").unwrap());
    assert_eq!(unaligned_33.len(), 33);
    Decode::execute_into(charset, &unaligned_33, &mut dec_buf).unwrap();
    assert_eq!(dec_buf, "01234567");
    let invalid_utf8_wide: String = format!(
        "{}{}{}{}",
        &wide_charset[0..1],
        &wide_charset[0..1],
        &wide_charset[3..4],
        &wide_charset[63..64]
    );
    Decode::execute_into(&wide_charset, &invalid_utf8_wide, &mut fresh_dec).unwrap();
    assert!(fresh_dec.is_empty());
    let uni_chars: Vec<char> = uni_charset.chars().collect();
    let invalid_utf8_uni: String = format!(
        "{}{}{}{}",
        uni_chars[0], uni_chars[0], uni_chars[3], uni_chars[63]
    );
    Decode::execute_into(&uni_charset, &invalid_utf8_uni, &mut fresh_uni_dec).unwrap();
    assert!(fresh_uni_dec.is_empty());
    let dup_ascii_64: String = "A".repeat(64);
    assert!(Encode::execute_into(&dup_ascii_64, "ab", &mut enc_buf).is_err());
    assert!(Decode::execute_into(&dup_ascii_64, "AAAA", &mut dec_buf).is_err());
    let invalid_utf8_enc: String = format!(
        "{}{}{}{}",
        &charset[0..1],
        &charset[0..1],
        &charset[3..4],
        &charset[63..64]
    );
    Decode::execute_into(charset, &invalid_utf8_enc, &mut dec_buf).unwrap();
    assert!(dec_buf.is_empty());
    assert!(Encode::execute_into("short", "abc", &mut enc_buf).is_err());
    assert!(Decode::execute_into("short", "abcd", &mut dec_buf).is_err());
}

#[test]
fn test_bin_encode_decode_16k_benchmark() {
    let charset: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ+/";
    let payload: String =
        "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ!/".repeat(256);
    let mut enc_buf: String = String::with_capacity(payload.len() * 4);
    let mut dec_buf: String = String::with_capacity(payload.len());
    Encode::execute_into(charset, &payload, &mut enc_buf).unwrap();
    Decode::execute_into(charset, &enc_buf, &mut dec_buf).unwrap();
    assert_eq!(dec_buf, payload);
    let iters: usize = 4_000;
    let t0: Instant = Instant::now();
    let mut acc: usize = 0;
    let mut i: usize = 0;
    while i < iters {
        Encode::execute_into(charset, black_box(&payload), &mut enc_buf).unwrap();
        acc += enc_buf.len();
        i += 1;
    }
    let enc_ns: f64 = t0.elapsed().as_nanos() as f64 / iters as f64;
    let t1: Instant = Instant::now();
    let mut j: usize = 0;
    while j < iters {
        Decode::execute_into(charset, black_box(&enc_buf), &mut dec_buf).unwrap();
        acc += dec_buf.len();
        j += 1;
    }
    let dec_ns: f64 = t1.elapsed().as_nanos() as f64 / iters as f64;
    assert_eq!(acc, iters * (payload.len() * 5));
    println!("[bench bin-encode-decode] enc_16k={enc_ns:.2}ns/op dec_16k={dec_ns:.2}ns/op");
}

#[test]
fn test_decode_affine_and_scrambled_charset_edge_cases() {
    let scrambled: &str = "Z0y1X2w3V4u5T6s7R8q9P+o/N-m_L!k@J#i$H%g^F&e*D(c)B[a]C{d}E<f>G?h~";
    assert_eq!(scrambled.len(), 64);
    let mut enc: String = String::new();
    let mut dec: String = String::new();
    let payload_big: String =
        "The quick brown fox jumps over the lazy dog 0123456789! ".repeat(120);
    Encode::execute_into(scrambled, &payload_big, &mut enc).unwrap();
    Decode::execute_into(scrambled, &enc, &mut dec).unwrap();
    assert_eq!(dec, payload_big);
    let non_affine_c2_ok: &str = "abcdEFGHijklMNOPqrstUVWXyz0123456789ABCD-+!@#$%^&*()_=[]{}|;:,.?";
    assert_eq!(non_affine_c2_ok.len(), 64);
    Encode::execute_into(non_affine_c2_ok, &payload_big, &mut enc).unwrap();
    Decode::execute_into(non_affine_c2_ok, &enc, &mut dec).unwrap();
    assert_eq!(dec, payload_big);
    let std_b64: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    Encode::execute_into(std_b64, &payload_big, &mut enc).unwrap();
    Decode::execute_into(std_b64, &enc, &mut dec).unwrap();
    assert_eq!(dec, payload_big);
    let mut bad_in_chunk: String = enc.clone();
    bad_in_chunk.replace_range(300..304, "!!!!");
    let fallback_res: String = Decode::execute(std_b64, &bad_in_chunk).unwrap();
    assert_eq!(fallback_res.len(), payload_big.len() - 1);
    assert_eq!(&fallback_res[..75], &payload_big[..75]);
    assert_eq!(&fallback_res[75..], &payload_big[76..]);
    let short_payload: String = "0123456789abcdef01234567".to_string();
    let short_enc: String = Encode::execute(std_b64, &short_payload).unwrap();
    let mut bad_tail: String = short_enc.clone();
    bad_tail.replace_range(bad_tail.len() - 1..bad_tail.len(), "!");
    let _: String = Decode::execute(std_b64, &bad_tail).unwrap();
    let mut bad_head: String = short_enc.clone();
    bad_head.replace_range(3..4, "!");
    let _: String = Decode::execute(std_b64, &bad_head).unwrap();
    let two_exc: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_=";
    Encode::execute_into(two_exc, &payload_big, &mut enc).unwrap();
    Decode::execute_into(two_exc, &enc, &mut dec).unwrap();
    assert_eq!(dec, payload_big);
    let c2_partial_a: &str = "abZdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789+/";
    let c2_partial_b: &str = "abcZefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789+/";
    for cs in [c2_partial_a, c2_partial_b] {
        let mut s: String = String::new();
        for ch in cs.chars() {
            if !s.contains(ch) {
                s.push(ch);
            }
        }
        let mut fill: u8 = b'!';
        while s.len() < 64 {
            let c: char = fill as char;
            if !s.contains(c) {
                s.push(c);
            }
            fill += 1;
        }
        Encode::execute_into(&s, "0123456789abcdef0123456789abcdef", &mut enc).unwrap();
        Decode::execute_into(&s, &enc, &mut dec).unwrap();
        assert_eq!(dec, "0123456789abcdef0123456789abcdef");
    }
    for len in [16usize, 17, 24, 32, 33, 48, 64, 65, 80, 96] {
        let txt: String = "0123456789abcdefghijklmnopqrstuvwxyz"
            .chars()
            .cycle()
            .take(len)
            .collect();
        Encode::execute_into(scrambled, &txt, &mut enc).unwrap();
        Decode::execute_into(scrambled, &enc, &mut dec).unwrap();
        assert_eq!(dec, txt);
    }
    let scr_256: String = Encode::execute(scrambled, &"a".repeat(80)).unwrap();
    let mut scr_bad_256: String = scr_256.clone();
    scr_bad_256.replace_range(0..4, "    ");
    let _: String = Decode::execute(scrambled, &scr_bad_256).unwrap();
    let scr_128: String = Encode::execute(scrambled, &"b".repeat(40)).unwrap();
    let mut scr_bad_128: String = scr_128.clone();
    scr_bad_128.replace_range(0..4, "    ");
    let _: String = Decode::execute(scrambled, &scr_bad_128).unwrap();
    let scr_64: String = Encode::execute(scrambled, &"c".repeat(20)).unwrap();
    let mut scr_bad_64: String = scr_64.clone();
    scr_bad_64.replace_range(0..4, "    ");
    let _: String = Decode::execute(scrambled, &scr_bad_64).unwrap();
    let mut scr_bad_tail: String = scr_64.clone();
    scr_bad_tail.replace_range(scr_bad_tail.len() - 4..scr_bad_tail.len(), "    ");
    let _: String = Decode::execute(scrambled, &scr_bad_tail).unwrap();
    let scr_unaligned: String = format!("{scr_64} ");
    Decode::execute_into(scrambled, &scr_unaligned, &mut dec).unwrap();
    assert_eq!(dec, "c".repeat(20));
    let wide_aff1: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ!~";
    let wide_aff2: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ=~";
    for cs in [wide_aff1, wide_aff2] {
        Encode::execute_into(cs, &payload_big, &mut enc).unwrap();
        Decode::execute_into(cs, &enc, &mut dec).unwrap();
        assert_eq!(dec, payload_big);
        let mut bad_big: String = enc.clone();
        bad_big.replace_range(300..304, "    ");
        let _: String = Decode::execute(cs, &bad_big).unwrap();
        let med_src: String = "0123456789abcdef01234567".to_string();
        let med_enc: String = Encode::execute(cs, &med_src).unwrap();
        Decode::execute_into(cs, &med_enc, &mut dec).unwrap();
        assert_eq!(dec, med_src);
        let mut bad_med: String = med_enc.clone();
        bad_med.replace_range(0..4, "    ");
        let _: String = Decode::execute(cs, &bad_med).unwrap();
        let mut bad_med_tail: String = med_enc.clone();
        bad_med_tail.replace_range(bad_med_tail.len() - 4..bad_med_tail.len(), "    ");
        let _: String = Decode::execute(cs, &bad_med_tail).unwrap();
    }
    let gen_cs: &str = "!#$%&()*,-.:;<=>?@[]^_`{|}~0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZab";
    let gen_cs64: &str = &gen_cs[..64];
    for n in [16usize, 20, 32, 48, 64, 80, 128] {
        let src: String = "0123456789abcdefghijklmnopqrstuvwxyz"
            .chars()
            .cycle()
            .take(n)
            .collect();
        Encode::execute_into(gen_cs64, &src, &mut enc).unwrap();
        Decode::execute_into(gen_cs64, &enc, &mut dec).unwrap();
        assert_eq!(dec, src);
    }
    let gen_enc_40: String = Encode::execute(gen_cs64, &"a".repeat(40)).unwrap();
    let mut gen_bad_nul: String = gen_enc_40.clone();
    let zero_sym: &str = &gen_cs64[0..1];
    let four_zero: String = zero_sym.repeat(4);
    gen_bad_nul.replace_range(0..4, &four_zero);
    let _: String = Decode::execute(gen_cs64, &gen_bad_nul).unwrap();
    let gen_enc_20: String = Encode::execute(gen_cs64, &"b".repeat(20)).unwrap();
    let mut gen_bad_tail: String = gen_enc_20.clone();
    gen_bad_tail.replace_range(gen_bad_tail.len() - 4..gen_bad_tail.len(), &four_zero);
    let _: String = Decode::execute(gen_cs64, &gen_bad_tail).unwrap();
    let contig_cs: &str = "!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`";
    for n in [0usize, 1, 7, 8, 15, 16, 17, 32, 63, 64, 65, 128, 140] {
        let src: String = "0123456789abcdefghijklmnopqrstuvwxyz"
            .chars()
            .cycle()
            .take(n)
            .collect();
        Encode::execute_into(contig_cs, &src, &mut enc).unwrap();
        Decode::execute_into(contig_cs, &enc, &mut dec).unwrap();
        assert_eq!(dec, src);
    }
}

#[test]
fn test_w16_decode_c2_contig_affine1_and_sse2_edges() {
    let mut enc: String = String::new();
    let mut dec: String = String::new();
    let aff1_cs: &str = "0123456789:ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz!";
    let aff2_cs: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXY!=~";
    let payload_big: String = "0123456789abcdef".repeat(12);
    for aff_cs in [aff1_cs, aff2_cs] {
        for n in [20usize, 40, 80, 192] {
            let src: String = payload_big.chars().cycle().take(n).collect();
            Encode::execute_into(aff_cs, &src, &mut enc).unwrap();
            Decode::execute_into(aff_cs, &enc, &mut dec).unwrap();
            assert_eq!(dec, src);
        }
        let aff_big: String = Encode::execute(aff_cs, &payload_big).unwrap();
        let mut aff_bad_big: String = aff_big.clone();
        aff_bad_big.replace_range(0..4, "    ");
        let _: String = Decode::execute(aff_cs, &aff_bad_big).unwrap();
        let mut aff_nul_big: String = aff_big;
        aff_nul_big.replace_range(0..4, "0000");
        let _: String = Decode::execute(aff_cs, &aff_nul_big).unwrap();
        let aff_med: String = Encode::execute(aff_cs, &"a".repeat(20)).unwrap();
        let mut aff_bad_64: String = aff_med.clone();
        aff_bad_64.replace_range(0..4, "    ");
        let _: String = Decode::execute(aff_cs, &aff_bad_64).unwrap();
        let mut aff_nul_64: String = aff_med.clone();
        aff_nul_64.replace_range(0..4, "0000");
        let _: String = Decode::execute(aff_cs, &aff_nul_64).unwrap();
        let mut aff_bad_tail: String = aff_med.clone();
        aff_bad_tail.replace_range(aff_bad_tail.len() - 4..aff_bad_tail.len(), "    ");
        let _: String = Decode::execute(aff_cs, &aff_bad_tail).unwrap();
        let mut aff_nul_tail: String = aff_med.clone();
        aff_nul_tail.replace_range(aff_nul_tail.len() - 4..aff_nul_tail.len(), "0000");
        let _: String = Decode::execute(aff_cs, &aff_nul_tail).unwrap();
        let aff_unaligned: String = format!("{aff_med} ");
        Decode::execute_into(aff_cs, &aff_unaligned, &mut dec).unwrap();
        assert_eq!(dec, "a".repeat(20));
    }
    let gen_c2_cs: &str = "!\"#$~zyxwvutsrqponmlkjihgfedcbaZYXWVUTSRQPONMLKJIHGFEDCBA9876543";
    let gen_nc2_cs: &str = "!#$%&()*,-.:;<=>?@[]^_`{|}~0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZa";
    for cs in [gen_c2_cs, gen_nc2_cs] {
        let zero4: String = cs[0..1].repeat(4);
        for n in [16usize, 20, 40, 80] {
            let src: String = payload_big.chars().cycle().take(n).collect();
            Encode::execute_into(cs, &src, &mut enc).unwrap();
            Decode::execute_into(cs, &enc, &mut dec).unwrap();
            assert_eq!(dec, src);
            assert_eq!(Decode::execute(cs, &enc).unwrap(), src);
        }
        let enc_big: String = Encode::execute(cs, &"m".repeat(40)).unwrap();
        let mut bad_big: String = enc_big.clone();
        bad_big.replace_range(0..4, "    ");
        let _: String = Decode::execute(cs, &bad_big).unwrap();
        Decode::execute_into(cs, &bad_big, &mut dec).unwrap();
        let mut nul_big: String = enc_big;
        nul_big.replace_range(0..4, &zero4);
        let _: String = Decode::execute(cs, &nul_big).unwrap();
        Decode::execute_into(cs, &nul_big, &mut dec).unwrap();
        let enc_20: String = Encode::execute(cs, &"n".repeat(20)).unwrap();
        let mut bad_64: String = enc_20.clone();
        bad_64.replace_range(0..4, "    ");
        let _: String = Decode::execute(cs, &bad_64).unwrap();
        Decode::execute_into(cs, &bad_64, &mut dec).unwrap();
        let mut nul_64: String = enc_20.clone();
        nul_64.replace_range(0..4, &zero4);
        let _: String = Decode::execute(cs, &nul_64).unwrap();
        Decode::execute_into(cs, &nul_64, &mut dec).unwrap();
        let mut bad_tail: String = enc_20.clone();
        bad_tail.replace_range(bad_tail.len() - 4..bad_tail.len(), "    ");
        let _: String = Decode::execute(cs, &bad_tail).unwrap();
        Decode::execute_into(cs, &bad_tail, &mut dec).unwrap();
        let mut nul_tail: String = enc_20.clone();
        nul_tail.replace_range(nul_tail.len() - 4..nul_tail.len(), &zero4);
        let _: String = Decode::execute(cs, &nul_tail).unwrap();
        Decode::execute_into(cs, &nul_tail, &mut dec).unwrap();
        let unaligned: String = format!("{enc_20} ");
        Decode::execute_into(cs, &unaligned, &mut dec).unwrap();
        assert_eq!(dec, "n".repeat(20));
        assert_eq!(Decode::execute(cs, &unaligned).unwrap(), "n".repeat(20));
    }
    let contig_cs: &str = "!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`";
    let utf8_src: String = "é".repeat(32);
    Encode::execute_into(contig_cs, &utf8_src, &mut enc).unwrap();
    Decode::execute_into(contig_cs, &enc, &mut dec).unwrap();
    assert_eq!(dec, utf8_src);
    assert_eq!(Decode::execute(contig_cs, &enc).unwrap(), utf8_src);
    let ascii_src: String = "a".repeat(24);
    let contig_ascii: String = Encode::execute(contig_cs, &ascii_src).unwrap();
    assert_eq!(
        Decode::execute(contig_cs, &contig_ascii).unwrap(),
        ascii_src
    );
    Decode::execute_into(contig_cs, &contig_ascii, &mut dec).unwrap();
    assert_eq!(dec, ascii_src);
    let mut contig_bad_hi: String = contig_ascii.clone();
    contig_bad_hi.replace_range(0..2, "é");
    let _: String = Decode::execute(contig_cs, &contig_bad_hi).unwrap();
    Decode::execute_into(contig_cs, &contig_bad_hi, &mut dec).unwrap();
    let mut contig_bad_ascii: String = contig_ascii.clone();
    contig_bad_ascii.replace_range(0..4, "    ");
    let _: String = Decode::execute(contig_cs, &contig_bad_ascii).unwrap();
    Decode::execute_into(contig_cs, &contig_bad_ascii, &mut dec).unwrap();
    let mut contig_bad_nul: String = contig_ascii;
    contig_bad_nul.replace_range(0..4, "!!!!");
    let _: String = Decode::execute(contig_cs, &contig_bad_nul).unwrap();
    Decode::execute_into(contig_cs, &contig_bad_nul, &mut dec).unwrap();
}

#[test]
fn test_unicode_uniform_decode_and_contig_32_63_neon_r66() {
    let mut enc: String = String::new();
    let mut dec: String = String::new();
    let cs_2b: String = (0x0391u32..0x03D1u32)
        .map(|c: u32| char::from_u32(c).unwrap())
        .collect();
    let cs_3b: String = (0x4E00u32..0x4E40u32)
        .map(|c: u32| char::from_u32(c).unwrap())
        .collect();
    let cs_4b: String = (0x1F600u32..0x1F640u32)
        .map(|c: u32| char::from_u32(c).unwrap())
        .collect();
    for cs in [&cs_2b, &cs_3b, &cs_4b] {
        let c0: char = cs.chars().next().unwrap();
        let c5: char = cs.chars().nth(5).unwrap();
        let nul_grp: String = format!("{c0}{c0}{c0}{c0}");
        let hi_c2_grp: String = format!("{c0}{c0}{c5}{c0}");
        for payload in ["", "a", "abc", "hello_world_1234567890", "héllo世界"] {
            Encode::execute_into(cs, payload, &mut enc).unwrap();
            Decode::execute_into(cs, &enc, &mut dec).unwrap();
            assert_eq!(dec, payload);
        }
        let valid: String = Encode::execute(cs, "abcd").unwrap();
        let with_space: String = format!(" {valid}");
        Decode::execute_into(cs, &with_space, &mut dec).unwrap();
        assert_eq!(dec, "abcd");
        let with_ascii_c2: String = format!("{c0}{c0}a{c0}{valid}");
        Decode::execute_into(cs, &with_ascii_c2, &mut dec).unwrap();
        let with_ascii_c3: String = format!("{c0}{c0}{c0}a{valid}");
        Decode::execute_into(cs, &with_ascii_c3, &mut dec).unwrap();
        let with_hi_c2: String = format!("{hi_c2_grp}{valid}");
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &with_hi_c2, &mut dec);
        let with_nul: String = format!("{nul_grp}{valid}");
        Decode::execute_into(cs, &with_nul, &mut dec).unwrap();
        assert_eq!(dec, "abcd");
        let with_bad_tail: String = format!("{c0}{c0}!!{valid}");
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &with_bad_tail, &mut dec);
    }
    let bad_c0_hi: String = format!("{}{}{}", &cs_3b[0..3], &cs_3b[3..6], &cs_3b[0..6]);
    let _: Result<(), DecodeError> = Decode::execute_into(&cs_3b, &bad_c0_hi, &mut dec);
    let mixed_cs: String = format!("a{}", &cs_3b[3..]);
    Encode::execute_into(&mixed_cs, "mixed_test_123", &mut enc).unwrap();
    Decode::execute_into(&mixed_cs, &enc, &mut dec).unwrap();
    assert_eq!(dec, "mixed_test_123");
    let contig_cs: &str = "!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`";
    for src in ["01234567", "0123456789ab", "0123456789abcde"] {
        Encode::execute_into(contig_cs, src, &mut enc).unwrap();
        Decode::execute_into(contig_cs, &enc, &mut dec).unwrap();
        assert_eq!(dec, src);
    }
    let enc_12: String = Encode::execute(contig_cs, "0123456789ab").unwrap();
    let mut bad_first: String = enc_12.clone();
    bad_first.replace_range(0..4, "    ");
    let _: Result<(), DecodeError> = Decode::execute_into(contig_cs, &bad_first, &mut dec);
    let mut bad_tail: String = enc_12;
    bad_tail.replace_range(bad_tail.len() - 4..bad_tail.len(), "    ");
    let _: Result<(), DecodeError> = Decode::execute_into(contig_cs, &bad_tail, &mut dec);
}

#[test]
fn test_unicode_uniform_single_prefix_and_multipage_r67() {
    let cs_2b_sp: String = (0x0100u32..0x0140u32)
        .map(|cp: u32| char::from_u32(cp).unwrap())
        .collect();
    let cs_3b_sp: String = (0x4E00u32..0x4E40u32)
        .map(|cp: u32| char::from_u32(cp).unwrap())
        .collect();
    let cs_4b_sp: String = (0x1F600u32..0x1F640u32)
        .map(|cp: u32| char::from_u32(cp).unwrap())
        .collect();
    let cs_2b_mp: String = (0x0100u32..0x0120u32)
        .chain(0x0140u32..0x0160u32)
        .map(|cp: u32| char::from_u32(cp).unwrap())
        .collect();
    let cs_3b_mp: String = (0x4E00u32..0x4E20u32)
        .chain(0x4E40u32..0x4E60u32)
        .map(|cp: u32| char::from_u32(cp).unwrap())
        .collect();
    let cs_4b_mp: String = (0x1F600u32..0x1F620u32)
        .chain(0x1F640u32..0x1F660u32)
        .map(|cp: u32| char::from_u32(cp).unwrap())
        .collect();
    let mut enc: String = String::new();
    let mut dec: String = String::new();
    for cs in [&cs_2b_sp, &cs_3b_sp, &cs_4b_sp] {
        let chars: Vec<char> = cs.chars().collect();
        let c0: char = chars[0];
        let c4: char = chars[4];
        let nul_quad: String = format!("{c0}{c0}{c0}{c0}");
        let bad_c2_quad: String = format!("{c0}{c0}{c4}{c0}");
        for payload in [
            "",
            "A",
            "abcd",
            "0123456789abcdef01234",
            "0123456789abcdefA",
        ] {
            Encode::execute_into(cs, payload, &mut enc).unwrap();
            Decode::execute_into(cs, &enc, &mut dec).unwrap();
            assert_eq!(dec, payload);
        }
        Encode::execute_into(cs, "0123456789abcdef", &mut enc).unwrap();
        let neon_nul: String = format!("{nul_quad}{}", &enc[c0.len_utf8() * 4..]);
        Decode::execute_into(cs, &neon_nul, &mut dec).unwrap();
        assert_eq!(dec, "123456789abcdef");
        let neon_bad: String = format!("{bad_c2_quad}{}", &enc[c0.len_utf8() * 4..]);
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &neon_bad, &mut dec);
        let one_unit: String = Encode::execute(cs, "A").unwrap();
        for nul_idx in 0usize..4usize {
            let mut s4: String = String::new();
            for j in 0usize..4usize {
                if j == nul_idx {
                    s4.push_str(&nul_quad);
                } else {
                    s4.push_str(&one_unit);
                }
            }
            Decode::execute_into(cs, &s4, &mut dec).unwrap();
            assert_eq!(dec, "AAA");
        }
        let s4_bad_pre: String = format!("!{one_unit}{one_unit}{one_unit}{one_unit}");
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &s4_bad_pre, &mut dec);
        let s4_bad_c2: String = format!("{one_unit}{bad_c2_quad}{one_unit}{one_unit}");
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &s4_bad_c2, &mut dec);
        let s1_bad_pre: String = format!("!{one_unit}");
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &s1_bad_pre, &mut dec);
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &bad_c2_quad, &mut dec);
        Decode::execute_into(cs, &nul_quad, &mut dec).unwrap();
        assert_eq!(dec, "");
    }
    for cs in [&cs_2b_mp, &cs_3b_mp, &cs_4b_mp] {
        let chars: Vec<char> = cs.chars().collect();
        let c0: char = chars[0];
        let c1: char = chars[1];
        let c4: char = chars[4];
        let nul_quad: String = format!("{c0}{c0}{c0}{c0}");
        let bad_c2_quad: String = format!("{c0}{c0}{c4}{c0}");
        let payload: &str = "\x01A\u{0081}\u{00c1}hello_world";
        Encode::execute_into(cs, payload, &mut enc).unwrap();
        Decode::execute_into(cs, &enc, &mut dec).unwrap();
        assert_eq!(dec, payload);
        Decode::execute_into(cs, "", &mut dec).unwrap();
        assert_eq!(dec, "");
        let bad_pre_hi: String = format!("{c0}{c1}{c0}{c0}");
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &bad_pre_hi, &mut dec);
        let bad_pre_lo: String = format!("{c1}{c0}{c0}{c0}");
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &bad_pre_lo, &mut dec);
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &bad_c2_quad, &mut dec);
        Decode::execute_into(cs, &nul_quad, &mut dec).unwrap();
        assert_eq!(dec, "");
    }
}

#[test]
fn test_unicode_dual_prefix_triple_prefix_and_mixed_r69() {
    let cs_2b_dual: String = (0u32..64u32)
        .map(|i: u32| char::from_u32(0x0420 + i).unwrap())
        .collect();
    let cs_3b_dual_same0: String = (0u32..64u32)
        .map(|i: u32| char::from_u32(0x4E20 + i).unwrap())
        .collect();
    let cs_3b_dual_diff0: String = (0u32..64u32)
        .map(|i: u32| char::from_u32(0x4FE0 + i).unwrap())
        .collect();
    let cs_4b_dual: String = (0u32..64u32)
        .map(|i: u32| char::from_u32(0x1F620 + i).unwrap())
        .collect();
    let mut cs_3b_triple: String = String::new();
    for i in 0u32..22u32 {
        cs_3b_triple.push(char::from_u32(0x4E00 + i).unwrap());
    }
    for i in 0u32..22u32 {
        cs_3b_triple.push(char::from_u32(0x4E40 + i).unwrap());
    }
    for i in 0u32..20u32 {
        cs_3b_triple.push(char::from_u32(0x4E80 + i).unwrap());
    }
    let mut enc: String = String::new();
    let mut dec: String = String::new();
    let long_pay: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcd";
    for cs in [
        &cs_2b_dual,
        &cs_3b_dual_same0,
        &cs_3b_dual_diff0,
        &cs_4b_dual,
        &cs_3b_triple,
    ] {
        Encode::execute_into(cs, long_pay, &mut enc).unwrap();
        Decode::execute_into(cs, &enc, &mut dec).unwrap();
        assert_eq!(dec, long_pay);
        let chars: Vec<char> = cs.chars().collect();
        let c0: char = chars[0];
        let c4: char = chars[4];
        let nul_quad: String = format!("{c0}{c0}{c0}{c0}");
        let bad_quad: String = format!("{c0}{c0}{c4}{c0}");
        let unit_len: usize = c0.len_utf8() * 4;
        let with_nul: String = format!("{nul_quad}{}", &enc[unit_len..]);
        Decode::execute_into(cs, &with_nul, &mut dec).unwrap();
        assert_eq!(dec, &long_pay[1..]);
        let with_bad: String = format!("{bad_quad}{}", &enc[unit_len..]);
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &with_bad, &mut dec);
    }
    let mut cs_mixed: String = String::new();
    for i in 0u32..16u32 {
        cs_mixed.push((b'A' + i as u8) as char);
    }
    for i in 0u32..16u32 {
        cs_mixed.push(char::from_u32(0x0400 + i).unwrap());
    }
    for i in 0u32..16u32 {
        cs_mixed.push(char::from_u32(0x4E00 + i).unwrap());
    }
    for i in 0u32..16u32 {
        cs_mixed.push(char::from_u32(0x1F600 + i).unwrap());
    }
    let mixed_pay: &str = "\x01\x15\x25\x35\x41\x55\x65\x75Hello_Mixed_1234567890!";
    Encode::execute_into(&cs_mixed, mixed_pay, &mut enc).unwrap();
    Decode::execute_into(&cs_mixed, &enc, &mut dec).unwrap();
    assert_eq!(dec, mixed_pay);
    let mchars: Vec<char> = cs_mixed.chars().collect();
    let mc0: char = mchars[0];
    let mc4: char = mchars[4];
    Decode::execute_into(&cs_mixed, &format!("{mc0}{mc0}{mc0}{mc0}"), &mut dec).unwrap();
    assert_eq!(dec, "");
    let _: Result<(), DecodeError> = Decode::execute_into(&cs_mixed, "ZZZZ", &mut dec);
    let _: Result<(), DecodeError> =
        Decode::execute_into(&cs_mixed, &format!("{mc0}{mc0}{mc4}{mc0}"), &mut dec);
    let _: Result<(), DecodeError> =
        Decode::execute_into(&cs_mixed, &format!("{mc0}{mc0}{mc0}"), &mut dec);
    let _: Result<(), DecodeError> =
        Decode::execute_into(&cs_mixed, &format!("{mc0}{mc0}{mc0}z"), &mut dec);
    let _: Result<(), DecodeError> =
        Decode::execute_into(&cs_mixed, &format!("{mc0}{mc0}{mc0}\u{0420}"), &mut dec);
    let _: Result<(), DecodeError> =
        Decode::execute_into(&cs_mixed, &format!("{mc0}{mc0}{mc0}\u{4E20}"), &mut dec);
    let _: Result<(), DecodeError> =
        Decode::execute_into(&cs_mixed, &format!("{mc0}{mc0}{mc0}\u{1F620}"), &mut dec);
    let mut cs_mixed_wide_c2: String = String::new();
    cs_mixed_wide_c2.push('A');
    cs_mixed_wide_c2.push('\u{4E00}');
    for i in 1u32..16u32 {
        cs_mixed_wide_c2.push((b'A' + i as u8) as char);
    }
    for i in 0u32..16u32 {
        cs_mixed_wide_c2.push(char::from_u32(0x0400 + i).unwrap());
    }
    for i in 1u32..16u32 {
        cs_mixed_wide_c2.push(char::from_u32(0x4E00 + i).unwrap());
    }
    for i in 0u32..16u32 {
        cs_mixed_wide_c2.push(char::from_u32(0x1F600 + i).unwrap());
    }
    let _: Result<(), DecodeError> =
        Decode::execute_into(&cs_mixed_wide_c2, "AA\u{4E00}", &mut dec);
}

#[test]
fn test_compact80_32_63_and_unicode_mixed_c0_4b_r75() {
    let mut enc: String = String::new();
    let mut dec: String = String::new();
    let compact80_cs: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ_abcdefghijklmnopqrstuvwxyz-";
    let wide_cs: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ_abcdefghijklmnopqrstuvwxyz!";
    for cs in [compact80_cs, wide_cs] {
        for pay in ["abcdefgh", "abcdefghijkl"] {
            Encode::execute_into(cs, pay, &mut enc).unwrap();
            Decode::execute_into(cs, &enc, &mut dec).unwrap();
            assert_eq!(dec, pay);
        }
        Encode::execute_into(cs, "abcdefghijkl", &mut enc).unwrap();
        let mut bad_head: String = enc.clone();
        bad_head.replace_range(3..4, "~");
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &bad_head, &mut dec);
        let mut bad_tail: String = enc.clone();
        bad_tail.replace_range(47..48, "~");
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &bad_tail, &mut dec);
        let mut bad_tail_p: String = enc.clone();
        bad_tail_p.replace_range(44..45, "~");
        let _: Result<(), DecodeError> = Decode::execute_into(cs, &bad_tail_p, &mut dec);
        let mut nul_head: String = enc.clone();
        nul_head.replace_range(0..4, "0000");
        Decode::execute_into(cs, &nul_head, &mut dec).unwrap();
        assert_eq!(dec, "bcdefghijkl");
        let mut nul_tail: String = enc.clone();
        nul_tail.replace_range(44..48, "0000");
        Decode::execute_into(cs, &nul_tail, &mut dec).unwrap();
        assert_eq!(dec, "abcdefghijk");
    }

    let mut cs_3b_gen: String = String::new();
    for i in 0u32..32u32 {
        cs_3b_gen.push(char::from_u32(0x4E00 + i * 3).unwrap());
    }
    for i in 0u32..32u32 {
        cs_3b_gen.push(char::from_u32(0x5200 + i * 5).unwrap());
    }
    let c3_0: char = cs_3b_gen.chars().next().unwrap();
    Encode::execute_into(&cs_3b_gen, "0123456789ABCDEF", &mut enc).unwrap();
    Decode::execute_into(&cs_3b_gen, &enc, &mut dec).unwrap();
    assert_eq!(dec, "0123456789ABCDEF");
    let nul_3b: String = format!("{c3_0}{c3_0}{c3_0}{c3_0}");
    for lane in 0usize..4usize {
        let mut with_nul: String = enc.clone();
        let start: usize = lane * 12;
        with_nul.replace_range(start..start + 12, &nul_3b);
        Decode::execute_into(&cs_3b_gen, &with_nul, &mut dec).unwrap();
        assert_eq!(dec.len(), 15);
    }

    let mut cs_mixed_4b: String = String::new();
    cs_mixed_4b.push('\u{1F600}');
    cs_mixed_4b.push('\u{1F601}');
    cs_mixed_4b.push('\u{0400}');
    cs_mixed_4b.push('\u{4E00}');
    for i in 0u32..16u32 {
        cs_mixed_4b.push((b'A' + i as u8) as char);
    }
    for i in 1u32..16u32 {
        cs_mixed_4b.push(char::from_u32(0x0400 + i).unwrap());
    }
    for i in 1u32..16u32 {
        cs_mixed_4b.push(char::from_u32(0x4E00 + i).unwrap());
    }
    for i in 2u32..16u32 {
        cs_mixed_4b.push(char::from_u32(0x1F600 + i).unwrap());
    }
    let rich_utf8_pay: &str = "A~é中🚀Hello_Mixed_UTF8_All_Four_C2_Lanes_0123456789!";
    Encode::execute_into(&cs_mixed_4b, rich_utf8_pay, &mut enc).unwrap();
    Decode::execute_into(&cs_mixed_4b, &enc, &mut dec).unwrap();
    assert_eq!(dec, rich_utf8_pay);
    let m0: char = '\u{1F600}';
    let pad_tail: &str = "AAAAAAAAAAAAAAAAAAAA";
    let _: Result<(), DecodeError> =
        Decode::execute_into(&cs_mixed_4b, &format!("ZZZZ{pad_tail}"), &mut dec);
    let _: Result<(), DecodeError> =
        Decode::execute_into(&cs_mixed_4b, &format!("{m0}{m0}Z{pad_tail}"), &mut dec);
    let _: Result<(), DecodeError> =
        Decode::execute_into(&cs_mixed_4b, &format!("{m0}{m0}{m0}z{pad_tail}"), &mut dec);
    let _: Result<(), DecodeError> = Decode::execute_into(
        &cs_mixed_4b,
        &format!("{m0}{m0}{m0}\u{0420}{pad_tail}"),
        &mut dec,
    );
    let _: Result<(), DecodeError> = Decode::execute_into(
        &cs_mixed_4b,
        &format!("{m0}{m0}{m0}\u{4E20}{pad_tail}"),
        &mut dec,
    );
    let _: Result<(), DecodeError> = Decode::execute_into(
        &cs_mixed_4b,
        &format!("{m0}{m0}{m0}\u{1F620}{pad_tail}"),
        &mut dec,
    );
    Decode::execute_into(&cs_mixed_4b, &format!("{m0}{m0}{m0}{m0}{enc}"), &mut dec).unwrap();
    assert_eq!(dec, rich_utf8_pay);
}

#[test]
fn test_non64_ascii_fast_encode_decode_and_u8_lut_edges_r80() {
    let cs80: &str =
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/ABCDEFGHIJKLMNOP";
    let mut enc: String = String::new();
    let mut dec: String = String::new();
    for pay in [
        "",
        "a",
        "ab",
        "abcd",
        "0123456789ABCDEF",
        "0123456789ABCDEFghijk",
        "Hello_UTF8_é中🚀_0123456789!",
    ] {
        Encode::execute_into(cs80, pay, &mut enc).unwrap();
        Decode::execute_into(cs80, &enc, &mut dec).unwrap();
        assert_eq!(dec, pay);
    }
    Encode::execute_into(cs80, "0123456789ABCDEF", &mut enc).unwrap();
    let mut pre_dec: String = String::with_capacity(64);
    Decode::execute_into(cs80, &enc, &mut pre_dec).unwrap();
    assert_eq!(pre_dec, "0123456789ABCDEF");
    let mut with_nul_16: String = enc.clone();
    with_nul_16.replace_range(0..4, "AAAA");
    Decode::execute_into(cs80, &with_nul_16, &mut dec).unwrap();
    assert_eq!(dec, "123456789ABCDEF");
    let mut with_bad_16: String = enc.clone();
    with_bad_16.replace_range(0..4, "ZZAA");
    Decode::execute_into(cs80, &with_bad_16, &mut dec).unwrap();
    assert_eq!(dec, "");
    Decode::execute_into(cs80, "AAAA", &mut dec).unwrap();
    assert_eq!(dec, "");
    let _: Result<(), DecodeError> = Decode::execute_into(cs80, "ZZAA", &mut dec);
    let _: Result<(), DecodeError> = Decode::execute_into(cs80, "AA~A", &mut dec);
    let bad_short_ascii: &str = "ABCDEFGHIJ";
    assert!(Encode::execute_into(bad_short_ascii, "hi", &mut enc).is_err());
    assert!(Decode::execute_into(bad_short_ascii, "AAAA", &mut dec).is_err());
    let bad_dup_ascii: String = "A".repeat(70);
    assert!(Decode::execute_into(&bad_dup_ascii, "AAAA", &mut dec).is_err());
    let bad_long_ascii: String = "A".repeat(260);
    assert!(Decode::execute_into(&bad_long_ascii, "AAAA", &mut dec).is_err());
    let mut cs_300: String =
        String::from("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/");
    cs_300.push_str(&"A".repeat(236));
    Encode::execute_into(&cs_300, "hello_long_cs", &mut enc).unwrap();
    Decode::execute_into(&cs_300, &enc, &mut dec).unwrap();
    assert_eq!(dec, "hello_long_cs");
    let _: Result<(), DecodeError> = Decode::execute_into(&cs_300, "A~AAZZAA", &mut dec);
}

#[test]
fn test_decode_non64_ascii_neon_64b_and_error_lanes_r81() {
    let cs80: &str =
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/ABCDEFGHIJKLMNOP";
    let mut enc: String = String::new();
    let mut dec: String = String::new();
    let payload_ascii: String = "0123456789abcdef".repeat(8);
    Encode::execute_into(cs80, &payload_ascii, &mut enc).unwrap();
    Decode::execute_into(cs80, &enc, &mut dec).unwrap();
    assert_eq!(dec, payload_ascii);
    let payload_utf8: String = "Hello_UTF8_é中🚀_0123456789abcdef!".repeat(4);
    Encode::execute_into(cs80, &payload_utf8, &mut enc).unwrap();
    Decode::execute_into(cs80, &enc, &mut dec).unwrap();
    assert_eq!(dec, payload_utf8);
    let mut with_nul: String = enc.clone();
    with_nul.replace_range(16..20, "AAAA");
    Decode::execute_into(cs80, &with_nul, &mut dec).unwrap();
    assert_eq!(dec.len() + 1, payload_utf8.len());
    for bad_off in [0usize, 1, 2, 3, 60, 61, 62, 63] {
        let mut bad: Vec<u8> = enc.as_bytes().to_vec();
        bad[bad_off] = b'~';
        let bad_str: String = String::from_utf8(bad).unwrap();
        let _: Result<(), DecodeError> = Decode::execute_into(cs80, &bad_str, &mut dec);
    }
    let cs_high_idx: &str = "AABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+!";
    let mut enc_hi: String = String::new();
    let mut dec_hi: String = String::new();
    Encode::execute_into(cs_high_idx, "0123456789abcdef0123456789abcdef", &mut enc_hi).unwrap();
    let mut with_hi: Vec<u8> = enc_hi.as_bytes().to_vec();
    with_hi[3] = b'!';
    let with_hi_str: String = String::from_utf8(with_hi).unwrap();
    let _: Result<(), DecodeError> = Decode::execute_into(cs_high_idx, &with_hi_str, &mut dec_hi);
}

#[test]
fn test_non64_ascii_cache_and_long_charset_edges_r84() {
    let mut enc: String = String::new();
    let mut dec: String = String::new();
    let bad_short: String = "A".repeat(80);
    assert!(matches!(
        Encode::execute_into(&bad_short, "abc", &mut enc),
        Err(EncodeError::CharsetError)
    ));
    assert!(matches!(
        Decode::execute_into(&bad_short, "AAAA", &mut dec),
        Err(DecodeError::CharsetError)
    ));
    let bad_long: String = "A".repeat(300);
    assert!(matches!(
        Encode::execute_into(&bad_long, "abc", &mut enc),
        Err(EncodeError::CharsetError)
    ));
    assert!(matches!(
        Decode::execute_into(&bad_long, "AAAA", &mut dec),
        Err(DecodeError::CharsetError)
    ));
    let mut cs_300: String =
        String::from("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/");
    cs_300.push_str(&"A".repeat(236));
    let payload: String = "0123456789abcdef".repeat(16);
    Encode::execute_into(&cs_300, &payload, &mut enc).unwrap();
    Decode::execute_into(&cs_300, &enc, &mut dec).unwrap();
    assert_eq!(dec, payload);
    Decode::execute_into(&cs_300, "////", &mut dec).unwrap();
    assert!(dec.is_empty());
    let cs80: &str =
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/ABCDEFGHIJKLMNOP";
    Encode::execute_into(cs80, &payload, &mut enc).unwrap();
    Decode::execute_into(cs80, &enc, &mut dec).unwrap();
    assert_eq!(dec, payload);
    for bad_off in [0usize, 15, 64, 79, 127] {
        let mut bad: Vec<u8> = enc.as_bytes().to_vec();
        bad[bad_off] = b'~';
        let bad_str: String = String::from_utf8(bad).unwrap();
        let _: Result<(), DecodeError> = Decode::execute_into(cs80, &bad_str, &mut dec);
    }
}

#[test]
fn test_decode_non64_ascii_contig_and_c2_neon_all_lengths_and_errors_r90() {
    let cs_contig: &str = "0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmno012345";
    let cs_c2: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/ABCDEF";
    let mut enc: String = String::new();
    let mut dec: String = String::new();
    for cs in [cs_contig, cs_c2] {
        for len in [8usize, 12, 16, 20, 32, 40, 56, 72] {
            let payload: String = (0..len)
                .map(|i: usize| (b'!' + ((i % 90) as u8)) as char)
                .collect();
            Encode::execute_into(cs, &payload, &mut enc).unwrap();
            Decode::execute_into(cs, &enc, &mut dec).unwrap();
            assert_eq!(dec, payload);
            let direct: String = Decode::execute(cs, &enc).unwrap();
            assert_eq!(direct, payload);
        }
        for bad_len in [8usize, 16, 32] {
            let payload: String = "A".repeat(bad_len);
            Encode::execute_into(cs, &payload, &mut enc).unwrap();
            let mut bad_bytes: Vec<u8> = enc.as_bytes().to_vec();
            bad_bytes[0] = b'~';
            let bad_str: String = String::from_utf8(bad_bytes).unwrap();
            let _: Result<(), DecodeError> = Decode::execute_into(cs, &bad_str, &mut dec);
            assert_ne!(dec, payload);
        }
    }
}

#[test]
fn test_decode_non64_c2_and_general_32b_tail_and_errors_r93() {
    let cs_c2: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_AA";
    let cs_gen: &str = "AZBYabcdefghijklmnopqrstuvwxyz0123456789CDEFGHIJKLMNOPQRSTUVWX-_AA";
    let mut enc: String = String::new();
    let mut dec: String = String::new();
    for cs in [cs_c2, cs_gen] {
        for len in [8usize, 12, 16, 24, 32, 40, 56] {
            let payload: String = (0..len)
                .map(|i: usize| (b'!' + ((i % 90) as u8)) as char)
                .collect();
            Encode::execute_into(cs, &payload, &mut enc).unwrap();
            Decode::execute_into(cs, &enc, &mut dec).unwrap();
            assert_eq!(dec, payload);
        }
        for bad_len in [8usize, 12, 24, 40] {
            let payload: String = "A".repeat(bad_len);
            Encode::execute_into(cs, &payload, &mut enc).unwrap();
            let mut bad_bytes: Vec<u8> = enc.as_bytes().to_vec();
            let tail_pos: usize = bad_bytes.len() - 4;
            bad_bytes[tail_pos] = b'~';
            let bad_str: String = String::from_utf8(bad_bytes).unwrap();
            let _: Result<(), DecodeError> = Decode::execute_into(cs, &bad_str, &mut dec);
            assert_ne!(dec, payload);
        }
    }
}
