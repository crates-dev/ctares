use super::*;

#[test]
fn test_color() {
    let color: Color = Color::Default;
    let color_str: &String = &color.to_string();
    assert_eq!(color_str, "");
}

#[test]
fn test_color_get_str() {
    let color_str: &str = &Color::Default.get_str(DisplayType::Text);
    let res_color_str: &String = &Color::Default.to_string();
    assert_eq!(color_str, res_color_str);
}

#[test]
fn test_bg_color() {
    let bg_color: Color = Color::Default;
    let bg_color_str: &String = &bg_color.to_string();
    assert_eq!(bg_color_str, "");
}

#[test]
fn test_bg_color_get_str() {
    let bg_color_str: &str = &Color::Default.get_str(DisplayType::Background);
    let ans_bg_color_str: &String = &Color::Default.to_string();
    assert_eq!(bg_color_str, ans_bg_color_str);
}

#[test]
fn test_output_struct_function() {
    ColorOutput::output(
        ColorOutputBuilder::new()
            .text("test_output_struct")
            .color(ColorType::Use(Color::Default))
            .bg_color(ColorType::Color256(0x000000))
            .endl(true)
            .build(),
    );
}

#[test]
fn test_output_struct_output_method() {
    ColorOutputBuilder::new()
        .text("test_output_struct_output")
        .color(ColorType::Use(Color::Default))
        .bg_color(ColorType::Use(Color::Blue))
        .endl(true)
        .build()
        .output();
    ColorOutputBuilder::new()
        .text("test_output_struct_output")
        .color(ColorType::Use(Color::White))
        .bg_color(ColorType::Use(Color::Blue))
        .endl(true)
        .build()
        .output();
}

#[test]
fn test_output_builder_new_from() {
    ColorOutput::output(
        ColorOutputBuilder::new()
            .text("test_output_builder")
            .color(ColorType::Color256(0xffffff))
            .bg_color(ColorType::Color256(0xffffff))
            .bold(true)
            .endl(true)
            .build(),
    );
    ColorOutput::output(
        ColorOutputBuilder::new_from(ColorOutput::default())
            .text("test_output_builder")
            .color(ColorType::Color256(0xffffff))
            .bg_color(ColorType::Color256(0xffffff))
            .bold(true)
            .endl(true)
            .build(),
    );
}

#[test]
fn test_output_builder() {
    ColorOutputBuilder::new()
        .text("test_output_builder_output")
        .bg_color(ColorType::Color256(0xffffff))
        .color(ColorType::Color256(0xffffff))
        .bold(true)
        .endl(true)
        .build()
        .output();
}

#[test]
fn test_output_list_struct() {
    ColorOutputList(vec![
        ColorOutputBuilder::new()
            .text("test_output_list_struct_1")
            .color(ColorType::Use(Color::Default))
            .bg_color(ColorType::Color256(0x000000))
            .endl(false)
            .build(),
        ColorOutputBuilder::new()
            .text("test_output_struct_output_2")
            .color(ColorType::Use(Color::Default))
            .bg_color(ColorType::Use(Color::Blue))
            .endl(true)
            .build(),
    ])
    .output();
}

#[test]
fn test_new_output_list_builder() {
    ColorOutputListBuilder::new()
        .add(
            ColorOutputBuilder::new()
                .text("text")
                .bg_color(ColorType::Use(Color::Blue))
                .endl(false)
                .build(),
        )
        .add(
            ColorOutputBuilder::new()
                .text("test_new_output_list_builder_1")
                .color(ColorType::Use(Color::Default))
                .bg_color(ColorType::Color256(0x3f3f3f))
                .endl(false)
                .build(),
        )
        .add(
            ColorOutputBuilder::new()
                .text("test_new_output_list_builder_2")
                .color(ColorType::Use(Color::Default))
                .bg_color(ColorType::Use(Color::Cyan))
                .endl(true)
                .build(),
        )
        .run();
}

