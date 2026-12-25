/// YAML frontmatter fence delimiter at the start of a Markdown document.
pub(crate) const MD_FRONTMATTER_YAML: &str = "---";

/// TOML frontmatter fence delimiter at the start of a Markdown document.
pub(crate) const MD_FRONTMATTER_TOML: &str = "+++";

/// Opening/closing triple-asterisk emphasis delimiter (`***`).
pub(crate) const MD_TRIPLE_STAR: &str = "***";

/// Opening/closing triple-underscore emphasis delimiter (`___`).
pub(crate) const MD_TRIPLE_UNDER: &str = "___";

/// Backtick fenced code block prefix (` ``` `).
pub(crate) const MD_FENCE_BACKTICK: &str = "```";

/// Tilde fenced code block prefix (`~~~`).
pub(crate) const MD_FENCE_TILDE: &str = "~~~";

/// Prettier-aligned opening delimiter for bold-italic (`**_..._**`).
pub(crate) const MD_PRETTIER_BOLD_ITALIC_OPEN: &str = "**_";

/// Prettier-aligned closing delimiter for bold-italic (`**_..._**`).
pub(crate) const MD_PRETTIER_BOLD_ITALIC_CLOSE: &str = "_**";

/// Maximum recursion depth for embedded `markdown` / `md` fenced code blocks.
pub(crate) const MD_MAX_EMBED_DEPTH: usize = 4;

/// Embedded YAML fence info language (`yaml`).
pub(crate) const MD_EMBED_YAML_FULL: &str = "yaml";

/// Embedded JSON fence info language formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_JSON: &str = "json";

/// Embedded JSONC fence info language formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_JSONC: &str = "jsonc";

/// Embedded JSON5 fence info language formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_JSON5: &str = "json5";

/// Embedded CSS fence info language formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_CSS: &str = "css";

/// Embedded SCSS fence info language formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_SCSS: &str = "scss";

/// Embedded Less fence info language formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_LESS: &str = "less";

/// Embedded HTML fence info language formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_HTML: &str = "html";

/// Embedded Vue fence info language formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_VUE: &str = "vue";

/// Embedded JavaScript fence info language (`javascript`).
pub(crate) const MD_EMBED_JAVASCRIPT: &str = "javascript";

/// Embedded TypeScript fence info language (`typescript`).
pub(crate) const MD_EMBED_TYPESCRIPT: &str = "typescript";

/// Embedded Markdown fence info language (`markdown`).
pub(crate) const MD_EMBED_MARKDOWN_FULL: &str = "markdown";

/// Synthetic path hint for embedded CommonJS fenced code blocks.
pub(crate) const MD_HINT_CJS: &str = "code.cjs";

/// Synthetic path hint for embedded JSX fenced code blocks.
pub(crate) const MD_HINT_JSX: &str = "code.jsx";

/// Synthetic path hint for embedded JavaScript fenced code blocks.
pub(crate) const MD_HINT_JS: &str = "code.js";

/// Synthetic path hint for embedded CommonJS TypeScript fenced code blocks.
pub(crate) const MD_HINT_CTS: &str = "code.cts";

/// Synthetic path hint for embedded TSX fenced code blocks.
pub(crate) const MD_HINT_TSX: &str = "code.tsx";

/// Synthetic path hint for embedded TypeScript fenced code blocks.
pub(crate) const MD_HINT_TS: &str = "code.ts";

/// Synthetic path hint for embedded Vue fenced code blocks.
pub(crate) const MD_HINT_VUE: &str = "code.vue";

/// ASCII asterisk byte used for Markdown emphasis, list markers, and thematic breaks.
pub(crate) const MD_BYTE_STAR: u8 = b'*';

/// ASCII underscore byte used for Markdown emphasis and thematic breaks.
pub(crate) const MD_BYTE_UNDER: u8 = b'_';

/// ASCII backtick byte used for inline code spans and fenced code blocks.
pub(crate) const MD_BYTE_BACKTICK: u8 = b'`';

/// ASCII tilde byte used for fenced code blocks.
pub(crate) const MD_BYTE_TILDE: u8 = b'~';

/// ASCII closing bracket byte used in Markdown links and reference definitions.
pub(crate) const MD_BYTE_RBRACKET: u8 = b']';

/// ASCII opening parenthesis byte used in Markdown link tails and titles.
pub(crate) const MD_BYTE_LPAREN: u8 = b'(';

/// ASCII closing parenthesis byte used in Markdown link tails, titles, and ordered lists.
pub(crate) const MD_BYTE_RPAREN: u8 = b')';

/// ASCII less-than byte used in Markdown autolinks, tags, and angle-bracket destinations.
pub(crate) const MD_BYTE_LT: u8 = b'<';

/// ASCII greater-than byte used in Markdown blockquotes, autolinks, and tags.
pub(crate) const MD_BYTE_GT: u8 = b'>';

