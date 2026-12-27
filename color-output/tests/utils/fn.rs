use super::*;

#[test]
fn test_proc_macro_output_struct() {
    output_macro!(
        ColorOutputBuilder::new()
            .text("test_proc_macro")
            .color(ColorType::default())
            .bg_color(ColorType::Use(Color::Yellow))
            .endl(true)
            .build()
    );
}

#[test]
fn test_proc_macro_output_builder() {
    output_macro!(
        ColorOutputBuilder::new()
            .text("test_output_builder")
            .color(ColorType::Use(Color::Cyan))
            .bold(true)
            .endl(true)
            .build()
    );
}

#[test]
fn test_proc_macro_multiple() {
    output_macro!(
        ColorOutputBuilder::new()
            .text("test_proc_macro")
            .color(ColorType::default())
            .bg_color(ColorType::Use(Color::Yellow))
            .endl(true)
            .build(),
        ColorOutputBuilder::new()
            .text("test_output_builder1")
            .color(ColorType::Color256(0xffffff))
            .bold(true)
            .endl(true)
            .build(),
        ColorOutputBuilder::new()
            .text("test_output_builder2")
            .color(ColorType::Color256(0xffffff))
            .bold(true)
            .endl(true)
            .build(),
        ColorOutputBuilder::new()
            .text("test_proc_macro")
            .color(ColorType::default())
            .bg_color(ColorType::Use(Color::Yellow))
            .endl(true)
            .build()
    );
}

#[test]
fn test_print_type() {
    let msg: &str = "1\n2\n3\r\n4";
    println_success!("{msg}");
    println!("==========");
    println_warning!("{msg}");
    println!("==========");
    println_error!("{msg}");
    println!("==========");
    let msg: &str = "1234";
    println_success!("{msg}{msg}");
    println!("==========");
    println_warning!("{msg}{msg}");
    println!("==========");
    println_error!("{msg}{msg}");
    println!("==========");
    ColorPrinter::println_text(ColorType::default(), ColorType::default(), "");
    let long_msg: String = "z".repeat(9000);
    ColorPrinter::println_text(ColorType::default(), ColorType::default(), &long_msg);
}