#[test]
fn test_new_from_output_list_builder() {
    ColorOutputListBuilder::new_from(vec![ColorOutput::default()])
        .add(
            ColorOutputBuilder::new()
                .text("text")
                .bg_color(ColorType::Use(Color::Blue))
                .endl(false)
                .build(),
        )
        .add(
            ColorOutputBuilder::new()
                .text("test_new_from_output_list_builder_1")
                .color(ColorType::Use(Color::Default))
                .bg_color(ColorType::Color256(0x3f3f3f))
                .endl(false)
                .build(),
        )
        .add(
            ColorOutputBuilder::new()
                .text("test_new_from_output_list_builder_2")
                .color(ColorType::Use(Color::Default))
                .bg_color(ColorType::Use(Color::Cyan))
                .endl(true)
                .build(),
        )
        .run();
}

#[test]
fn test_luminance_lut_and_formatting_regressions() {
    for val in 0u8..=255u8 {
        let s: f64 = val as f64 / 255.0;
        let expected: f64 = if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        };
        let actual: f64 = ColorContrast::calculate_luminance(val, val, val);
        assert!((actual - expected).abs() < 1e-12);
    }
    assert_eq!(Color::color256_fg_color(0x000000), "38;5;16");
    assert_eq!(Color::color256_bg_color(0xFFFFFF), "48;5;231");
    assert_eq!(Color::color256_fg_color(0x808080), "38;5;243");
    assert_eq!(Color::color256_fg_color(0x01000000), "");
    assert_eq!(Color::color256_bg_color(0x01000000), "");
    assert_eq!(Color::rgb_fg_color(1, 20, 255), "38;2;1;20;255");
    assert_eq!(Color::rgb_bg_color(0, 128, 255), "48;2;0;128;255");
    assert_eq!(format!("{}", ColorType::Rgb(12, 34, 56)), "38;2;12;34;56");
    assert_eq!(format!("{}", ColorType::Color256(0x000000)), "38;5;16");
    assert_eq!(format!("{}", ColorType::Color256(0x01000000)), "");
    assert_eq!(
        format!("{}", Color::Red),
        Color::Red.get_str(DisplayType::Text)
    );
    assert_eq!(
        format!("{}", Color::Cyan),
        Color::Cyan.get_str(DisplayType::Text)
    );
    let dark_adjusted: ColorType = ColorContrast::ensure_sufficient_contrast(
        &ColorType::Rgb(200, 200, 200),
        &ColorType::Rgb(240, 240, 240),
    );
    assert!(matches!(dark_adjusted, ColorType::Rgb(r, g, b) if r < 200 && g < 200 && b < 200));
    let mut text: Text<'_> = Text::default();
    text.set_text("hello")
        .set_color(ColorType::Rgb(10, 20, 30))
        .set_bg_color(ColorType::Use(Color::Black))
        .set_bold(true)
        .set_endl(true);
    assert_eq!(
        text.get_display_str_cow().as_ref(),
        "\x1b[1;40;38;2;10;20;30mhello\x1b[0m\n"
    );
}