/// ASCII double-quote byte used in Markdown link titles.
pub(crate) const MD_BYTE_DQUOTE: u8 = b'"';

/// ASCII single-quote byte used in Markdown link titles.
pub(crate) const MD_BYTE_SQUOTE: u8 = b'\'';

/// ASCII forward-slash byte used in closing HTML tags.
pub(crate) const MD_BYTE_SLASH: u8 = b'/';

/// 256-byte lookup table marking plain-ASCII characters safe for zero-CST Markdown fast-path text.
pub(crate) const MD_FAST_PLAIN_LUT: [u8; 256] = {
    let mut lut: [u8; 256] = [0; 256];
    let mut i: usize = 0;
    while i < 256 {
        let b: u8 = i as u8;
        if b.is_ascii_alphanumeric()
            || b == b'.'
            || b == b'-'
            || b == b':'
            || b == b'/'
            || b == b'('
            || b == b')'
            || b == b'!'
            || b == b'+'
            || b == b','
            || b == b';'
            || b == b'?'
            || b == b'='
        {
            lut[i] = 1;
        }
        i += 1;
    }
    lut
};

/// ASCII exclamation byte used in HTML declarations and comments.
pub(crate) const MD_BYTE_BANG: u8 = b'!';

/// ASCII dot byte used in ordered list markers.
pub(crate) const MD_BYTE_DOT: u8 = b'.';

/// ASCII hash byte used in ATX headings.
pub(crate) const MD_BYTE_HASH: u8 = b'#';

/// ASCII hyphen byte used in unordered list markers and dash thematic breaks.
pub(crate) const MD_BYTE_DASH: u8 = b'-';

/// ASCII plus byte used in unordered list markers.
pub(crate) const MD_BYTE_PLUS: u8 = b'+';

/// ASCII colon byte used in link reference definitions.
pub(crate) const MD_BYTE_COLON: u8 = b':';

/// ASCII pipe byte used in GFM tables.
pub(crate) const MD_BYTE_PIPE: u8 = b'|';

/// ASCII space byte (` `).
pub(crate) const MD_BYTE_SPACE: u8 = b' ';

/// ASCII horizontal tab byte (`\t`).
pub(crate) const MD_BYTE_TAB: u8 = b'\t';

/// ASCII backslash byte (`\`).
pub(crate) const MD_BYTE_BACKSLASH: u8 = b'\\';

/// ASCII digit zero byte (`0`).
pub(crate) const MD_BYTE_ZERO: u8 = b'0';

/// ASCII line feed byte (`\n`).
pub(crate) const MD_BYTE_LF: u8 = b'\n';

/// ASCII carriage return byte (`\r`).
pub(crate) const MD_BYTE_CR: u8 = b'\r';

/// Maximum GFM table columns supported on the stack by the fast Markdown formatter.
pub(crate) const MD_FAST_TABLE_MAX_COLS: usize = 16;

/// Maximum GFM table rows (including header) supported on the stack by the fast Markdown formatter.
pub(crate) const MD_FAST_TABLE_MAX_ROWS: usize = 32;

/// Minimum Prettier GFM table column width (`3` characters for `---`).
pub(crate) const MD_FAST_TABLE_MIN_WIDTH: usize = 3;

/// Maximum ATX heading level (`######`).
pub(crate) const MD_MAX_HEADING_LEVEL: usize = 6;

/// Pre-built 6-hash prefix slice for emitting ATX headings.
pub(crate) const MD_HASHES_CHUNK: &str = "######";

/// Pre-built 32-dash block used to emit GFM table separator bars in bulk.
pub(crate) const MD_DASHES_CHUNK: &str = "--------------------------------";

/// Formatted unordered list bullet prefix (`- `).
pub(crate) const MD_UNORDERED_PREFIX: &str = "- ";

/// Formatted ordered list delimiter suffix (`. `).
pub(crate) const MD_ORDERED_SEP: &str = ". ";

/// Formatted GFM table cell boundary (`| `).
pub(crate) const MD_TABLE_CELL_OPEN: &str = "| ";

/// Formatted GFM table trailing cell boundary (` |\n`).
pub(crate) const MD_TABLE_ROW_CLOSE: &str = " |\n";

/// Formatted GFM table inner cell separator (` | `).
pub(crate) const MD_TABLE_CELL_SEP: &str = " | ";

/// Short embedded YAML language alias (`yml`).
pub(crate) const MD_EMBED_YML: &str = "yml";

/// Languages formatted by Prettier inside Markdown fences that require delegating to `tidy`.
pub(crate) const MD_FAST_DELEGATE_LANGS: &[&str] = &[
    "jsonc",
    "json5",
    "markdown",
    "md",
    "javascript",
    "js",
    "mjs",
    "cjs",
    "jsx",
    "typescript",
    "ts",
    "mts",
    "cts",
    "tsx",
    "css",
    "scss",
    "less",
    "html",
    "vue",
];
