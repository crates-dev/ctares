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

/// Embedded YAML fence info languages formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_YAML: &[&str] = &["yaml", "yml"];

/// Embedded JSON fence info language formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_JSON: &str = "json";

/// Embedded JSONC fence info language formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_JSONC: &str = "jsonc";

/// Embedded JSON5 fence info language formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_JSON5: &str = "json5";

/// Embedded JavaScript fence info languages formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_JS: &[&str] = &["js", "javascript", "mjs", "cjs", "jsx"];

/// Embedded TypeScript fence info languages formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_TS: &[&str] = &["ts", "typescript", "mts", "cts", "tsx"];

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

/// Embedded Markdown fence info languages formatted by Prettier 3.7.4.
pub(crate) const MD_EMBED_MARKDOWN: &[&str] = &["markdown", "md"];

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