#[test]
fn test_strip_ansi_simd_and_into() {
    let plain_long: String =
        "abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ".to_owned();
    assert_eq!(ColorPrinter::strip_ansi(&plain_long), plain_long);
    assert_eq!(ColorPrinter::strip_ansi("short"), "short");
    let esc_first_half: String = format!("01234\x1b[31mred\x1b[0m{}", "a".repeat(40));
    assert_eq!(
        ColorPrinter::strip_ansi(&esc_first_half),
        format!("01234red{}", "a".repeat(40))
    );
    let esc_second_half: String = format!("{}\x1b[32mgreen\x1b[0m", "b".repeat(20));
    assert_eq!(
        ColorPrinter::strip_ansi(&esc_second_half),
        format!("{}green", "b".repeat(20))
    );
    let esc_mid_16: String = format!("{}\x1b[1mX\x1b[0m", "c".repeat(36));
    assert_eq!(
        ColorPrinter::strip_ansi(&esc_mid_16),
        format!("{}X", "c".repeat(36))
    );
    assert_eq!(ColorPrinter::strip_ansi("\x1bXhello\x1b"), "\x1bXhello\x1b");
    assert_eq!(ColorPrinter::strip_ansi("\x1b[31;1"), "");
    assert_eq!(ColorPrinter::strip_ansi("\x1b[31m"), "");
    let mut reusable: String = String::from("stale-content");
    ColorPrinter::strip_ansi_into(&esc_second_half, &mut reusable);
    assert_eq!(reusable, format!("{}green", "b".repeat(20)));
    ColorPrinter::strip_ansi_into("plain-reused", &mut reusable);
    assert_eq!(reusable, "plain-reused");
    ColorPrinter::strip_ansi_into("", &mut reusable);
    assert_eq!(reusable, "");
    let long_mid_styled: String = format!(
        "\x1b[1m{}\x1b[0m{}\x1b[33mend\x1b[0m",
        "d".repeat(24),
        "e".repeat(40)
    );
    assert_eq!(
        ColorPrinter::strip_ansi(&long_mid_styled),
        format!("{}{}end", "d".repeat(24), "e".repeat(40))
    );
    let exact_16_after_csi: String = format!("\x1b[1m{}", "f".repeat(16));
    assert_eq!(
        ColorPrinter::strip_ansi(&exact_16_after_csi),
        "f".repeat(16)
    );
    let exact_16_then_csi: String = format!("\x1b[1m{}\x1b[0m", "g".repeat(16));
    assert_eq!(ColorPrinter::strip_ansi(&exact_16_then_csi), "g".repeat(16));
    let esc_in_tail_after_16: String = format!("\x1b[1m{}\x1b[0m", "h".repeat(18));
    assert_eq!(
        ColorPrinter::strip_ansi(&esc_in_tail_after_16),
        "h".repeat(18)
    );
    assert_eq!(ColorPrinter::strip_ansi("\x1b[0m\x1bX\x1b[0m"), "\x1bX");
    let esc_in_16b_chunk: String = format!("{}\x1b[1mX\x1b[0m{}", "c".repeat(36), "z".repeat(12));
    assert_eq!(
        ColorPrinter::strip_ansi(&esc_in_16b_chunk),
        format!("{}X{}", "c".repeat(36), "z".repeat(12))
    );
    let mut prealloc: String = String::with_capacity(64);
    ColorPrinter::strip_ansi_into("\x1b[31mhi\x1b[0m", &mut prealloc);
    assert_eq!(prealloc, "hi");
    let plain_70: String = "p".repeat(70);
    assert_eq!(ColorPrinter::strip_ansi(&plain_70), plain_70);
    let block64_plain_then_esc: String = format!("{}\x1b[31mred\x1b[0m", "q".repeat(64));
    assert_eq!(
        ColorPrinter::strip_ansi(&block64_plain_then_esc),
        format!("{}red", "q".repeat(64))
    );
    let block64_cross_csi: String = format!("{}\x1b[38;5;208morange\x1b[0m", "r".repeat(60));
    assert_eq!(
        ColorPrinter::strip_ansi(&block64_cross_csi),
        format!("{}orange", "r".repeat(60))
    );
    let block64_nested_esc: String = format!(
        "{}\x1b[1;\x1b[32mgreen\x1b[0m{}",
        "a".repeat(10),
        "b".repeat(50)
    );
    assert_eq!(
        ColorPrinter::strip_ansi(&block64_nested_esc),
        format!("{}32mgreen{}", "a".repeat(10), "b".repeat(50))
    );
    let block64_lone_esc: String = format!("{}\x1bX{}", "a".repeat(10), "b".repeat(60));
    assert_eq!(
        ColorPrinter::strip_ansi(&block64_lone_esc),
        format!("{}\x1bX{}", "a".repeat(10), "b".repeat(60))
    );
    let block64_copy_tiers: String = format!(
        "\x1b[1ma\x1b[0m{}\x1b[1m{}\x1b[0m{}\x1b[1m{}\x1b[0m{}\x1b[1m{}\x1b[0m{}",
        "1234",
        "12345678",
        "a".repeat(16),
        "b".repeat(32),
        "c".repeat(40),
        "d".repeat(20),
        "e".repeat(10)
    );
    assert_eq!(
        ColorPrinter::strip_ansi(&block64_copy_tiers),
        format!(
            "a123412345678{}{}{}{}{}",
            "a".repeat(16),
            "b".repeat(32),
            "c".repeat(40),
            "d".repeat(20),
            "e".repeat(10)
        )
    );
    let post_esc_plain64: String = format!("\x1b[31mred\x1b[0m{}", "q".repeat(140));
    assert_eq!(
        ColorPrinter::strip_ansi(&post_esc_plain64),
        format!("red{}", "q".repeat(140))
    );
    let post_esc_lone_in_64: String = format!("\x1b[1ma\x1bX{}", "b".repeat(70));
    assert_eq!(
        ColorPrinter::strip_ansi(&post_esc_lone_in_64),
        format!("a\x1bX{}", "b".repeat(70))
    );
    let post_esc_eof_esc: String = format!("\x1b[1m{}\x1b", "a".repeat(59));
    assert_eq!(
        ColorPrinter::strip_ansi(&post_esc_eof_esc),
        format!("{}\x1b", "a".repeat(59))
    );
    let post_esc_unterminated_csi: String = format!("\x1b[1m{}\x1b[31", "a".repeat(56));
    assert_eq!(
        ColorPrinter::strip_ansi(&post_esc_unterminated_csi),
        "a".repeat(56)
    );
    let csi_ends_at_63: String = format!("\x1b[1m{}\x1b[0m{}", "a".repeat(56), "z".repeat(8));
    assert_eq!(
        ColorPrinter::strip_ansi(&csi_ends_at_63),
        format!("{}{}", "a".repeat(56), "z".repeat(8))
    );
    let esc_at_62_csi: String = format!("\x1b[1m{}\x1b[32mok\x1b[0m", "b".repeat(58));
    assert_eq!(
        ColorPrinter::strip_ansi(&esc_at_62_csi),
        format!("{}ok", "b".repeat(58))
    );
    let esc_at_63_csi: String = format!("\x1b[1m{}\x1b[32mok\x1b[0m", "c".repeat(59));
    assert_eq!(
        ColorPrinter::strip_ansi(&esc_at_63_csi),
        format!("{}ok", "c".repeat(59))
    );
    let esc_at_62_unterminated: String = format!("\x1b[1m{}\x1b[32", "f".repeat(58));
    assert_eq!(
        ColorPrinter::strip_ansi(&esc_at_62_unterminated),
        "f".repeat(58)
    );
    let lone_esc_at_63: String = format!("\x1b[1m{}\x1bZ{}", "d".repeat(59), "e".repeat(10));
    assert_eq!(
        ColorPrinter::strip_ansi(&lone_esc_at_63),
        format!("{}\x1bZ{}", "d".repeat(59), "e".repeat(10))
    );
}

