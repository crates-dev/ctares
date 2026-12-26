use super::*;

/// Inherent implementation of [`Color`].
impl Color {
    /// Returns the static ANSI SGR parameter slice for this color without allocation.
    ///
    /// # Arguments
    ///
    /// - `DisplayType` - Whether to resolve the text color or the background color.
    ///
    /// # Returns
    ///
    /// - `&'static str` - The static ANSI escape parameter slice.
    #[inline(always)]
    pub(crate) fn as_str(&self, display_type: DisplayType) -> &'static str {
        match display_type {
            DisplayType::Text => match self {
                Color::Red => RED,
                Color::Green => GREEN,
                Color::Blue => BLUE,
                Color::Yellow => YELLOW,
                Color::Black => BLACK,
                Color::White => WHITE,
                Color::Default => DEFAULT,
                Color::Magenta => MAGENTA,
                Color::Cyan => CYAN,
            },
            DisplayType::Background => match self {
                Color::Red => BG_RED,
                Color::Green => BG_GREEN,
                Color::Blue => BG_BLUE,
                Color::Yellow => BG_YELLOW,
                Color::Black => BG_BLACK,
                Color::White => BG_WHITE,
                Color::Default => DEFAULT,
                Color::Magenta => BG_MAGENTA,
                Color::Cyan => BG_CYAN,
            },
        }
    }

    /// Generates color code for foreground colors in 256 colors.
    ///
    /// # Arguments
    ///
    /// - `u32` - RGB color code in hexadecimal format (0x000000 to 0xFFFFFF)
    ///
    /// # Returns
    ///
    /// - `String` - Color code for the foreground color
    #[inline(always)]
    pub fn color256_fg_color(code: u32) -> String {
        if code > MAX_HEX_COLOR {
            return String::new();
        }
        let red: u8 = ((code >> 16) & 0xFF) as u8;
        let green: u8 = ((code >> 8) & 0xFF) as u8;
        let blue: u8 = (code & 0xFF) as u8;
        let color_index: usize = rgb_to_256_color_index(red, green, blue) as usize;
        let len: usize = COLOR256_STR_LEN[color_index] as usize;
        let mut out: Vec<u8> = Vec::with_capacity(8);
        unsafe {
            write_unaligned(out.as_mut_ptr().cast::<u64>(), COLOR256_FG_U64[color_index]);
            out.set_len(len);
            String::from_utf8_unchecked(out)
        }
    }

    /// Generates color code for background colors in 256 colors.
    ///
    /// # Arguments
    ///
    /// - `u32` - RGB color code in hexadecimal format (0x000000 to 0xFFFFFF)
    ///
    /// # Returns
    ///
    /// - `String` - Color code for the background color
    #[inline(always)]
    pub fn color256_bg_color(code: u32) -> String {
        if code > MAX_HEX_COLOR {
            return String::new();
        }
        let red: u8 = ((code >> 16) & 0xFF) as u8;
        let green: u8 = ((code >> 8) & 0xFF) as u8;
        let blue: u8 = (code & 0xFF) as u8;
        let color_index: usize = rgb_to_256_color_index(red, green, blue) as usize;
        let len: usize = COLOR256_STR_LEN[color_index] as usize;
        let mut out: Vec<u8> = Vec::with_capacity(8);
        unsafe {
            write_unaligned(out.as_mut_ptr().cast::<u64>(), COLOR256_BG_U64[color_index]);
            out.set_len(len);
            String::from_utf8_unchecked(out)
        }
    }

    /// Generates color code for true color foreground colors.
    ///
    /// # Arguments
    ///
    /// - `u8` - Red component (0-255)
    /// - `u8` - Green component (0-255)
    /// - `u8` - Blue component (0-255)
    ///
    /// # Returns
    ///
    /// - `String` - Color code for the true color foreground
    #[inline(always)]
    pub fn rgb_fg_color(r: u8, g: u8, b: u8) -> String {
        format_rgb_sgr(RGB_FG_PREFIX.as_bytes(), r, g, b)
    }

    /// Generates color code for true color background colors.
    ///
    /// # Arguments
    ///
    /// - `u8` - Red component (0-255)
    /// - `u8` - Green component (0-255)
    /// - `u8` - Blue component (0-255)
    ///
    /// # Returns
    ///
    /// - `String` - Color code for the true color background
    #[inline(always)]
    pub fn rgb_bg_color(r: u8, g: u8, b: u8) -> String {
        format_rgb_sgr(RGB_BG_PREFIX.as_bytes(), r, g, b)
    }
}