#[test]
fn test_color_all_variants_and_contrast_paths() {
    let all_colors: [Color; 9] = [
        Color::Red,
        Color::Green,
        Color::Blue,
        Color::Yellow,
        Color::Black,
        Color::White,
        Color::Default,
        Color::Magenta,
        Color::Cyan,
    ];
    for color in all_colors {
        let fg: String = color.get_str(DisplayType::Text);
        let bg: String = color.get_str(DisplayType::Background);
        let ty: ColorType = ColorType::Use(color);
        assert_eq!(format!("{ty}"), fg);
        assert_eq!(ty.get_str(DisplayType::Text), fg);
        assert_eq!(ty.get_str(DisplayType::Background), bg);
        let rgb_tuple: (u8, u8, u8) = ColorContrast::extract_rgb_from_color_type(&ty);
        assert!(ColorContrast::calculate_luminance(rgb_tuple.0, rgb_tuple.1, rgb_tuple.2) >= 0.0);
    }
    let c256: ColorType = ColorType::Color256(0x112233);
    assert_eq!(
        c256.get_str(DisplayType::Text),
        Color::color256_fg_color(0x112233)
    );
    assert_eq!(
        c256.get_str(DisplayType::Background),
        Color::color256_bg_color(0x112233)
    );
    let c256_eq_rg: String = Color::color256_fg_color(0x222244);
    assert!(c256_eq_rg.starts_with("38;5;"));
    let rgb_ty: ColorType = ColorType::Rgb(12, 34, 56);
    assert_eq!(rgb_ty.get_str(DisplayType::Text), "38;2;12;34;56");
    assert_eq!(rgb_ty.get_str(DisplayType::Background), "48;2;12;34;56");
    assert!(ColorContrast::calculate_contrast_ratio((0, 0, 0), (255, 255, 255)) > 20.0);
    assert!(ColorContrast::has_sufficient_contrast(
        &ColorType::Rgb(0, 0, 0),
        &ColorType::Rgb(255, 255, 255),
    ));
    assert!(!ColorContrast::has_sufficient_contrast(
        &ColorType::Rgb(100, 100, 100),
        &ColorType::Rgb(110, 110, 110),
    ));
    assert_eq!(
        ColorContrast::darken_color_for_contrast((0, 0, 0), (255, 255, 255)),
        ColorType::Rgb(0, 0, 0)
    );
    assert_eq!(
        ColorContrast::darken_color_for_contrast((255, 255, 255), (100, 100, 100)),
        ColorType::Rgb(0, 0, 0)
    );
    assert_eq!(
        ColorContrast::lighten_color_for_contrast((10, 10, 10), (150, 150, 150)),
        ColorType::Rgb(255, 255, 255)
    );
    let lightened_ok: ColorType =
        ColorContrast::lighten_color_for_contrast((100, 100, 100), (0, 0, 0));
    assert!(matches!(lightened_ok, ColorType::Rgb(_, _, _)));
    let mut builder: ColorOutputBuilder<'_> = ColorOutputBuilder::default();
    builder
        .text("rgb_bg_and_invalid_256")
        .color(ColorType::Color256(0x01000000))
        .bg_color(ColorType::Rgb(10, 20, 30))
        .endl(true);
    builder.output();
    let long_text: String = "a".repeat(9000);
    ColorOutput::output(
        ColorOutputBuilder::new()
            .text(&long_text)
            .color(ColorType::Use(Color::Green))
            .bg_color(ColorType::Rgb(1, 2, 3))
            .endl(true)
            .build(),
    );
    let list_default: ColorOutputList<'_> = ColorOutputList::default();
    assert_eq!(list_default.len(), 1);
    let iter_count: usize = list_default.iter().count();
    assert_eq!(iter_count, 1);
    let into_iter_count: usize = (&list_default).into_iter().count();
    assert_eq!(into_iter_count, 1);
    let mut list_builder: ColorOutputListBuilder<'_> = ColorOutputListBuilder::default();
    let mut b1: ColorOutputBuilder<'_> = ColorOutputBuilder::new();
    let item1: ColorOutput<'_> = b1
        .text(&long_text)
        .color(ColorType::Use(Color::Magenta))
        .bg_color(ColorType::Use(Color::White))
        .build();
    let mut b2: ColorOutputBuilder<'_> = ColorOutputBuilder::new();
    let item2: ColorOutput<'_> = b2.text("second").build();
    list_builder.add(item1);
    list_builder.add(item2);
    assert_eq!(list_builder.query_idx(1), item2);
    assert_eq!(list_builder.query_idx(99), ColorOutput::default());
    list_builder.run_idx(99);
    list_builder.run_idx(1);
    list_builder.remove(99);
    list_builder.remove(1);
    list_builder.run();
}

