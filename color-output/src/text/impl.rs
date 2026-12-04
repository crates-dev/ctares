use super::*;

/// Default implementation for Text with empty content and default styling.
impl<'a> Default for Text<'a> {
    /// Creates empty text with default colors and no trailing newline.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty text with default styling.
    #[inline(always)]
    fn default() -> Self {
        Text {
            text: DEFAULT,
            color: ColorType::default(),
            bg_color: ColorType::default(),
            bold: false,
            endl: false,
        }
    }
}

impl<'a> Text<'a> {
    /// Appends the formatted ANSI display string directly into `buf`.
    ///
    /// # Arguments
    ///
    /// - `&mut String` - Destination string buffer.
    #[inline(always)]
    pub(crate) fn write_display_str(&self, buf: &mut String) {
        write_styled_segment(
            buf,
            self.get_text(),
            self.get_color(),
            self.get_bg_color(),
            self.get_bold(),
            self.get_endl(),
        );
    }

    /// Gets the display string as a `Cow` (clone on write).
    ///
    /// This method generates a formatted string that represents the text with
    /// the appropriate color and background color. If the text is bold, it applies
    /// bold formatting to the text color.
    ///
    /// # Returns
    /// - `Cow<'a, str>` - An owned copy of the formatted string.
    #[inline(always)]
    pub fn get_display_str_cow(&self) -> Cow<'a, str> {
        Cow::Owned(write_styled_segment_owned(
            self.get_text(),
            self.get_color(),
            self.get_bg_color(),
            self.get_bold(),
            self.get_endl(),
        ))
    }
}