/// Implements [`ColorDisplay`] for [`Color`].
impl ColorDisplay for Color {
    /// Gets the ANSI escape sequence of this color for the requested display kind.
    ///
    /// # Arguments
    ///
    /// - `DisplayType` - Whether to resolve the text color or the background color.
    ///
    /// # Returns
    ///
    /// - `String` - The ANSI escape sequence string.
    #[inline(always)]
    fn get_str(&self, display_type: DisplayType) -> String {
        self.as_str(display_type).to_owned()
    }
}

/// Formatting / debug-printing for [`Color`].
impl Display for Color {
    /// Formats this color as its foreground ANSI escape sequence.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter` - The formatter the escape sequence is written to.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - The result of the formatting operation.
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.as_str(DisplayType::Text))
    }
}

/// Formatting / debug-printing for [`ColorType`].
impl Display for ColorType {
    /// Formats this color type as its foreground ANSI escape sequence.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter` - The formatter the escape sequence is written to.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - The result of the formatting operation.
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ColorType::Use(color) => f.write_str(color.as_str(DisplayType::Text)),
            ColorType::Rgb(r, g, b) => {
                let mut buf: [u8; 16] = [0u8; 16];
                let prefix_bytes: &[u8] = RGB_FG_PREFIX.as_bytes();
                let mut pos: usize = prefix_bytes.len();
                buf[..pos].copy_from_slice(prefix_bytes);
                pos += write_u8_to_bytes(&mut buf, pos, *r);
                buf[pos] = SEMICOLON_BYTE;
                pos += 1;
                pos += write_u8_to_bytes(&mut buf, pos, *g);
                buf[pos] = SEMICOLON_BYTE;
                pos += 1;
                pos += write_u8_to_bytes(&mut buf, pos, *b);
                let formatted: &str = unsafe { from_utf8_unchecked(&buf[..pos]) };
                f.write_str(formatted)
            }
            ColorType::Color256(code) => {
                if *code > MAX_HEX_COLOR {
                    return Ok(());
                }
                let red: u8 = ((code >> 16) & 0xFF) as u8;
                let green: u8 = ((code >> 8) & 0xFF) as u8;
                let blue: u8 = (code & 0xFF) as u8;
                let color_index: usize = rgb_to_256_color_index(red, green, blue) as usize;
                let len: usize = COLOR256_STR_LEN[color_index] as usize;
                let formatted: &str =
                    unsafe { from_utf8_unchecked(&COLOR256_FG_BYTES[color_index][..len]) };
                f.write_str(formatted)
            }
        }
    }
}

/// Implements [`ColorDisplay`] for [`ColorType`].
impl ColorDisplay for ColorType {
    /// Gets the ANSI escape sequence of this color type for the requested display kind.
    ///
    /// # Arguments
    ///
    /// - `DisplayType` - Whether to resolve the text color or the background color.
    ///
    /// # Returns
    ///
    /// - `String` - The ANSI escape sequence string.
    #[inline(always)]
    fn get_str(&self, display_type: DisplayType) -> String {
        match self {
            ColorType::Color256(fg) => match display_type {
                DisplayType::Text => Color::color256_fg_color(*fg),
                DisplayType::Background => Color::color256_bg_color(*fg),
            },
            ColorType::Rgb(r, g, b) => match display_type {
                DisplayType::Text => Color::rgb_fg_color(*r, *g, *b),
                DisplayType::Background => Color::rgb_bg_color(*r, *g, *b),
            },
            ColorType::Use(color) => color.get_str(display_type),
        }
    }
}

/// Default construction for [`ColorType`].
impl Default for ColorType {
    /// Creates the default color type, which renders no escape sequence.
    ///
    /// # Returns
    ///
    /// - `Self` - The default color type.
    #[inline(always)]
    fn default() -> Self {
        ColorType::Use(Color::Default)
    }
}

