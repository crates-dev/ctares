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
    output(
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
    output(
        ColorOutputBuilder::new()
            .text("test_output_builder")
            .color(ColorType::Color256(0xffffff))
            .bg_color(ColorType::Color256(0xffffff))
            .bold(true)
            .endl(true)
            .build(),
    );
    output(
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
    assert_eq!(color256_fg_color(0x000000), "38;5;16");
    assert_eq!(color256_bg_color(0xFFFFFF), "48;5;231");
    assert_eq!(color256_fg_color(0x808080), "38;5;243");
    assert_eq!(color256_fg_color(0x01000000), "");
    assert_eq!(color256_bg_color(0x01000000), "");
    assert_eq!(rgb_fg_color(1, 20, 255), "38;2;1;20;255");
    assert_eq!(rgb_bg_color(0, 128, 255), "48;2;0;128;255");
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