#[test]
fn test_strip_ansi_16byte_simd_block_edges_r63() {
    let nested_esc_16: String = format!("\x1b[1;\x1b[32mgreen\x1b[0m{}", "a".repeat(8));
    assert_eq!(
        ColorPrinter::strip_ansi(&nested_esc_16),
        format!("32mgreen{}", "a".repeat(8))
    );
    let esc_at_14_csi: String = format!("\x1b[1m{}\x1b[32mok\x1b[0m", "b".repeat(10));
    assert_eq!(
        ColorPrinter::strip_ansi(&esc_at_14_csi),
        format!("{}ok", "b".repeat(10))
    );
    let esc_at_15_csi: String = format!("\x1b[1m{}\x1b[32mok\x1b[0m", "c".repeat(11));
    assert_eq!(
        ColorPrinter::strip_ansi(&esc_at_15_csi),
        format!("{}ok", "c".repeat(11))
    );
    let csi_crosses_16: String = format!("\x1b[1m{}\x1b[38;5;208morange", "d".repeat(6));
    assert_eq!(
        ColorPrinter::strip_ansi(&csi_crosses_16),
        format!("{}orange", "d".repeat(6))
    );
    let csi_ends_at_15: String = format!("\x1b[1m{}\x1b[0m{}", "e".repeat(8), "z".repeat(4));
    assert_eq!(
        ColorPrinter::strip_ansi(&csi_ends_at_15),
        format!("{}{}", "e".repeat(8), "z".repeat(4))
    );
    let csi_unterm_16: String = format!("\x1b[1m{}\x1b[31;1;42", "f".repeat(8));
    assert_eq!(ColorPrinter::strip_ansi(&csi_unterm_16), "f".repeat(8));
    let lone_esc_16: String = format!("\x1b[1ma\x1bX{}", "g".repeat(14));
    assert_eq!(
        ColorPrinter::strip_ansi(&lone_esc_16),
        format!("a\x1bX{}", "g".repeat(14))
    );
    let eof_esc_16: String = format!("\x1b[1m{}\x1b", "h".repeat(11));
    assert_eq!(
        ColorPrinter::strip_ansi(&eof_esc_16),
        format!("{}\x1b", "h".repeat(11))
    );
}