/// Inherent implementation of [`ColorContrast`].
impl ColorContrast {
    /// Checks whether two relative luminance values meet the 4.5:1 WCAG contrast threshold.
    ///
    /// # Arguments
    ///
    /// - `f64` - Relative luminance of the first color.
    /// - `f64` - Relative luminance of the second color.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when contrast ratio is at least `4.5`.
    #[inline(always)]
    fn has_min_contrast_luminance(lum1: f64, lum2: f64) -> bool {
        let lighter: f64 = lum1.max(lum2);
        let darker: f64 = lum1.min(lum2);
        (lighter + 0.05) >= 4.5 * (darker + 0.05)
    }

    /// Computes contrast ratio directly from two pre-calculated luminance values.
    ///
    /// # Arguments
    ///
    /// - `f64` - Relative luminance of the first color.
    /// - `f64` - Relative luminance of the second color.
    ///
    /// # Returns
    ///
    /// - `f64` - Contrast ratio (1.0-21.0).
    #[inline(always)]
    fn contrast_ratio_from_luminance(lum1: f64, lum2: f64) -> f64 {
        let lighter: f64 = lum1.max(lum2);
        let darker: f64 = lum1.min(lum2);
        (lighter + 0.05) / (darker + 0.05)
    }

    /// Darkens an RGB color against a background with pre-computed luminance.
    ///
    /// # Arguments
    ///
    /// - `(u8, u8, u8)` - Original text color RGB.
    /// - `f64` - Pre-computed relative luminance of the background.
    ///
    /// # Returns
    ///
    /// - `ColorType` - Darkened color with sufficient contrast.
    #[inline(always)]
    fn darken_with_bg_lum(text_rgb: (u8, u8, u8), bg_lum: f64) -> ColorType {
        let (r, g, b): (u8, u8, u8) = text_rgb;
        if r.max(g).max(b) == 0 {
            return ColorType::Rgb(0, 0, 0);
        }
        let scale_factor: f64 = 0.3;
        let new_r: u8 = ((r as f64 * scale_factor) as u8).min(80);
        let new_g: u8 = ((g as f64 * scale_factor) as u8).min(80);
        let new_b: u8 = ((b as f64 * scale_factor) as u8).min(80);
        let new_lum: f64 = Self::calculate_luminance(new_r, new_g, new_b);
        if Self::has_min_contrast_luminance(new_lum, bg_lum) {
            ColorType::Rgb(new_r, new_g, new_b)
        } else {
            ColorType::Rgb(0, 0, 0)
        }
    }

    /// Lightens an RGB color against a background with pre-computed luminance.
    ///
    /// # Arguments
    ///
    /// - `(u8, u8, u8)` - Original text color RGB.
    /// - `f64` - Pre-computed relative luminance of the background.
    ///
    /// # Returns
    ///
    /// - `ColorType` - Lightened color with sufficient contrast.
    #[inline(always)]
    fn lighten_with_bg_lum(text_rgb: (u8, u8, u8), bg_lum: f64) -> ColorType {
        let (r, g, b): (u8, u8, u8) = text_rgb;
        let scale_factor: f64 = 2.5;
        let new_r: u8 = ((r as f64 * scale_factor) as u8).max(200);
        let new_g: u8 = ((g as f64 * scale_factor) as u8).max(200);
        let new_b: u8 = ((b as f64 * scale_factor) as u8).max(200);
        let new_lum: f64 = Self::calculate_luminance(new_r, new_g, new_b);
        if Self::has_min_contrast_luminance(new_lum, bg_lum) {
            ColorType::Rgb(new_r, new_g, new_b)
        } else {
            ColorType::Rgb(255, 255, 255)
        }
    }

    /// Calculates the relative luminance of a color.
    ///
    /// # Arguments
    ///
    /// - `u8` - Red component (0-255)
    /// - `u8` - Green component (0-255)
    /// - `u8` - Blue component (0-255)
    ///
    /// # Returns
    ///
    /// - `f64` - Relative luminance value (0.0-1.0)
    #[inline(always)]
    pub fn calculate_luminance(r: u8, g: u8, b: u8) -> f64 {
        SRGB_LUM_R[r as usize] + SRGB_LUM_G[g as usize] + SRGB_LUM_B[b as usize]
    }

