/// Single space character used for indentation and padding.
pub(crate) const TEXT_SPACE: char = ' ';

/// Horizontal tab character.
pub(crate) const TEXT_TAB: char = '\t';

/// Carriage return character normalized away during LF conversion.
pub(crate) const TEXT_CR: char = '\r';

/// Line feed character enforced across all formatted text files.
pub(crate) const TEXT_LF: char = '\n';

/// Standard Prettier tab width configured in VS Code settings (`prettier.tabWidth: 2`).
pub(crate) const PRETTIER_TAB_WIDTH: usize = 2;

/// Standard Prettier print width default (`80` columns).
pub(crate) const PRETTIER_PRINT_WIDTH: usize = 80;

/// Pre-built 32-space block used to append space runs in bulk.
pub(crate) const TEXT_SPACES_CHUNK: &str = "                                ";

/// SWAR low-bit broadcast mask (`0x01` per byte).
pub(crate) const TEXT_SWAR_LO: u64 = 0x0101_0101_0101_0101;

/// SWAR high-bit broadcast mask (`0x80` per byte).
pub(crate) const TEXT_SWAR_HI: u64 = 0x8080_8080_8080_8080;