#[test]
fn test_strip_ansi_plain_and_rgb_display_r73() {
    assert_eq!(ColorPrinter::strip_ansi(""), "");
    let plain: &str = "plain ascii text without escape codes 0123456789abcdefghijklmnopqrstuvwxyz";
    assert_eq!(ColorPrinter::strip_ansi(plain), plain);
    assert_eq!(ColorPrinter::strip_ansi("\x1b[31mred\x1b[0m"), "red");
    assert_eq!(
        ColorPrinter::strip_ansi("prefix \x1b[32mgreen\x1b[0m"),
        "prefix green"
    );
    assert_eq!(format!("{}", ColorType::Rgb(0, 128, 255)), "38;2;0;128;255");
    assert_eq!(format!("{}", ColorType::Rgb(9, 10, 100)), "38;2;9;10;100");
}

#[test]
fn test_find_esc_simd_64b_all_four_lanes_and_single_pass_into_r81() {
    let plain_128: String = "0123456789abcdef".repeat(8);
    assert_eq!(ColorPrinter::strip_ansi(&plain_128), plain_128);
    let mut buf: String = String::new();
    ColorPrinter::strip_ansi_into(&plain_128, &mut buf);
    assert_eq!(buf, plain_128);
    for &lane_off in &[5usize, 20, 36, 52] {
        let input: String = format!(
            "{}\x1b[32m{}\x1b[0m{}",
            "a".repeat(lane_off),
            "b".repeat(20),
            "c".repeat(64)
        );
        let expected: String = format!(
            "{}{}{}",
            "a".repeat(lane_off),
            "b".repeat(20),
            "c".repeat(64)
        );
        assert_eq!(ColorPrinter::strip_ansi(&input), expected);
        ColorPrinter::strip_ansi_into(&input, &mut buf);
        assert_eq!(buf, expected);
    }
    let short_plain: &str = "short_plain_text_under_64";
    ColorPrinter::strip_ansi_into(short_plain, &mut buf);
    assert_eq!(buf, short_plain);
    ColorPrinter::strip_ansi_into("\x1b[31mshort\x1b[0m", &mut buf);
    assert_eq!(buf, "short");
}

#[test]
fn test_strip_ansi_short_swar_and_16_to_63_single_pass_r93() {
    let mut buf: String = String::new();
    let cases: [(&str, &str); 10] = [
        ("abc", "abc"),
        ("0123456789ab", "0123456789ab"),
        ("a\x1b[31mb\x1b[0m", "ab"),
        ("12345678\x1b[0mx", "12345678x"),
        ("ab\x1b[0m", "ab"),
        ("0123456789abcdef", "0123456789abcdef"),
        (
            "INFO: request completed in 14ms ok",
            "INFO: request completed in 14ms ok",
        ),
        (
            "\x1b[1;31mERROR\x1b[0m: connection reset",
            "ERROR: connection reset",
        ),
        (
            "prefix \x1b[32mgreen\x1b[0m suffix text",
            "prefix green suffix text",
        ),
        ("0123456789\x1bX", "0123456789\x1bX"),
    ];
    for (input, expected) in cases {
        assert_eq!(ColorPrinter::strip_ansi(input), expected);
        ColorPrinter::strip_ansi_into(input, &mut buf);
        assert_eq!(buf, expected);
    }
}