    /// Calculates the contrast ratio between two colors.
    ///
    /// # Arguments
    ///
    /// - `(u8, u8, u8)` - First color RGB values
    /// - `(u8, u8, u8)` - Second color RGB values
    ///
    /// # Returns
    ///
    /// - `f64` - Contrast ratio (1.0-21.0)
    #[inline(always)]
    pub fn calculate_contrast_ratio(color1: (u8, u8, u8), color2: (u8, u8, u8)) -> f64 {
        let lum1: f64 = Self::calculate_luminance(color1.0, color1.1, color1.2);
        let lum2: f64 = Self::calculate_luminance(color2.0, color2.1, color2.2);
        Self::contrast_ratio_from_luminance(lum1, lum2)
    }

    /// Extracts RGB values from ColorType.
    ///
    /// # Arguments
    ///
    /// - `&ColorType` - Color to extract RGB from
    ///
    /// # Returns
    ///
    /// - `(u8, u8, u8)` - RGB values
    #[inline(always)]
    pub fn extract_rgb_from_color_type(color: &ColorType) -> (u8, u8, u8) {
        match color {
            ColorType::Rgb(red, green, blue) => (*red, *green, *blue),
            ColorType::Color256(hex) => {
                let red: u8 = ((hex >> 16) & 0xFF) as u8;
                let green: u8 = ((hex >> 8) & 0xFF) as u8;
                let blue: u8 = (hex & 0xFF) as u8;
                (red, green, blue)
            }
            ColorType::Use(color) => match color {
                Color::Default => (128, 128, 128),
                Color::Black => (0, 0, 0),
                Color::Red => (255, 0, 0),
                Color::Green => (0, 255, 0),
                Color::Yellow => (255, 255, 0),
                Color::Blue => (0, 0, 255),
                Color::Magenta => (255, 0, 255),
                Color::Cyan => (0, 255, 255),
                Color::White => (255, 255, 255),
            },
        }
    }

    /// Checks if two colors have sufficient contrast for readability.
    ///
    /// # Arguments
    ///
    /// - `&ColorType` - Text color
    /// - `&ColorType` - Background color
    ///
    /// # Returns
    ///
    /// - `bool` - Whether contrast is sufficient (ratio >= 4.5)
    #[inline(always)]
    pub fn has_sufficient_contrast(text_color: &ColorType, bg_color: &ColorType) -> bool {
        let text_rgb: (u8, u8, u8) = Self::extract_rgb_from_color_type(text_color);
        let bg_rgb: (u8, u8, u8) = Self::extract_rgb_from_color_type(bg_color);
        let text_lum: f64 = Self::calculate_luminance(text_rgb.0, text_rgb.1, text_rgb.2);
        let bg_lum: f64 = Self::calculate_luminance(bg_rgb.0, bg_rgb.1, bg_rgb.2);
        Self::has_min_contrast_luminance(text_lum, bg_lum)
    }

    /// Automatically adjusts text color to ensure sufficient contrast with background.
    ///
    /// # Arguments
    ///
    /// - `&ColorType` - Original text color
    /// - `&ColorType` - Background color
    ///
    /// # Returns
    ///
    /// - `ColorType` - Adjusted text color with sufficient contrast
    #[inline(always)]
    pub fn ensure_sufficient_contrast(text_color: &ColorType, bg_color: &ColorType) -> ColorType {
        if matches!(*text_color, ColorType::Use(Color::Default))
            && matches!(*bg_color, ColorType::Use(Color::Default))
        {
            return ColorType::Rgb(255, 255, 255);
        }
        let text_rgb: (u8, u8, u8) = Self::extract_rgb_from_color_type(text_color);
        let bg_rgb: (u8, u8, u8) = Self::extract_rgb_from_color_type(bg_color);
        let text_lum: f64 = Self::calculate_luminance(text_rgb.0, text_rgb.1, text_rgb.2);
        let bg_lum: f64 = Self::calculate_luminance(bg_rgb.0, bg_rgb.1, bg_rgb.2);
        if Self::has_min_contrast_luminance(text_lum, bg_lum) {
            return *text_color;
        }
        if bg_lum > 0.5 {
            Self::darken_with_bg_lum(text_rgb, bg_lum)
        } else {
            Self::lighten_with_bg_lum(text_rgb, bg_lum)
        }
    }