#[test]
fn test_color_to_ansi_string_and_strip_ansi() {
    let mut b1: ColorOutputBuilder<'_> = ColorOutputBuilder::new();
    let seg: ColorOutput<'_> = b1
        .text("hello")
        .color(ColorType::Use(Color::Red))
        .bold(true)
        .endl(false)
        .build();
    let rendered: String = seg.to_ansi_string();
    assert!(rendered.contains("hello"));
    assert!(rendered.starts_with("\x1b["));
    assert_eq!(ColorPrinter::strip_ansi(&rendered), "hello");
    let mut b2: ColorOutputBuilder<'_> = ColorOutputBuilder::new();
    let seg2: ColorOutput<'_> = b2.text(" world").endl(true).build();
    let list: ColorOutputList<'_> = ColorOutputList(vec![seg, seg2]);
    let list_ansi: String = list.to_ansi_string();
    assert_eq!(ColorPrinter::strip_ansi(&list_ansi), "hello world\n");
    assert_eq!(ColorPrinter::strip_ansi("plain text"), "plain text");
    assert_eq!(ColorPrinter::strip_ansi("a\x1bX"), "a\x1bX");
    assert_eq!(ColorPrinter::strip_ansi("a\x1b[31"), "a");
    assert_eq!(ColorPrinter::strip_ansi("a\x1b"), "a\x1b");
    let mut reuse: String = String::from("stale");
    seg.write_ansi_into(&mut reuse);
    assert_eq!(reuse, rendered);
    list.write_ansi_into(&mut reuse);
    assert_eq!(reuse, list_ansi);
    let empty_items: [ColorOutput<'_>; 0] = [];
    ColorOutputList::write_batch_ansi_into(&empty_items, &mut reuse);
    assert!(reuse.is_empty());
    let mut b_a: ColorOutputBuilder<'_> = ColorOutputBuilder::new();
    let mut b_b: ColorOutputBuilder<'_> = ColorOutputBuilder::new();
    let mut b_c: ColorOutputBuilder<'_> = ColorOutputBuilder::new();
    let mut b_d: ColorOutputBuilder<'_> = ColorOutputBuilder::new();
    let mut b_e: ColorOutputBuilder<'_> = ColorOutputBuilder::new();
    let mut b_f: ColorOutputBuilder<'_> = ColorOutputBuilder::new();
    let mut b_g: ColorOutputBuilder<'_> = ColorOutputBuilder::new();
    let long_seg: String = "X".repeat(70);
    let items: [ColorOutput<'_>; 9] = [
        *b_a.text("")
            .color(ColorType::Use(Color::Green))
            .bold(true)
            .endl(false)
            .get_output(),
        *b_b.text("a")
            .color(ColorType::Rgb(120, 200, 255))
            .bg_color(ColorType::Rgb(10, 20, 30))
            .bold(true)
            .endl(true)
            .get_output(),
        *b_c.text("abcd")
            .color(ColorType::Use(Color::Green))
            .bold(true)
            .endl(false)
            .get_output(),
        *b_d.text("01234567")
            .color(ColorType::Rgb(120, 200, 255))
            .bg_color(ColorType::Rgb(10, 20, 30))
            .bold(true)
            .endl(false)
            .get_output(),
        *b_e.text("0123456789abcdef")
            .color(ColorType::Rgb(1, 2, 3))
            .bg_color(ColorType::Use(Color::Default))
            .bold(false)
            .endl(false)
            .get_output(),
        *b_f.text("0123456789abcdef0123456789abcdef")
            .color(ColorType::Rgb(100, 150, 200))
            .bg_color(ColorType::Rgb(10, 20, 30))
            .bold(true)
            .endl(true)
            .get_output(),
        *b_g.text(&long_seg)
            .color(ColorType::Use(Color::Cyan))
            .endl(false)
            .get_output(),
        *b_e.get_output(),
        *b_f.get_output(),
    ];
    ColorOutputList::write_batch_ansi_into(&items, &mut reuse);
    let mut expected_concat: String = String::new();
    for item in &items {
        expected_concat.push_str(&item.to_ansi_string());
    }
    assert_eq!(reuse, expected_concat);
}

#[test]
fn test_use_prefix_lut_exhaustive_all_162_pairs() {
    let all_colors: [Color; 9] = [
        Color::Default,
        Color::Black,
        Color::Red,
        Color::Green,
        Color::Yellow,
        Color::Blue,
        Color::Magenta,
        Color::Cyan,
        Color::White,
    ];
    let mut batch: Vec<ColorOutput<'static>> = Vec::with_capacity(324);
    let mut expected_batch: String = String::new();
    let mut single_buf: String = String::new();
    for &fg in &all_colors {
        for &bg in &all_colors {
            for bold in [false, true] {
                for endl in [false, true] {
                    let fg_t: ColorType = ColorType::Use(fg);
                    let bg_t: ColorType = ColorType::Use(bg);
                    let adj: ColorType = if matches!(fg, Color::Default) {
                        ColorContrast::ensure_sufficient_contrast(&fg_t, &bg_t)
                    } else {
                        fg_t
                    };
                    let mut exp: String = String::from("\x1b[");
                    if bold {
                        exp.push_str("1;");
                    }
                    exp.push_str(&bg_t.get_str(DisplayType::Background));
                    exp.push(';');
                    exp.push_str(&adj.get_str(DisplayType::Text));
                    exp.push('m');
                    exp.push_str("hi");
                    exp.push_str("\x1b[0m");
                    if endl {
                        exp.push('\n');
                    }
                    let mut builder: ColorOutputBuilder<'static> = ColorOutputBuilder::new();
                    let seg: ColorOutput<'static> = *builder
                        .text("hi")
                        .color(fg_t)
                        .bg_color(bg_t)
                        .bold(bold)
                        .endl(endl)
                        .get_output();
                    assert_eq!(seg.to_ansi_string(), exp);
                    seg.write_ansi_into(&mut single_buf);
                    assert_eq!(single_buf, exp);
                    batch.push(seg);
                    expected_batch.push_str(&exp);
                }
            }
        }
    }
    let mut batch_buf: String = String::new();
    ColorOutputList::write_batch_ansi_into(&batch, &mut batch_buf);
    assert_eq!(batch_buf, expected_batch);
}

#[test]
fn test_copy_text_fast_65_to_600b_styled_outputs_r81() {
    let mut out: String = String::new();
    for &len in &[65usize, 80, 128, 144, 160, 256, 512, 600] {
        let payload: String = "a".repeat(len);
        let mut builder: ColorOutputBuilder<'_> = ColorOutputBuilder::new();
        let seg: ColorOutput<'_> = *builder
            .text(&payload)
            .color(ColorType::Use(Color::Green))
            .bg_color(ColorType::Use(Color::Default))
            .bold(true)
            .endl(true)
            .get_output();
        seg.write_ansi_into(&mut out);
        assert_eq!(out, format!("\x1b[1;;32m{}\x1b[0m\n", payload));
        assert_eq!(seg.to_ansi_string(), out);
    }
}

#[test]
fn test_color_contrast_use_lut_all_81_pairs_r90() {
    let all_colors: [Color; 9] = [
        Color::Default,
        Color::Black,
        Color::Red,
        Color::Green,
        Color::Yellow,
        Color::Blue,
        Color::Magenta,
        Color::Cyan,
        Color::White,
    ];
    for &fg in &all_colors {
        for &bg in &all_colors {
            let fg_t: ColorType = ColorType::Use(fg);
            let bg_t: ColorType = ColorType::Use(bg);
            let fg_rgb: (u8, u8, u8) = ColorContrast::extract_rgb_from_color_type(&fg_t);
            let bg_rgb: (u8, u8, u8) = ColorContrast::extract_rgb_from_color_type(&bg_t);
            let expected_ok: bool = ColorContrast::calculate_contrast_ratio(fg_rgb, bg_rgb) >= 4.5;
            assert_eq!(
                ColorContrast::has_sufficient_contrast(&fg_t, &bg_t),
                expected_ok
            );
            let adjusted: ColorType = ColorContrast::ensure_sufficient_contrast(&fg_t, &bg_t);
            if expected_ok {
                assert_eq!(adjusted, fg_t);
            } else {
                let expected_adj: ColorType = ColorContrast::ensure_sufficient_contrast(
                    &ColorType::Rgb(fg_rgb.0, fg_rgb.1, fg_rgb.2),
                    &ColorType::Rgb(bg_rgb.0, bg_rgb.1, bg_rgb.2),
                );
                assert_eq!(adjusted, expected_adj);
            }
        }
    }
}