    /// Darkens a color while preserving its hue for better contrast against light backgrounds.
    ///
    /// # Arguments
    ///
    /// - `(u8, u8, u8)` - Original text color RGB
    /// - `(u8, u8, u8)` - Background color RGB
    ///
    /// # Returns
    ///
    /// - `ColorType` - Darkened color with sufficient contrast
    #[inline(always)]
    pub fn darken_color_for_contrast(text_rgb: (u8, u8, u8), bg_rgb: (u8, u8, u8)) -> ColorType {
        let bg_lum: f64 = Self::calculate_luminance(bg_rgb.0, bg_rgb.1, bg_rgb.2);
        Self::darken_with_bg_lum(text_rgb, bg_lum)
    }

    /// Lightens a color while preserving its hue for better contrast against dark backgrounds.
    ///
    /// # Arguments
    ///
    /// - `(u8, u8, u8)` - Original text color RGB
    /// - `(u8, u8, u8)` - Background color RGB
    ///
    /// # Returns
    ///
    /// - `ColorType` - Lightened color with sufficient contrast
    #[inline(always)]
    pub fn lighten_color_for_contrast(text_rgb: (u8, u8, u8), bg_rgb: (u8, u8, u8)) -> ColorType {
        let bg_lum: f64 = Self::calculate_luminance(bg_rgb.0, bg_rgb.1, bg_rgb.2);
        Self::lighten_with_bg_lum(text_rgb, bg_lum)
    }
}

/// Default implementation for ColorOutput with empty configuration.
impl<'a> Default for ColorOutput<'a> {
    /// Creates an empty output carrying the default color configuration.
    ///
    /// # Returns
    ///
    /// - `Self` - An empty output with default colors.
    #[inline(always)]
    fn default() -> Self {
        ColorOutput {
            text: DEFAULT,
            color: ColorType::default(),
            bg_color: ColorType::default(),
            bold: false,
            endl: false,
        }
    }
}

impl<'a> ColorOutput<'a> {
    /// Renders this configured segment into an ANSI-styled string without writing to stdout.
    ///
    /// # Returns
    ///
    /// - `String` - Formatted ANSI escape string.
    #[inline]
    pub fn to_ansi_string(&self) -> String {
        let Self {
            text,
            color,
            bg_color,
            bold,
            endl,
        } = self;
        write_styled_segment_owned(text, color, bg_color, *bold, *endl)
    }

    /// Renders this configured segment into a caller-provided reusable buffer without allocating when capacity suffices.
    ///
    /// # Arguments
    ///
    /// - `&mut String` - Destination buffer cleared and filled with the ANSI-styled string.
    #[inline(always)]
    pub fn write_ansi_into(&self, out: &mut String) {
        out.clear();
        let Self {
            text,
            color,
            bg_color,
            bold,
            endl,
        } = self;
        write_styled_segment(out, text, color, bg_color, *bold, *endl);
    }

    /// Executes the output operation with current configuration.
    ///
    /// # Returns
    ///
    /// - `()` - No return value
    #[inline(always)]
    pub fn output(self) {
        let Self {
            text,
            color,
            bg_color,
            bold,
            endl,
        } = self;
        with_output_scratch(|buf: &mut String| {
            write_styled_segment(buf, text, &color, &bg_color, bold, endl);
        });
    }
}

/// Implementation of ColorOutputBuilder methods.
impl<'a> Default for ColorOutputBuilder<'a> {
    /// Creates a builder holding a default output configuration.
    ///
    /// # Returns
    ///
    /// - `Self` - A builder over a default output.
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> ColorOutputBuilder<'a> {
    /// Creates a new ColorOutputBuilder instance.
    ///
    /// # Returns
    ///
    /// - `ColorOutputBuilder<'a>` - The new builder instance.
    #[inline(always)]
    pub fn new() -> Self {
        Self {
            output: ColorOutput::default(),
        }
    }

    /// Creates a new ColorOutputBuilder from existing ColorOutput.
    ///
    /// # Arguments
    ///
    /// - `ColorOutput<'a>` - The output configuration to initialize from
    ///
    /// # Returns
    ///
    /// - `ColorOutputBuilder` - The new builder instance
    #[inline(always)]
    pub fn new_from(output: ColorOutput<'a>) -> Self {
        Self { output }
    }

    /// Sets the output text.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - The text content to display
    ///
    /// # Returns
    ///
    /// - `&mut Self` - The builder for method chaining
    #[inline(always)]
    pub fn text(&mut self, text: &'a str) -> &mut Self {
        self.get_mut_output().text = text;
        self
    }

    /// Sets the text color.
    ///
    /// # Arguments
    ///
    /// - `ColorType` - The color to apply to text
    ///
    /// # Returns
    ///
    /// - `&mut Self` - The builder for method chaining
    #[inline(always)]
    pub fn color(&mut self, color: ColorType) -> &mut Self {
        self.get_mut_output().color = color;
        self
    }

    /// Sets the background color.
    ///
    /// # Arguments
    ///
    /// - `ColorType` - The background color type.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - The builder for chaining.
    #[inline(always)]
    pub fn bg_color(&mut self, bg_color: ColorType) -> &mut Self {
        self.get_mut_output().bg_color = bg_color;
        self
    }

    /// Sets bold text style.
    ///
    /// # Arguments
    ///
    /// - `bool` - Whether to use bold style.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - The builder for chaining.
    #[inline(always)]
    pub fn bold(&mut self, bold: bool) -> &mut Self {
        self.get_mut_output().bold = bold;
        self
    }

    /// Sets whether to add newline at end.
    ///
    /// # Arguments
    ///
    /// - `bool` - Whether to add newline.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - The builder for chaining.
    #[inline(always)]
    pub fn endl(&mut self, endl: bool) -> &mut Self {
        self.get_mut_output().endl = endl;
        self
    }

    /// Builds the final ColorOutput.
    ///
    /// # Arguments
    ///
    /// - `&'_ self` - The builder whose configuration is cloned into the output.
    ///
    /// # Returns
    ///
    /// - `ColorOutput<'_>` - The constructed output.
    #[inline(always)]
    pub fn build(&'_ self) -> ColorOutput<'_> {
        *self.get_output()
    }

    /// ColorOutputs the current state.
    ///
    /// # Returns
    ///
    /// - `()` - No return value.
    #[inline(always)]
    pub fn output(&self) {
        ColorOutput::output(*self.get_output());
    }
}

impl<'a> Default for ColorOutputList<'a> {
    /// Provides a default implementation for ColorOutputList.
    ///
    /// # Returns
    ///
    /// - `ColorOutputList` - New instance containing a single default ColorOutput
    #[inline(always)]
    fn default() -> Self {
        ColorOutputList(vec![ColorOutput::<'a>::default()])
    }
}

impl<'a> Deref for ColorOutputList<'a> {
    type Target = Vec<ColorOutput<'a>>;

    /// Dereferences ColorOutputList to its internal Vec of ColorOutputs.
    ///
    /// # Returns
    ///
    /// - `&Self::Target` - Reference to the internal vector of outputs
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<'a> IntoIterator for &'a ColorOutputList<'a> {
    type Item = &'a ColorOutput<'a>;
    type IntoIter = Iter<'a, ColorOutput<'a>>;

    /// Returns an iterator over the elements of the internal Vec.
    ///
    /// # Returns
    ///
    /// - `Self::IntoIter` - Iterator over references to ColorOutput elements
    #[inline(always)]
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> ColorOutputList<'a> {
    /// Provides an iterator over the elements in the internal `Vec<ColorOutput<'a>>`.
    ///
    /// # Returns
    /// - `Iter<'_, ColorOutput<'a>>` - An iterator over references to `ColorOutput` elements.
    #[inline(always)]
    pub fn iter(&self) -> Iter<'_, ColorOutput<'a>> {
        self.0.iter()
    }

    /// ColorOutputs the content of each `ColorOutput` in the list.
    ///
    /// This method iterates through its elements and outputs every `ColorOutput`.
    ///
    /// # Returns
    /// - `()` : Nothing is returned.
    #[inline(always)]
    pub fn output(self) {
        Self::output_list(&self.0);
    }

    /// Executes a sequence of output operations.
    ///
    /// # Arguments
    ///
    /// - `&[ColorOutput<'_>]` - Slice of output configurations to execute.
    pub fn output_list(output_list: &[ColorOutput<'_>]) {
        with_output_scratch(|buf: &mut String| {
            for item in output_list {
                write_styled_segment(
                    buf,
                    item.text,
                    &item.color,
                    &item.bg_color,
                    item.bold,
                    item.endl,
                );
            }
        });
    }

    /// Renders every segment in this list into a single ANSI-styled string without writing to stdout.
    ///
    /// # Returns
    ///
    /// - `String` - Concatenated ANSI escape string.
    #[inline]
    pub fn to_ansi_string(&self) -> String {
        let Self(items) = self;
        let mut cap: usize = 0;
        for item in items {
            let ColorOutput { text, .. } = item;
            cap += text.len() + 24;
        }
        let mut out: String = String::with_capacity(cap);
        for item in items {
            let ColorOutput {
                text,
                color,
                bg_color,
                bold,
                endl,
            } = item;
            write_styled_segment(&mut out, text, color, bg_color, *bold, *endl);
        }
        out
    }

    /// Renders every segment in this list into a caller-provided reusable buffer without reallocating when capacity suffices.
    ///
    /// # Arguments
    ///
    /// - `&mut String` - Destination buffer cleared and filled with concatenated ANSI-styled segments.
    #[inline]
    pub fn write_ansi_into(&self, out: &mut String) {
        out.clear();
        let Self(items) = self;
        let mut cap: usize = 0;
        for item in items {
            let ColorOutput { text, .. } = item;
            cap += text.len() + 24;
        }
        out.reserve(cap);
        for item in items {
            let ColorOutput {
                text,
                color,
                bg_color,
                bold,
                endl,
            } = item;
            write_styled_segment(out, text, color, bg_color, *bold, *endl);
        }
    }
}

impl<'a> Default for ColorOutputListBuilder<'a> {
    /// Creates a builder holding an empty output list.
    ///
    /// # Returns
    ///
    /// - `Self` - A builder over an empty output list.
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> ColorOutputListBuilder<'a> {
    /// Creates a new empty ColorOutputListBuilder.
    ///
    /// # Returns
    ///
    /// - `ColorOutputListBuilder` - New instance with empty output list
    #[inline(always)]
    pub fn new() -> Self {
        Self {
            output_list: vec![],
        }
    }

    /// Creates a new ColorOutputListBuilder from existing outputs.
    ///
    /// # Arguments
    ///
    /// - `Vec<ColorOutput<'a>>` - Collection of outputs to initialize with
    ///
    /// # Returns
    ///
    /// - `ColorOutputListBuilder` - New instance containing the specified outputs
    #[inline(always)]
    pub fn new_from(output_list: Vec<ColorOutput<'a>>) -> Self {
        Self { output_list }
    }

    /// Adds an output to the list.
    ///
    /// # Arguments
    ///
    /// - `ColorOutput<'a>` - The output configuration to add
    ///
    /// # Returns
    ///
    /// - `&mut Self` - The builder for method chaining
    #[inline(always)]
    pub fn add(&mut self, output: ColorOutput<'a>) -> &mut Self {
        self.get_mut_output_list().push(output);
        self
    }

    /// Removes an output item from the list at the specified index.
    ///
    /// # Arguments
    ///
    /// - `usize` - The index of the output item to be removed.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - A mutable reference to the current instance, allowing for method chaining.
    pub fn remove(&mut self, idx: usize) -> &mut Self {
        if idx >= self.get_output_list().len() {
            return self;
        }
        self.get_mut_output_list().remove(idx);
        self
    }

    /// Clears all output items from the output list.
    ///
    #[inline(always)]
    pub fn clear(&mut self) {
        self.get_mut_output_list().clear();
    }

    /// Runs all output items in the list, executing their output logic.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - A mutable reference to the current instance, allowing for method chaining.
    pub fn run(&mut self) -> &mut Self {
        ColorOutputList::output_list(self.get_output_list());
        self.clear();
        self
    }

    /// Queries the output item at the specified index.
    ///
    /// # Arguments
    ///
    /// - `&'_ self` - An immutable reference to the current builder.
    /// - `usize` - The index of the output item to query.
    ///
    /// # Returns
    ///
    /// - `ColorOutput<'_>` - The output item at the specified index, or a default output if the index is out of bounds.
    pub fn query_idx(&'_ self, idx: usize) -> ColorOutput<'_> {
        if idx >= self.get_output_list().len() {
            return ColorOutput::default();
        }
        self.get_output_list()[idx]
    }

    /// Runs the output item at the specified index.
    ///
    /// # Arguments
    ///
    /// - `usize` - The index of the output item to run.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - A mutable reference to the current instance, allowing for method chaining.
    pub fn run_idx(&mut self, idx: usize) -> &mut Self {
        if idx >= self.get_output_list().len() {
            return self;
        }
        let output: ColorOutput<'_> = self.query_idx(idx);
        output.output();
        self
    }
}
