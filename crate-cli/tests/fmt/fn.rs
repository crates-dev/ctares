use super::*;

#[tokio::test]
async fn test_format_path_integration() {
    let tmp_dir: PathBuf = temp_dir().join("crate_cli_format_path_integration");
    let _: Result<(), Error> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let test_file: PathBuf = tmp_dir.join("test.rs");
    write(&test_file, "fn main() {\n    println!(\"hello\");\n}\n")
        .await
        .unwrap();
    let result: Result<(), io::Error> = WorkspaceFormatter::format_path(&tmp_dir).await;
    assert!(result.is_ok());
    let _: Result<(), Error> = remove_dir_all(&tmp_dir).await;
}

#[test]
fn test_markdown_table_headings_lists_match_prettier() {
    let input: &str = "#  Title  \r\n\r\n\r\n## Sub\n* item 1\n* item 2\n  * nested\n1. first\n2. second\n\n| Name | Description | Align |\n|---|---:|---|\n| a | 中文测试 | x |\n| longer | ok | y |\n";
    let expected: &str = "# Title\n\n## Sub\n\n- item 1\n- item 2\n  - nested\n\n1. first\n2. second\n\n| Name   | Description | Align |\n| ------ | ----------: | ----- |\n| a      |    中文测试 | x     |\n| longer |          ok | y     |\n";
    let formatted: String = MarkdownFormatter::format_markdown(input);
    assert_eq!(formatted, expected);
    assert_eq!(MarkdownFormatter::format_markdown(&formatted), formatted);
}

#[test]
fn test_markdown_table_all_alignments_and_escaped_pipes() {
    let input: &str = "| Left | Center | Right | None |\n|:---|:---:|---:|---|\n| 1 | 2 | 3 | 4 |\n| long text | `a \\| b` | 100 | 中文 |\n";
    let expected: &str = "| Left      |  Center  | Right | None |\n| :-------- | :------: | ----: | ---- |\n| 1         |    2     |     3 | 4    |\n| long text | `a \\| b` |   100 | 中文 |\n";
    let formatted: String = MarkdownFormatter::format_markdown(input);
    assert_eq!(formatted, expected);
    assert_eq!(MarkdownFormatter::format_markdown(&formatted), formatted);
}

#[test]
fn test_markdown_frontmatter_and_embedded_code_blocks() {
    let input: &str = "---\ntitle: \"Hello\"\ntags: [\"a\", \"b\"]\n---\n\n# Demo\n\n```json\n{\"a\":1,\"b\":[1,2]}\n```\n\n```yaml\nname: \"test\"\nsteps:\n- run: echo hi\n```\n\n```rust\nfn main() {   println!(\"hi\"); }\n```\n";
    let expected: &str = "---\ntitle: 'Hello'\ntags: ['a', 'b']\n---\n\n# Demo\n\n```json\n{ \"a\": 1, \"b\": [1, 2] }\n```\n\n```yaml\nname: 'test'\nsteps:\n  - run: echo hi\n```\n\n```rust\nfn main() {   println!(\"hi\"); }\n```\n";
    let formatted: String = MarkdownFormatter::format_markdown(input);
    assert_eq!(formatted, expected);
    assert_eq!(MarkdownFormatter::format_markdown(&formatted), formatted);
}

#[test]
fn test_markdown_lists_alerts_breaks_html_and_nested_code() {
    let input: &str = "* a\n  * b\n    + c\n1) one\n2) two\n\n- [ ] todo\n- [x] done\n\n> [!WARNING]\n> First line.\n>\n> Second line.\n\n***\n\n<center>\n\n## euv\n\n</center>\n";
    let expected: &str = "- a\n  - b\n    - c\n\n1. one\n2. two\n\n- [ ] todo\n- [x] done\n\n> [!WARNING]\n> First line.\n>\n> Second line.\n\n---\n\n<center>\n\n## euv\n\n</center>\n";
    let formatted: String = MarkdownFormatter::format_markdown(input);
    assert_eq!(formatted, expected);
    assert_eq!(MarkdownFormatter::format_markdown(&formatted), formatted);
    let nested_in: &str = "- item\n\n  ```json\n  {\"k\":1}\n  ```\n";
    let nested_expected: &str = "- item\n\n  ```json\n  { \"k\": 1 }\n  ```\n";
    assert_eq!(
        MarkdownFormatter::format_markdown(nested_in),
        nested_expected
    );
    let emphasis_in: &str = "*Italic tagline* with **bold** and `*code*` and a*b*c.\n";
    let emphasis_expected: &str = "_Italic tagline_ with **bold** and `*code*` and a*b*c.\n";
    assert_eq!(
        MarkdownFormatter::format_markdown(emphasis_in),
        emphasis_expected
    );
}

#[test]
fn test_markdown_ordered_list_nesting_loose_lists_and_governance_paths() {
    let nested_in: &str = concat!(
        "# AGENTS.md\n\n",
        "1. **First item**:\n",
        "   - Nested bullet one\n",
        "   - Nested bullet two\n\n",
        "   ```sh\n",
        "   cargo fmt --all -- --check\n",
        "   ```\n\n",
        "2. **Second item**:\n",
        "   1. Sub-one\n",
        "   2. Sub-two\n\n",
        "   ```js\n",
        "   const x = \"double\"\n",
        "   ```\n\n",
        "## Ten\n\n",
        "10. **Tenth item**:\n",
        "    - Four-space child\n",
    );
    let nested_expected: &str = concat!(
        "# AGENTS.md\n\n",
        "1. **First item**:\n",
        "   - Nested bullet one\n",
        "   - Nested bullet two\n\n",
        "   ```sh\n",
        "   cargo fmt --all -- --check\n",
        "   ```\n\n",
        "2. **Second item**:\n",
        "   1. Sub-one\n",
        "   2. Sub-two\n\n",
        "   ```js\n",
        "   const x = 'double';\n",
        "   ```\n\n",
        "## Ten\n\n",
        "10. **Tenth item**:\n",
        "    - Four-space child\n",
    );
    let governance_paths: [&str; 4] = ["AGENTS.md", "Agent.md", "SKILL.md", "README.md"];
    for rel in governance_paths {
        let formatted: String = WorkspaceFormatter::format_text_by_path(Path::new(rel), nested_in);
        assert_eq!(formatted, nested_expected);
        assert_eq!(
            WorkspaceFormatter::format_text_by_path(Path::new(rel), &formatted),
            formatted
        );
    }
    let two_space_in: &str = concat!(
        "1. Outer item:\n",
        "  - Un-nested sibling\n\n",
        "  ```sh\n",
        "  echo hi\n",
        "  ```\n",
    );
    let two_space_expected: &str = concat!(
        "1. Outer item:\n\n",
        "- Un-nested sibling\n\n",
        "```sh\n",
        "echo hi\n",
        "```\n",
    );
    let two_space_out: String = MarkdownFormatter::format_markdown(two_space_in);
    assert_eq!(two_space_out, two_space_expected);
    assert_eq!(
        MarkdownFormatter::format_markdown(&two_space_out),
        two_space_out
    );
    let loose_in: &str = "- first paragraph\n\n- second paragraph\n\n- third paragraph\n";
    let loose_out: String = MarkdownFormatter::format_markdown(loose_in);
    assert_eq!(loose_out, loose_in);
    assert_eq!(MarkdownFormatter::format_markdown(&loose_out), loose_out);
}

#[test]
fn test_markdown_setext_emoji_table_breaks_comments_emphasis_titles_and_empty_fences() {
    let setext_and_emphasis_in: &str = concat!(
        "Title\n",
        "=====\n\n",
        "Subtitle\n",
        "--------\n\n",
        "Text *em*, **strong**, ***triple-star***, ___triple-under___, **_mixed1_**, _**mixed2**_, ~~strike~~.\n\n",
        "Line with hard break  \n",
        "next line.\n\n",
        "<!--\n",
        "multiline\n",
        "comment\n",
        "-->\n",
    );
    let setext_and_emphasis_expected: &str = concat!(
        "# Title\n\n",
        "## Subtitle\n\n",
        "Text _em_, **strong**, **_triple-star_**, **_triple-under_**, **_mixed1_**, _**mixed2**_, ~~strike~~.\n\n",
        "Line with hard break  \n",
        "next line.\n\n",
        "<!--\n",
        "multiline\n",
        "comment\n",
        "-->\n",
    );
    let out: String = MarkdownFormatter::format_markdown(setext_and_emphasis_in);
    assert_eq!(out, setext_and_emphasis_expected);
    assert_eq!(MarkdownFormatter::format_markdown(&out), out);
    let emoji_table_in: &str = concat!(
        "| Name | Status | Star |\n",
        "|:---|:---:|---:|\n",
        "| 中文 | ✅ | ⭐ |\n",
        "| alpha | ⚠️ | ok |\n",
    );
    let emoji_table_expected: &str = concat!(
        "| Name  | Status | Star |\n",
        "| :---- | :----: | ---: |\n",
        "| 中文  |   ✅   |   ⭐ |\n",
        "| alpha |   ⚠️   |   ok |\n",
    );
    let emoji_out: String = MarkdownFormatter::format_markdown(emoji_table_in);
    assert_eq!(emoji_out, emoji_table_expected);
    assert_eq!(MarkdownFormatter::format_markdown(&emoji_out), emoji_out);
    let titles_in: &str = concat!(
        "Link [a](https://example.com \"Double\"), ",
        "[b](https://example.com (Paren)), ",
        "[c](<https://example.com/a b> \"Angle\"), ",
        "[d](https://example.com \"it's ok\"), ",
        "[e](https://example.com \"it's \\\"both\\\"\"), ",
        "[f](https://example.com \"say \\\"hi\\\"\").\n\n",
        "![img](https://example.com/a.png \"Img\")\n\n",
        "[ref]: https://example.com \"Ref\"\n",
    );
    let titles_expected: &str = concat!(
        "Link [a](https://example.com 'Double'), ",
        "[b](https://example.com 'Paren'), ",
        "[c](<https://example.com/a b> 'Angle'), ",
        "[d](https://example.com \"it's ok\"), ",
        "[e](https://example.com (it's \"both\")), ",
        "[f](https://example.com 'say \"hi\"').\n\n",
        "![img](https://example.com/a.png 'Img')\n\n",
        "[ref]: https://example.com 'Ref'\n",
    );
    let titles_out: String = MarkdownFormatter::format_markdown(titles_in);
    assert_eq!(titles_out, titles_expected);
    assert_eq!(MarkdownFormatter::format_markdown(&titles_out), titles_out);
    let empty_fence_in: &str = "```\n```\n\n> ```\n> ```\n";
    let empty_fence_expected: &str = "```\n\n```\n\n> ```\n>\n> ```\n";
    let empty_fence_out: String = MarkdownFormatter::format_markdown(empty_fence_in);
    assert_eq!(empty_fence_out, empty_fence_expected);
    assert_eq!(
        MarkdownFormatter::format_markdown(&empty_fence_out),
        empty_fence_out
    );
}

#[test]
fn test_markdown_frontmatter_wrap_and_embedded_fence_allowlist() {
    let input: &str = concat!(
        "---\n",
        "name: demo\n",
        "description: \"Double\"\n",
        "metadata:\n",
        "  hermes:\n",
        "    related_skills: [alpha-skill, beta-skill, gamma-skill, delta-skill, epsilon-skill]\n",
        "---\n\n",
        "```js\n",
        "const f = x => \"hi\"\n",
        "```\n\n",
        "```ts\n",
        "const g = (n: number): string => \"v\" + n\n",
        "```\n\n",
        "```json\n",
        "{\"a\":1,\"b\":[2,3]}\n",
        "```\n\n",
        "```yaml\n",
        "key: \"value\"\n",
        "```\n\n",
        "```css\n",
        "body{font-family:\"Inter\",sans-serif}\n",
        "```\n\n",
        "```html\n",
        "<!DOCTYPE html><div><span>hi</span></div>\n",
        "```\n\n",
        "```toml\n",
        "a=\"raw\"\n",
        "```\n\n",
        "```sh\n",
        "echo   \"raw\"\n",
        "```\n\n",
        "```bash\n",
        "echo   \"raw\"\n",
        "```\n\n",
        "```rust\n",
        "fn main(){println!(\"raw\");}\n",
        "```\n",
    );
    let expected: &str = concat!(
        "---\n",
        "name: demo\n",
        "description: 'Double'\n",
        "metadata:\n",
        "  hermes:\n",
        "    related_skills:\n",
        "      [alpha-skill, beta-skill, gamma-skill, delta-skill, epsilon-skill]\n",
        "---\n\n",
        "```js\n",
        "const f = (x) => 'hi';\n",
        "```\n\n",
        "```ts\n",
        "const g = (n: number): string => 'v' + n;\n",
        "```\n\n",
        "```json\n",
        "{ \"a\": 1, \"b\": [2, 3] }\n",
        "```\n\n",
        "```yaml\n",
        "key: 'value'\n",
        "```\n\n",
        "```css\n",
        "body {\n",
        "  font-family: 'Inter', sans-serif;\n",
        "}\n",
        "```\n\n",
        "```html\n",
        "<!DOCTYPE html>\n",
        "<div><span>hi</span></div>\n",
        "```\n\n",
        "```toml\n",
        "a=\"raw\"\n",
        "```\n\n",
        "```sh\n",
        "echo   \"raw\"\n",
        "```\n\n",
        "```bash\n",
        "echo   \"raw\"\n",
        "```\n\n",
        "```rust\n",
        "fn main(){println!(\"raw\");}\n",
        "```\n",
    );
    let formatted: String = MarkdownFormatter::format_markdown(input);
    assert_eq!(formatted, expected);
    assert_eq!(MarkdownFormatter::format_markdown(&formatted), formatted);
}

#[test]
fn test_yaml_workflow_and_compose_match_prettier() {
    let workflow_in: &str = "name: Rust\n\non:\n  push:\n    branches: [\"master\"]\n  pull_request:\n    branches:\n    - master\n\njobs:\n  build:\n    runs-on: \"ubuntu-latest\"\n    steps:\n    - name: Checkout\n      uses: actions/checkout@v4\n      with:\n        fetch-depth: 0\n    - name: Run\n      run: |\n        echo \"hello\"\n        echo 'world'\n";
    let workflow_expected: &str = "name: Rust\n\non:\n  push:\n    branches: ['master']\n  pull_request:\n    branches:\n      - master\n\njobs:\n  build:\n    runs-on: 'ubuntu-latest'\n    steps:\n      - name: Checkout\n        uses: actions/checkout@v4\n        with:\n          fetch-depth: 0\n      - name: Run\n        run: |\n          echo \"hello\"\n          echo 'world'\n";
    let workflow_out: String = YamlFormatter::format_yaml(workflow_in);
    assert_eq!(workflow_out, workflow_expected);
    assert_eq!(YamlFormatter::format_yaml(&workflow_out), workflow_out);
    let compose_in: &str = "services:\n  app:\n    image: \"postgres:16\"\n    ports:\n      - \"5432:5432\"\n    environment:\n      KEY: \"val\"\n      HAS_QUOTE: \"it's\"\n      ESCAPED: \"a\\nb\"\n";
    let compose_expected: &str = "services:\n  app:\n    image: 'postgres:16'\n    ports:\n      - '5432:5432'\n    environment:\n      KEY: 'val'\n      HAS_QUOTE: \"it's\"\n      ESCAPED: \"a\\nb\"\n";
    let compose_out: String =
        WorkspaceFormatter::format_text_by_path(Path::new("docker-compose.yml"), compose_in);
    assert_eq!(compose_out, compose_expected);
    assert_eq!(YamlFormatter::format_yaml(&compose_out), compose_out);
}

#[test]
fn test_yaml_quoted_keys_nested_seq_and_block_scalar() {
    let keys_in: &str = "\"quoted-key\": \"val\"\nplain: \"hello\"\nwith_apos: \"don't\"\nwith_esc: \"line1\\nline2\"\nsingle_existing: 'keep'\nflow_map: {a: \"1\", b: \"2\"}\nflow_arr: [\"a\", \"b\", \"c\"]\n";
    let keys_expected: &str = "'quoted-key': 'val'\nplain: 'hello'\nwith_apos: \"don't\"\nwith_esc: \"line1\\nline2\"\nsingle_existing: 'keep'\nflow_map: { a: '1', b: '2' }\nflow_arr: ['a', 'b', 'c']\n";
    assert_eq!(YamlFormatter::format_yaml(keys_in), keys_expected);
    let nested_in: &str = "matrix:\n  include:\n  - os: ubuntu-latest\n    name: \"linux\"\n    env:\n      FOO: \"bar\"\n  - os: macos-latest\n    name: \"mac\"\n";
    let nested_expected: &str = "matrix:\n  include:\n    - os: ubuntu-latest\n      name: 'linux'\n      env:\n        FOO: 'bar'\n    - os: macos-latest\n      name: 'mac'\n";
    assert_eq!(YamlFormatter::format_yaml(nested_in), nested_expected);
    let scalar_in: &str = "steps:\n- name: Script\n  run: |-\n      set -e\n      if true; then\n        echo \"hi\"\n      fi\n";
    let scalar_expected: &str = "steps:\n  - name: Script\n    run: |-\n      set -e\n      if true; then\n        echo \"hi\"\n      fi\n";
    assert_eq!(YamlFormatter::format_yaml(scalar_in), scalar_expected);
}

#[test]
fn test_yaml_preserves_github_actions_expressions() {
    let input: &str = "jobs:\n  test:\n    if: ${{ github.ref_name == 'master' && contains(github.event.head_commit.message, \"skip\") }}\n    steps:\n      - name: Echo\n        env:\n          TAG: ${{ needs.setup.outputs.tag }}\n        run: echo \"ok\"\n";
    let formatted: String = YamlFormatter::format_yaml(input);
    assert_eq!(formatted, input);
}

#[test]
fn test_yaml_single_quote_wrapping_prettierrc_and_invalid_fallback() {
    let wrap_in: &str = concat!(
        "escaped: \"say \\\"hi\\\"\"\n",
        "flow_wrap: [alpha-item, beta-item, gamma-item, delta-item, epsilon-item, zeta-item]\n",
        "flow_collapse: [\n",
        "  \"x\",\n",
        "  \"y\"\n",
        "]\n",
    );
    let wrap_expected: &str = concat!(
        "escaped: 'say \"hi\"'\n",
        "flow_wrap:\n",
        "  [alpha-item, beta-item, gamma-item, delta-item, epsilon-item, zeta-item]\n",
        "flow_collapse: ['x', 'y']\n",
    );
    let wrap_out: String = YamlFormatter::format_yaml(wrap_in);
    assert_eq!(wrap_out, wrap_expected);
    assert_eq!(YamlFormatter::format_yaml(&wrap_out), wrap_out);
    let prettierrc_json_in: &str = "{\"semi\":true,\"singleQuote\":true}\n";
    let prettierrc_json_out: String =
        WorkspaceFormatter::format_text_by_path(Path::new(".prettierrc"), prettierrc_json_in);
    assert_eq!(
        prettierrc_json_out,
        "{ \"semi\": true, \"singleQuote\": true }\n"
    );
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new(".prettierrc"), &prettierrc_json_out),
        prettierrc_json_out
    );
    let prettierrc_yaml_in: &str = "semi: true\nsingleQuote: true\ntabWidth: 2\n";
    let prettierrc_yaml_out: String =
        WorkspaceFormatter::format_text_by_path(Path::new(".prettierrc"), prettierrc_yaml_in);
    assert_eq!(prettierrc_yaml_out, prettierrc_yaml_in);
    let invalid_yaml: &str = "a: [1, 2\nb: : :\n";
    assert_eq!(YamlFormatter::format_yaml(invalid_yaml), invalid_yaml);
}

#[test]
fn test_json_and_jsonc_match_prettier() {
    let input: &str = "{\"a\":1,\"b\":[1,2,3],\"c\":{\"nested\":\"val\",\"arr\":[\"long-item-one\",\"long-item-two\",\"long-item-three\",\"long-item-four\"]}}\n";
    let expected: &str = "{\n  \"a\": 1,\n  \"b\": [1, 2, 3],\n  \"c\": {\n    \"nested\": \"val\",\n    \"arr\": [\n      \"long-item-one\",\n      \"long-item-two\",\n      \"long-item-three\",\n      \"long-item-four\"\n    ]\n  }\n}\n";
    let formatted: String = JsonFormatter::format_json(input).unwrap();
    assert_eq!(formatted, expected);
    assert_eq!(JsonFormatter::format_json(&formatted).unwrap(), formatted);
    let jsonc_in: &str = "{\n    // comment\n    \"a\": 1,\n    \"b\": [1, 2],\n}\n";
    let jsonc_expected: &str = "{\n  // comment\n  \"a\": 1,\n  \"b\": [1, 2],\n}\n";
    assert_eq!(JsonFormatter::format_jsonc(jsonc_in), jsonc_expected);
}

#[test]
fn test_json_object_wrap_stringify_tsconfig_jsonc_and_invalid_fallback() {
    let stripe_in: &str = "{\n  \"single\": { \"a\": 1 },\n  \"multi\": {\n    \"enabled\": true\n  },\n  \"arr\": [1, 2, 3]\n}\n";
    let stripe_out: String =
        WorkspaceFormatter::format_text_by_path(Path::new("stripe_event.json"), stripe_in);
    assert_eq!(stripe_out, stripe_in);
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("stripe_event.json"), &stripe_out),
        stripe_out
    );
    let pkg_in: &str =
        "{\"name\":\"demo\",\"version\":\"1.0.0\",\"dependencies\":{\"foo\":\"^1.0.0\"}}\n";
    let pkg_expected: &str = "{\n  \"name\": \"demo\",\n  \"version\": \"1.0.0\",\n  \"dependencies\": {\n    \"foo\": \"^1.0.0\"\n  }\n}\n";
    let manifest_names: [&str; 3] = ["package.json", "package-lock.json", "composer.json"];
    for name in manifest_names {
        let pkg_out: String = WorkspaceFormatter::format_text_by_path(Path::new(name), pkg_in);
        assert_eq!(pkg_out, pkg_expected);
        assert_eq!(
            WorkspaceFormatter::format_text_by_path(Path::new(name), &pkg_out),
            pkg_out
        );
    }
    assert_eq!(
        JsonFormatter::format_json_stringify(pkg_in).unwrap(),
        pkg_expected
    );
    let tsconfig_in: &str = "{\n  // comment in tsconfig\n  \"compilerOptions\": {\n    \"target\": \"ES2022\",\n    \"strict\": true,\n  },\n}\n";
    let tsconfig_expected: &str = "{\n  // comment in tsconfig\n  \"compilerOptions\": {\n    \"target\": \"ES2022\",\n    \"strict\": true\n  }\n}\n";
    let tsconfig_out: String =
        WorkspaceFormatter::format_text_by_path(Path::new("tsconfig.json"), tsconfig_in);
    assert_eq!(tsconfig_out, tsconfig_expected);
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("tsconfig.json"), &tsconfig_out),
        tsconfig_out
    );
    let vscode_in: &str = "{\n  // vscode setting\n  \"editor.tabSize\": 2,\n}\n";
    let vscode_expected: &str = "{\n  // vscode setting\n  \"editor.tabSize\": 2\n}\n";
    let vscode_out: String =
        WorkspaceFormatter::format_text_by_path(Path::new(".vscode/settings.json"), vscode_in);
    assert_eq!(vscode_out, vscode_expected);
    let jsonc_in: &str = "{\n  // keep trailing comma\n  \"a\": 1,\n  \"b\": [1, 2,],\n}\n";
    let jsonc_expected: &str = "{\n  // keep trailing comma\n  \"a\": 1,\n  \"b\": [1, 2],\n}\n";
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("config.jsonc"), jsonc_in),
        jsonc_expected
    );
    let cjson_in: &str = "{\n  // cjson\n  \"flag\": true,\n}\n";
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("custom.cjson"), cjson_in),
        cjson_in
    );
    let invalid_json: &str = "{ invalid json }\n";
    assert!(JsonFormatter::format_json(invalid_json).is_err());
    assert!(JsonFormatter::format_json_stringify(invalid_json).is_err());
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("broken.json"), invalid_json),
        invalid_json
    );
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("package.json"), invalid_json),
        invalid_json
    );
    assert_eq!(JsonFormatter::format_jsonc(invalid_json), invalid_json);
}

#[test]
fn test_toml_taplo_formatting_and_invalid_fallback() {
    let toml_in: &str = concat!(
        "# Top comment\r\n",
        "title=\"demo\"\r\n\r\n\r\n\r\n",
        "[package]\r\n",
        "name =   \"demo\"\r\n",
        "description = \"UTF-8 ’ curly quote and 中文\"\r\n",
        "version = \"0.1.0\"\r\n",
        "edition = \"2024\"\r\n",
        "keywords = [ \"b\", \"a\" ]\r\n",
        "long_array = [\"alpha-item\", \"beta-item\", \"gamma-item\", \"delta-item\", \"epsilon-item\", \"zeta-item\"]\r\n",
        "multiline_short = [\r\n",
        "  \"x\",\r\n",
        "  \"y\"\r\n",
        "]\r\n",
        "nested_array = [\r\n",
        "  [\"a\", \"b\"],\r\n",
        "  [\"c\", \"d\"]\r\n",
        "]\r\n\r\n",
        "[dependencies]\r\n",
        "z_crate = { version = \"1.0\", features = [\"alpha-feature\", \"beta-feature\", \"gamma-feature\"], default-features = false }\r\n",
        "a_crate = \"0.2\" # trailing comment\r\n",
        "longer_crate = {path=\"../x\",optional=true} # another comment\r\n\r\n",
        "[[bin]]\r\n",
        "name=\"demo\"\r\n",
        "path = \"src/main.rs\"\r\n",
    );
    let toml_expected: &str = concat!(
        "# Top comment\n",
        "title = \"demo\"\n\n\n",
        "[package]\n",
        "name = \"demo\"\n",
        "description = \"UTF-8 ’ curly quote and 中文\"\n",
        "version = \"0.1.0\"\n",
        "edition = \"2024\"\n",
        "keywords = [\"b\", \"a\"]\n",
        "long_array = [\n",
        "    \"alpha-item\",\n",
        "    \"beta-item\",\n",
        "    \"gamma-item\",\n",
        "    \"delta-item\",\n",
        "    \"epsilon-item\",\n",
        "    \"zeta-item\",\n",
        "]\n",
        "multiline_short = [\"x\", \"y\"]\n",
        "nested_array = [[\"a\", \"b\"], [\"c\", \"d\"]]\n\n",
        "[dependencies]\n",
        "z_crate = { version = \"1.0\", features = [\n",
        "    \"alpha-feature\",\n",
        "    \"beta-feature\",\n",
        "    \"gamma-feature\",\n",
        "], default-features = false }\n",
        "a_crate = \"0.2\" # trailing comment\n",
        "longer_crate = { path = \"../x\", optional = true } # another comment\n\n",
        "[[bin]]\n",
        "name = \"demo\"\n",
        "path = \"src/main.rs\"\n",
    );
    let toml_out: String =
        WorkspaceFormatter::format_text_by_path(Path::new("Cargo.toml"), toml_in);
    assert_eq!(toml_out, toml_expected);
    assert_eq!(TomlFormatter::format_toml(&toml_out), toml_out);
    let invalid_toml: &str = "[broken\nkey = ===\n";
    assert_eq!(TomlFormatter::format_toml(invalid_toml), invalid_toml);
}

#[test]
fn test_web_js_ts_tsx_css_scss_less_html_vue_match_prettier() {
    let js_in: &str = concat!(
        "/**\n",
        " * Keep JSDoc\n",
        " * @param {string} name\n",
        " */\n",
        "export const greet = name => {\n",
        "  return [\n",
        "    \"hello\",\n",
        "    name\n",
        "  ]\n",
        "}\n",
    );
    let js_expected: &str = concat!(
        "/**\n",
        " * Keep JSDoc\n",
        " * @param {string} name\n",
        " */\n",
        "export const greet = (name) => {\n",
        "  return ['hello', name];\n",
        "};\n",
    );
    let js_out: String = WebFormatter::format_javascript(js_in);
    assert_eq!(js_out, js_expected);
    assert_eq!(WebFormatter::format_javascript(&js_out), js_out);
    let mjs_in: &str =
        "import { readFileSync } from \"node:fs\"\nexport const data = { a: 1, b: \"two\" }\n";
    let mjs_expected: &str =
        "import { readFileSync } from 'node:fs';\nexport const data = { a: 1, b: 'two' };\n";
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("sample.mjs"), mjs_in),
        mjs_expected
    );
    let cjs_in: &str = "const x = \"commonjs\"\nmodule.exports = { x, items: [1, 2, 3] }\n";
    let cjs_expected: &str = "const x = 'commonjs';\nmodule.exports = { x, items: [1, 2, 3] };\n";
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("sample.cjs"), cjs_in),
        cjs_expected
    );
    let wxs_in: &str = "var name = \"demo\"\nmodule.exports = { name: name }\n";
    let wxs_expected: &str = "var name = 'demo';\nmodule.exports = { name: name };\n";
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("sample.wxs"), wxs_in),
        wxs_expected
    );
    let ts_in: &str = "export const greet = (name: string,): string => \"Hello, \" + name\n";
    let ts_expected: &str = "export const greet = (name: string): string => 'Hello, ' + name;\n";
    let ts_out: String = WebFormatter::format_typescript(ts_in);
    assert_eq!(ts_out, ts_expected);
    assert_eq!(WebFormatter::format_typescript(&ts_out), ts_out);
    let mts_in: &str =
        "export type Mode = \"fast\" | \"safe\"\nexport const mode: Mode = \"fast\"\n";
    let mts_expected: &str =
        "export type Mode = 'fast' | 'safe';\nexport const mode: Mode = 'fast';\n";
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("sample.mts"), mts_in),
        mts_expected
    );
    let cts_in: &str = "const port: number = 8080\nexport = { port }\n";
    let cts_expected: &str = "const port: number = 8080;\nexport = { port };\n";
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("sample.cts"), cts_in),
        cts_expected
    );
    let tsx_in: &str = "export function Card({ title }: { title: string }) {\n  const label = \"card\"\n  return <div className='card' data-label={label}>{title}</div>\n}\n";
    let tsx_expected: &str = "export function Card({ title }: { title: string }) {\n  const label = 'card';\n  return (\n    <div className=\"card\" data-label={label}>\n      {title}\n    </div>\n  );\n}\n";
    let tsx_out: String = WebFormatter::format_tsx(tsx_in);
    assert_eq!(tsx_out, tsx_expected);
    assert_eq!(WebFormatter::format_tsx(&tsx_out), tsx_out);
    let invalid_js: &str = "const x = (((\n";
    assert_eq!(WebFormatter::format_javascript(invalid_js), invalid_js);
    let css_in: &str = "body{margin:0;font-family:\"Inter\",sans-serif;color:#333}\n";
    let css_expected: &str =
        "body {\n  margin: 0;\n  font-family: 'Inter', sans-serif;\n  color: #333;\n}\n";
    let css_out: String = WebFormatter::format_css(css_in);
    assert_eq!(css_out, css_expected);
    assert_eq!(WebFormatter::format_css(&css_out), css_out);
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("style.wxss"), css_in),
        css_expected
    );
    let scss_in: &str = "$primary: #0070f3;\n.btn { color: $primary; &:hover { opacity: 0.8; } }\n";
    let scss_expected: &str =
        "$primary: #0070f3;\n.btn {\n  color: $primary;\n  &:hover {\n    opacity: 0.8;\n  }\n}\n";
    let scss_out: String = WebFormatter::format_scss(scss_in);
    assert_eq!(scss_out, scss_expected);
    assert_eq!(WebFormatter::format_scss(&scss_out), scss_out);
    let less_in: &str = "@base: #f938ab;\n.box { border-color: @base; }\n";
    let less_expected: &str = "@base: #f938ab;\n.box {\n  border-color: @base;\n}\n";
    let less_out: String = WebFormatter::format_less(less_in);
    assert_eq!(less_out, less_expected);
    assert_eq!(WebFormatter::format_less(&less_out), less_out);
    let html_in: &str = "<!DOCTYPE html><html><head><style>body{font-family:\"Inter\";color:#333}</style></head><body><h1>Hi</h1><script>const msg = \"hello\"</script></body></html>\n";
    let html_expected: &str = concat!(
        "<!doctype html>\n",
        "<html>\n",
        "  <head>\n",
        "    <style>\n",
        "      body {\n",
        "        font-family: 'Inter';\n",
        "        color: #333;\n",
        "      }\n",
        "    </style>\n",
        "  </head>\n",
        "  <body>\n",
        "    <h1>Hi</h1>\n",
        "    <script>\n",
        "      const msg = 'hello';\n",
        "    </script>\n",
        "  </body>\n",
        "</html>\n",
    );
    let html_out: String = WebFormatter::format_html(html_in);
    assert_eq!(html_out, html_expected);
    assert_eq!(WebFormatter::format_html(&html_out), html_out);
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("index.htm"), html_in),
        html_expected
    );
    let invalid_html: &str = "<img src=\"a.png\"></img>\n";
    assert_eq!(WebFormatter::format_html(invalid_html), invalid_html);
    let vue_in: &str = "<template><div class=\"app\"><span>{{ msg }}</span></div></template>\n<script setup lang=\"ts\">\nconst msg: string = \"hello\"\n</script>\n<style scoped>\n.app{font-family:\"Inter\";color:#111}\n</style>\n";
    let vue_expected: &str = concat!(
        "<template>\n",
        "  <div class=\"app\">\n",
        "    <span>{{ msg }}</span>\n",
        "  </div>\n",
        "</template>\n",
        "<script setup lang=\"ts\">\n",
        "const msg: string = 'hello';\n",
        "</script>\n",
        "<style scoped>\n",
        ".app {\n",
        "  font-family: 'Inter';\n",
        "  color: #111;\n",
        "}\n",
        "</style>\n",
    );
    let vue_out: String = WebFormatter::format_vue(vue_in);
    assert_eq!(vue_out, vue_expected);
    assert_eq!(WebFormatter::format_vue(&vue_out), vue_out);
}

#[tokio::test]
async fn test_vscode_noop_text_files_preserved_verbatim() {
    let cases: [(&str, &str); 21] = [
        ("LICENSE", "MIT License\n\n\nCopyright (c) 2026   \n"),
        (".gitattributes", "*\ttext=auto\teol=lf\n"),
        (".gitignore", "/target\n\n\n*.log   \n"),
        (".dockerignore", "target/\n\n\n*.tmp\n"),
        (".editorconfig", "root = true\n\n[*]\nindent_style = tab\n"),
        (
            ".githooks/pre-commit",
            "#!/usr/bin/env bash\n\n\npython3 - <<'PY'\ndef first():\n    return 1\n\n\ndef second():\n    return 2\nPY\n",
        ),
        (
            "scripts/run.sh",
            "#!/usr/bin/env sh\n\techo \"keep tabs\"   \n\n\necho \"keep blanks\"\n",
        ),
        ("scripts/run.bash", "#!/usr/bin/env bash\n\techo \"tabs\"\n"),
        ("scripts/run.zsh", "#!/usr/bin/env zsh\n\techo \"zsh\"\n"),
        ("Makefile", "all:   \n\t@echo \"tab required\"\n\n"),
        ("Dockerfile", "FROM alpine:3.20\nRUN   echo \"raw\"\n"),
        (".env", "APP_ENV=dev\nSECRET=\"keep\"   \n"),
        ("notes.txt", "plain text   \r\n\tindented\r\n\r\n"),
        ("app.conf", "worker_processes  auto;\n\n\n"),
        ("config.ini", "[core]\n\tmode = raw   \n"),
        ("pom.xml", "<project>  <name>demo</name></project>\n"),
        (
            "icon.svg",
            "<svg><circle   cx=\"5\" cy=\"5\" r=\"4\"/></svg>\n",
        ),
        (
            "script.py",
            "def f():\n    x=1+2\n\n\ndef g():\n    return 0\n",
        ),
        ("query.sql", "select   * from users where id=1;\n"),
        (
            "App.jsx",
            "export const App = () => <div className=\"a\">hi</div>\n",
        ),
        (
            "Cargo.lock",
            "version = 4\n\n[[package]]\nname = \"demo\"\nversion = \"0.1.0\"\n",
        ),
    ];
    let root: PathBuf = temp_dir().join("crate_cli_vscode_noop_preservation_test");
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    create_dir_all(&root).await.unwrap();
    for (rel, content) in cases {
        assert_eq!(
            WorkspaceFormatter::format_text_by_path(Path::new(rel), content),
            content
        );
        let full: PathBuf = root.join(rel);
        if let Some(parent) = full.parent() {
            create_dir_all(parent).await.unwrap();
        }
        write(&full, content).await.unwrap();
    }
    let write_report: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&root, false).unwrap();
    assert_eq!(write_report.get_files_scanned(), 0);
    assert_eq!(write_report.get_files_formatted(), 0);
    let check_report: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&root, true).unwrap();
    assert_eq!(check_report.get_files_scanned(), 0);
    assert_eq!(check_report.get_files_formatted(), 0);
    for (rel, content) in cases {
        let on_disk: String = read_to_string(root.join(rel)).await.unwrap();
        assert_eq!(on_disk, content);
    }
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[test]
fn test_backward_compat_plain_text_and_detect_format_kind() {
    let makefile_in: &str = "build:  \r\n\tcargo build   \r\n\r\n";
    assert_eq!(
        TextFormatter::format_plain_text(makefile_in, true),
        "build:\n\tcargo build\n"
    );
    let sh_in: &str = "#!/usr/bin/env bash\r\n\techo hi   \r\n\r\n";
    assert_eq!(
        TextFormatter::format_plain_text(sh_in, false),
        "#!/usr/bin/env bash\n  echo hi\n"
    );
    assert_eq!(
        TextFormatter::normalize_line_endings("a\r\nb\rc\n"),
        "a\nb\nc\n"
    );
    let cases: [(&str, FileFormatKind); 53] = [
        ("src/lib.rs", FileFormatKind::Rust),
        ("README.md", FileFormatKind::Markdown),
        ("AGENTS.md", FileFormatKind::Markdown),
        ("Agent.md", FileFormatKind::Markdown),
        ("SKILL.md", FileFormatKind::Markdown),
        ("doc.markdown", FileFormatKind::Markdown),
        ("page.mdx", FileFormatKind::Markdown),
        (".github/workflows/rust.yml", FileFormatKind::Yaml),
        ("compose.yaml", FileFormatKind::Yaml),
        (".prettierrc", FileFormatKind::Yaml),
        ("config.json", FileFormatKind::Json),
        ("tsconfig.json", FileFormatKind::Json),
        (".vscode/settings.json", FileFormatKind::Json),
        ("package.json", FileFormatKind::JsonStringify),
        ("package-lock.json", FileFormatKind::JsonStringify),
        ("composer.json", FileFormatKind::JsonStringify),
        ("settings.jsonc", FileFormatKind::Jsonc),
        ("custom.cjson", FileFormatKind::Jsonc),
        ("Cargo.toml", FileFormatKind::Toml),
        ("app.js", FileFormatKind::JavaScript),
        ("app.mjs", FileFormatKind::JavaScript),
        ("app.cjs", FileFormatKind::JavaScript),
        ("helper.wxs", FileFormatKind::JavaScript),
        ("app.ts", FileFormatKind::TypeScript),
        ("app.mts", FileFormatKind::TypeScript),
        ("app.cts", FileFormatKind::TypeScript),
        ("Card.tsx", FileFormatKind::TypeScriptReact),
        ("style.css", FileFormatKind::Css),
        ("style.wxss", FileFormatKind::Css),
        ("style.scss", FileFormatKind::Scss),
        ("style.less", FileFormatKind::Less),
        ("index.html", FileFormatKind::Html),
        ("index.htm", FileFormatKind::Html),
        ("App.vue", FileFormatKind::Vue),
        ("Makefile", FileFormatKind::PlainTextPreserveTabs),
        (".gitattributes", FileFormatKind::PlainTextPreserveTabs),
        ("LICENSE", FileFormatKind::PlainText),
        (".gitignore", FileFormatKind::PlainText),
        (".dockerignore", FileFormatKind::PlainText),
        (".editorconfig", FileFormatKind::PlainText),
        (".githooks/pre-commit", FileFormatKind::PlainText),
        ("scripts/run.sh", FileFormatKind::PlainText),
        ("scripts/run.bash", FileFormatKind::PlainText),
        ("scripts/run.zsh", FileFormatKind::PlainText),
        ("Dockerfile", FileFormatKind::PlainText),
        ("Dockerfile.dev", FileFormatKind::PlainText),
        (".env", FileFormatKind::PlainText),
        (".env.local", FileFormatKind::PlainText),
        ("notes.txt", FileFormatKind::PlainText),
        ("script.py", FileFormatKind::Unsupported),
        ("query.sql", FileFormatKind::Unsupported),
        ("App.jsx", FileFormatKind::Unsupported),
        ("Cargo.lock", FileFormatKind::Unsupported),
    ];
    for (path, expected_kind) in cases {
        assert_eq!(
            WorkspaceFormatter::detect_format_kind(Path::new(path)),
            expected_kind
        );
    }
    assert_eq!(
        WorkspaceFormatter::detect_format_kind(Path::new("logo.png")),
        FileFormatKind::Unsupported
    );
}

#[tokio::test]
async fn test_workspace_fmt_check_prettierignore_and_double_pass_idempotency() {
    let root: PathBuf = temp_dir().join("crate_cli_unified_fmt_test");
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    create_dir_all(root.join("target")).await.unwrap();
    create_dir_all(root.join("ignored_dir")).await.unwrap();
    write(
        root.join(".prettierignore"),
        "ignored_dir/\nignored.js\n*.min.js\n!keep.min.js\n",
    )
    .await
    .unwrap();
    let md_path: PathBuf = root.join("README.md");
    let yml_path: PathBuf = root.join("ci.yml");
    let js_keep_path: PathBuf = root.join("keep.min.js");
    let js_ignored_path: PathBuf = root.join("ignored.js");
    let js_glob_ignored_path: PathBuf = root.join("vendor.min.js");
    let dir_ignored_path: PathBuf = root.join("ignored_dir/sub.md");
    let target_ignored_path: PathBuf = root.join("target/ignored.md");
    write(&md_path, "#  Hello\n* a\n").await.unwrap();
    write(&yml_path, "name: \"ci\"\nsteps:\n- run: ok\n")
        .await
        .unwrap();
    write(&js_keep_path, "const k = \"keep\"\n").await.unwrap();
    write(&js_ignored_path, "const x = \"ignored\"\n")
        .await
        .unwrap();
    write(&js_glob_ignored_path, "const v = \"vendor\"\n")
        .await
        .unwrap();
    write(&dir_ignored_path, "#   Skipped Dir\n").await.unwrap();
    write(&target_ignored_path, "#   Untouched\n")
        .await
        .unwrap();
    let check_err: Result<UnifiedFmtReport, io::Error> =
        WorkspaceFormatter::format_workspace_text_files(&root, true);
    assert!(check_err.is_err());
    let pass1: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&root, false).unwrap();
    assert_eq!(pass1.get_files_scanned(), 3);
    assert_eq!(pass1.get_files_formatted(), 3);
    let pass2: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&root, false).unwrap();
    assert_eq!(pass2.get_files_scanned(), 3);
    assert_eq!(pass2.get_files_formatted(), 0);
    assert_eq!(read_to_string(&md_path).await.unwrap(), "# Hello\n\n- a\n");
    assert_eq!(
        read_to_string(&yml_path).await.unwrap(),
        "name: 'ci'\nsteps:\n  - run: ok\n"
    );
    assert_eq!(
        read_to_string(&js_keep_path).await.unwrap(),
        "const k = 'keep';\n"
    );
    assert_eq!(
        read_to_string(&js_ignored_path).await.unwrap(),
        "const x = \"ignored\"\n"
    );
    assert_eq!(
        read_to_string(&js_glob_ignored_path).await.unwrap(),
        "const v = \"vendor\"\n"
    );
    assert_eq!(
        read_to_string(&dir_ignored_path).await.unwrap(),
        "#   Skipped Dir\n"
    );
    assert_eq!(
        read_to_string(&target_ignored_path).await.unwrap(),
        "#   Untouched\n"
    );
    let check_ok: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&root, true).unwrap();
    assert_eq!(check_ok.get_files_formatted(), 0);
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[cfg(unix)]
#[tokio::test]
async fn test_workspace_walker_symlink_loop_safety() {
    let root: PathBuf = temp_dir().join("crate_cli_symlink_loop_test");
    let external: PathBuf = temp_dir().join("crate_cli_symlink_external_target.md");
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    create_dir_all(root.join("nested")).await.unwrap();
    let real_md: PathBuf = root.join("real.md");
    write(&real_md, "#   Real\n").await.unwrap();
    write(&external, "#   External Untouched\n").await.unwrap();
    symlink(&root, root.join("nested/loop_back")).unwrap();
    symlink(&external, root.join("linked.md")).unwrap();
    let report: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&root, false).unwrap();
    assert_eq!(report.get_files_scanned(), 1);
    assert_eq!(report.get_files_formatted(), 1);
    assert_eq!(read_to_string(&real_md).await.unwrap(), "# Real\n");
    assert_eq!(
        read_to_string(&external).await.unwrap(),
        "#   External Untouched\n"
    );
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    let _: Result<(), io::Error> = fs::remove_file(&external).await;
}

#[test]
fn test_markdown_indented_code_blocks_do_not_corrupt_or_trigger_false_fence() {
    let input: &str = concat!(
        "Text\n\n",
        "    ***not emphasis***\n",
        "    ```\n",
        "    still code\n\n",
        "After ***bold italic*** and [a](https://x.com \"title\").\n",
    );
    let expected: &str = concat!(
        "Text\n\n",
        "    ***not emphasis***\n",
        "    ```\n",
        "    still code\n\n",
        "After **_bold italic_** and [a](https://x.com 'title').\n",
    );
    let formatted: String = MarkdownFormatter::format_markdown(input);
    assert_eq!(formatted, expected);
    assert_eq!(MarkdownFormatter::format_markdown(&formatted), formatted);
}

#[tokio::test]
async fn test_prettierignore_globstar_negation_pruning_and_single_file_format_path() {
    let root: PathBuf = temp_dir().join("crate_cli_prettierignore_edge_cases_test");
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    let dirs: [&str; 9] = [
        "sub",
        "a/c",
        "vendor",
        "x/vendor",
        "myvendor",
        "x/myvendor",
        "docs",
        "build",
        "out_custom",
    ];
    for rel_dir in dirs {
        create_dir_all(root.join(rel_dir)).await.unwrap();
    }
    write(
        root.join(".prettierignore"),
        concat!(
            "**/foo.js\n",
            "a/**/b.js\n",
            "**/vendor/\n",
            "*.md\n",
            "!docs/\n",
            "build/\n",
            "!build/keep.js\n",
            "out_custom/*\n",
            "!out_custom/keep.js\n",
        ),
    )
    .await
    .unwrap();
    let raw_js: &str = "const x = \"raw\"\n";
    let fmt_js: &str = "const x = 'raw';\n";
    let ignored_files: [&str; 8] = [
        "foo.js",
        "sub/foo.js",
        "a/b.js",
        "a/c/b.js",
        "vendor/a.js",
        "x/vendor/a.js",
        "build/keep.js",
        "out_custom/drop.js",
    ];
    let formatted_files: [&str; 7] = [
        "barfoo.js",
        "sub/barfoo.js",
        "a/xb.js",
        "a/c/xb.js",
        "myvendor/a.js",
        "x/myvendor/a.js",
        "out_custom/keep.js",
    ];
    for rel in ignored_files {
        write(root.join(rel), raw_js).await.unwrap();
    }
    for rel in formatted_files {
        write(root.join(rel), raw_js).await.unwrap();
    }
    let docs_md: PathBuf = root.join("docs/a.md");
    write(&docs_md, "#  Ignored Md\n").await.unwrap();
    let report: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&root, false).unwrap();
    assert_eq!(report.get_files_scanned(), formatted_files.len());
    assert_eq!(report.get_files_formatted(), formatted_files.len());
    for rel in ignored_files {
        assert_eq!(read_to_string(root.join(rel)).await.unwrap(), raw_js);
    }
    for rel in formatted_files {
        assert_eq!(read_to_string(root.join(rel)).await.unwrap(), fmt_js);
    }
    assert_eq!(read_to_string(&docs_md).await.unwrap(), "#  Ignored Md\n");
    let py_file: PathBuf = root.join("script.py");
    let py_raw: &str = "x=1+2\n";
    write(&py_file, py_raw).await.unwrap();
    assert!(WorkspaceFormatter::format_path(&py_file).await.is_ok());
    assert_eq!(read_to_string(&py_file).await.unwrap(), py_raw);
    let single_md: PathBuf = root.join("single.md");
    write(&single_md, "#   Title\n").await.unwrap();
    assert!(WorkspaceFormatter::format_path(&single_md).await.is_ok());
    assert_eq!(read_to_string(&single_md).await.unwrap(), "# Title\n");
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[test]
fn test_fmt_text_web_options_full_coverage() {
    assert_eq!(
        TextFormatter::normalize_line_endings("plain\nline\n"),
        "plain\nline\n"
    );
    assert_eq!(
        TextFormatter::normalize_line_endings("a\r\nb\rc\r\r\n"),
        "a\nb\nc\n\n"
    );
    assert_eq!(TextFormatter::normalize_line_endings("a\r"), "a\n");
    assert_eq!(TextFormatter::format_plain_text("", false), "");
    assert_eq!(
        TextFormatter::format_plain_text("   \t \r\n\r\n", false),
        ""
    );
    assert_eq!(TextFormatter::format_plain_text("a\nb\n", false), "a\nb\n");
    assert_eq!(TextFormatter::format_plain_text("a\r", false), "a\n");
    assert_eq!(
        TextFormatter::format_plain_text("\t\titem\rline2\r\n", false),
        "    item\nline2\n"
    );
    assert_eq!(
        TextFormatter::format_plain_text(
            "\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tx",
            false
        )
        .len(),
        68
    );
    assert_eq!(TextFormatter::char_display_width('a'), 1);
    assert_eq!(TextFormatter::char_display_width('\x07'), 0);
    assert_eq!(TextFormatter::char_display_width('\u{0085}'), 0);
    let zero_chars: [char; 7] = [
        '\u{0301}', '\u{1AB0}', '\u{1DC0}', '\u{20D0}', '\u{FE0F}', '\u{FE20}', '\u{200D}',
    ];
    for ch in zero_chars {
        assert_eq!(TextFormatter::char_display_width(ch), 0);
    }
    let wide_chars: [char; 13] = [
        '\u{1100}',
        '\u{2329}',
        '\u{2E80}',
        '\u{3042}',
        '\u{AC00}',
        '\u{F900}',
        '\u{FE10}',
        '\u{FE30}',
        '\u{FF01}',
        '\u{FFE0}',
        '\u{1F600}',
        '\u{20000}',
        '\u{30000}',
    ];
    for ch in wide_chars {
        assert_eq!(TextFormatter::char_display_width(ch), 2);
    }
    assert_eq!(TextFormatter::char_display_width('\u{00E9}'), 1);
    assert_eq!(TextFormatter::str_display_width("abc\x01"), 3);
    assert_eq!(TextFormatter::str_display_width("a\u{00E9}\u{3042}\x01"), 4);
    let invalid_ts: &str = "export const x: = (((\n";
    assert_eq!(WebFormatter::format_typescript(invalid_ts), invalid_ts);
    let invalid_tsx: &str = "export const X = () => <div\n";
    assert_eq!(WebFormatter::format_tsx(invalid_tsx), invalid_tsx);
    let invalid_vue: &str = "<template><img src=\"a\"></img></template>\n";
    assert_eq!(WebFormatter::format_vue(invalid_vue), invalid_vue);
    let invalid_css: &str = "body { color: ;;; {{{ }\n";
    assert_eq!(WebFormatter::format_css(invalid_css), invalid_css);
    let css_with_fm: &str = "---\na: \"1\"\n---\nbody{color:\"red\"}\n";
    let css_fm_out: String = WebFormatter::format_css(css_with_fm);
    assert!(css_fm_out.contains("a: '1'"));
    let html_embedded: &str = concat!(
        "---\n",
        "title: \"demo\"\n",
        "---\n",
        "<div style=\"color: red\">\n",
        "  <style lang=\"scss\">\n",
        "    .a { color: \"red\"; }\n\n",
        "    .b { color: \"blue\"; }\n",
        "  </style>\n",
        "  <style lang=\"less\">\n",
        "    @c: #fff;\n",
        "    .x { color: @c; }\n",
        "  </style>\n",
        "  <style>.one{color:\"red\"}</style>\n",
        "</div>\n",
    );
    let html_emb_out: String = WebFormatter::format_html(html_embedded);
    assert!(html_emb_out.contains("title: 'demo'"));
    let html_toml_fm: &str = "+++\ntitle = \"x\"\n+++\n<div><style>/* hi */</style></div>\n";
    let _: String = WebFormatter::format_html(html_toml_fm);
    let md_json5: &str = "```json5\n{a: 'b',}\n```\n";
    let md_json5_out: String = MarkdownFormatter::format_markdown(md_json5);
    assert!(md_json5_out.contains("```json5"));
    let md_nested_html_fm: &str =
        "- item\n\n  ```html\n  ---\n  k: \"v\"\n  ---\n  <p>hi</p>\n  ```\n";
    let md_nested_out: String = MarkdownFormatter::format_markdown(md_nested_html_fm);
    assert!(md_nested_out.contains("k: 'v'"));
}

#[test]
fn test_fmt_toml_fast_and_fallback_full_coverage() {
    let toml_fast_cases: [&str; 6] = [
        "[package]\nname = \"demo\"\nflag = true\noff = false\nzero = 0\nnum = 42\nneg = -7\n",
        "[[bin.item]]\narr_empty = []\narr_vals = [\"a\", true, false, 0, 12, -3]\n",
        "inline = { a = 1, b = [2, 3], c = \"x\" }\n",
        "k = 1\r\n\r\n\r\nk2 = 2\r\n",
        "  k = \"trimmed\"  \n",
        "a = 1\nb = 2",
    ];
    for case in toml_fast_cases {
        let out: String = TomlFormatter::format_toml(case);
        assert!(!out.is_empty());
    }
    let toml_fallback_cases: [&str; 44] = [
        "",
        "\n\nk = 1\n",
        "# comment\nk = 1\n",
        "k = 'single'\n",
        "k = \"esc\\n\"\n",
        "k = \"non-ascii-\u{00E9}\"\n",
        "\tk = 1\n",
        "[bad\n",
        "[[bad]\n",
        "[[bad]]x\n",
        "[a..b]\n",
        "[.a]\n",
        "[a.]\n",
        "[a b]\n",
        "a..b = 1\n",
        "a. = 1\n",
        "= 1\n",
        "k\n",
        "k 1\n",
        "k =\n",
        "k = \"\"\"multi\"\"\"\n",
        "k = \"unterminated\n",
        "k = \"\x01\"\n",
        "k = tru\n",
        "k = truex\n",
        "k = fals\n",
        "k = falsex\n",
        "k = -\n",
        "k = -0\n",
        "k = 01\n",
        "k = 0_1\n",
        "k = 1_000\n",
        "k = -a\n",
        "k = 1.5\n",
        "k = 2026-01-01\n",
        "k = 10:00:00\n",
        "k = 1+2\n",
        "k = @\n",
        "k = 1 extra\n",
        "k = [\n",
        "k = [1\n",
        "k = [1,\n",
        "k = [1,]\n",
        "k = [1 2]\n",
    ];
    for case in toml_fallback_cases {
        let _: String = TomlFormatter::format_toml(case);
    }
    let toml_inline_fallback_cases: [&str; 12] = [
        "k = {\n",
        "k = {}\n",
        "k = { = 1 }\n",
        "k = { a }\n",
        "k = { a 1 }\n",
        "k = { a = { b = 1 } }\n",
        "k = { a = 1\n",
        "k = { a = 1,\n",
        "k = { a = 1, }\n",
        "k = { a = 1 b = 2 }\n",
        "k = \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n",
        "k = [\"a\" = 1]\n",
    ];
    for case in toml_inline_fallback_cases {
        let _: String = TomlFormatter::format_toml(case);
    }
    let toml_branch_cases: [&str; 7] = [
        "[]\n",
        "k = \"\"\n",
        "k = \"\"x\n",
        "k = 123abc\n",
        "k = { a",
        "a = \"\u{00E9}\"\n",
        "a = 1 # c\n",
    ];
    for case in toml_branch_cases {
        let _: String = TomlFormatter::format_toml(case);
    }
}

#[test]
fn test_fmt_yaml_fast_and_fallback_full_coverage() {
    let yaml_fast_cases: [&str; 7] = [
        "a: 1\n\nb: /path/ok\n_c: \"hello\"\narr_empty: []\narr: [1, \"two\", _x]\n",
        "root:\n  child:\n    - item1\n    - \"item2\"\n    - key: val\n      sub:\n        - nested\n",
        "seq:\n- a\n- b\n",
        "seq:\n  - a\n  - b\n",
        "a: 1\nb: 2",
        "k: foo:bar baz\n",
        "x: 1\n",
    ];
    for case in yaml_fast_cases {
        let out: String = YamlFormatter::format_yaml(case);
        assert!(!out.is_empty());
    }
    let long_yaml_forbidden: [&str; 2] = [
        "long_yaml_prefix_key: value_with_comment # trailing\n",
        "long_yaml_prefix_key: value_with_utf8_\u{00E9}_tail\n",
    ];
    for case in long_yaml_forbidden {
        let _: String = YamlFormatter::format_yaml(case);
    }
    let mut deep_map: String = String::new();
    let mut deep_seq: String = String::new();
    let mut deep_seq_map: String = String::new();
    for depth in 0..18 {
        let pad: String = "  ".repeat(depth);
        deep_map.push_str(&format!("{pad}k{depth}:\n"));
        deep_seq.push_str(&format!("{pad}k{depth}:\n"));
        deep_seq_map.push_str(&format!("{pad}- k{depth}:\n"));
    }
    deep_map.push_str(&format!("{}leaf: 1\n", "  ".repeat(18)));
    deep_seq.push_str(&format!("{}- leaf\n", "  ".repeat(18)));
    deep_seq_map.push_str(&format!("{}leaf: 1\n", "  ".repeat(18)));
    let yaml_fallback_cases: [String; 47] = [
        "".to_owned(),
        "a: \u{00E9}\n".to_owned(),
        "a: 1\r\n".to_owned(),
        "a:\t1\n".to_owned(),
        "a: 1 # c\n".to_owned(),
        "a: 's'\n".to_owned(),
        "a: \"\\n\"\n".to_owned(),
        "a: $x\n".to_owned(),
        "a: {b: 1}\n".to_owned(),
        "a: |\n  hi\n".to_owned(),
        "a: >\n  hi\n".to_owned(),
        "a: &anc 1\n".to_owned(),
        "a: *anc\n".to_owned(),
        "a: !tag 1\n".to_owned(),
        "a: ? k\n".to_owned(),
        "\na: 1\n".to_owned(),
        "a: 1\n\n\nb: 2\n".to_owned(),
        "a:\n\n  b: 1\n".to_owned(),
        "a: 1 \n".to_owned(),
        " a: 1\n".to_owned(),
        ": 1\n".to_owned(),
        "1key: 1\n".to_owned(),
        "a.b: 1\n".to_owned(),
        "a:  \n".to_owned(),
        "a: -bad\n".to_owned(),
        "a: two  spaces\n".to_owned(),
        "a: foo: bar\n".to_owned(),
        "a: foo:\n".to_owned(),
        "a: foo%bar\n".to_owned(),
        "a: foo`bar\n".to_owned(),
        "a: foo[bar\n".to_owned(),
        "a: foo]bar\n".to_owned(),
        "a: foo,bar\n".to_owned(),
        "a: foo\"bar\n".to_owned(),
        "a: \"\x01\"\n".to_owned(),
        "a: \"unterminated\n".to_owned(),
        "a: \"x\"y\"\n".to_owned(),
        "a: [1, 2\n".to_owned(),
        "a: [1, ]\n".to_owned(),
        "a: [\"unterminated]\n".to_owned(),
        "a: [\"bad\x01\"]\n".to_owned(),
        "a: [, 1]\n".to_owned(),
        "a: [1 2]\n".to_owned(),
        "a:\n    bad_indent: 1\n".to_owned(),
        "a: 1\n- seq_at_map_scope\n".to_owned(),
        "a:\n  -  double_space\n".to_owned(),
        "a:\n  -\n".to_owned(),
    ];
    for case in &yaml_fallback_cases {
        let _: String = YamlFormatter::format_yaml(case);
    }
    let mut deep_seq15: String = String::new();
    for depth in 0..16 {
        let pad: String = "  ".repeat(depth);
        deep_seq15.push_str(&format!("{pad}k{depth}:\n"));
    }
    deep_seq15.push_str(&format!("{}- leaf\n", "  ".repeat(16)));
    let mut deep_seq_map14: String = String::new();
    for depth in 0..15 {
        let pad: String = "  ".repeat(depth);
        deep_seq_map14.push_str(&format!("{pad}k{depth}:\n"));
    }
    deep_seq_map14.push_str(&format!("{}- item: 1\n", "  ".repeat(15)));
    let yaml_more_cases: [String; 20] = [
        "bare_line_without_colon\n".to_owned(),
        "a:\n  - \"unterminated\n".to_owned(),
        "a: \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n"
            .to_owned(),
        "dangling:\n".to_owned(),
        "a: [a, \"b\"]\n".to_owned(),
        "k: \"ok\"\n".to_owned(),
        "a-b: 1\n".to_owned(),
        "a: x\x01y\n".to_owned(),
        "a: \"\n".to_owned(),
        "a: foo}bar\n".to_owned(),
        "a:\n    - bad_deep_seq\n".to_owned(),
        "  a: 1\n".to_owned(),
        "a:\n  - http://x\n".to_owned(),
        "a:\n  - hello world\n".to_owned(),
        "a:\n  - [1, 2]\n".to_owned(),
        "a:\n  - k:\n      v: 1\n".to_owned(),
        deep_map,
        deep_seq,
        deep_seq15,
        deep_seq_map14,
    ];
    let _: String = YamlFormatter::format_yaml(&deep_seq_map);
    for case in &yaml_more_cases {
        let _: String = YamlFormatter::format_yaml(case);
    }
    let rc_json: &str = "{\"singleQuote\": true}\n";
    assert!(
        WorkspaceFormatter::format_text_by_path(Path::new(".prettierrc"), rc_json)
            .contains("singleQuote")
    );
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new(".prettierrc"), "a: [[\n"),
        "a: [[\n"
    );
    assert_eq!(YamlFormatter::format_yaml("a: [[\n"), "a: [[\n");
}

#[test]
fn test_fmt_json_fast_and_fallback_full_coverage() {
    let json_fast_cases: [&str; 8] = [
        "{}",
        "[]",
        "{\"t\": true, \"f\": false, \"n\": null, \"z\": 0, \"pos\": 123, \"neg\": -45}",
        "{\"empty_obj\": {}, \"empty_arr\": []}",
        "{\r\n\"a\": 1,\r\"b\": [1, 2, 3]\r\n}",
        "[\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\", \"b\"]",
        "{\n\"k\": 1\n}",
        "{\"a\": 1, \"b\": \"two\"}",
    ];
    for case in json_fast_cases {
        let out: String = JsonFormatter::format_json(case).unwrap();
        assert!(!out.is_empty());
    }
    let mut big_str: String = String::with_capacity(66_000);
    big_str.push_str("{\"k\":\"");
    big_str.push_str(&"a".repeat(65_600));
    big_str.push_str("\"}");
    assert!(JsonFormatter::format_json(&big_str).is_ok());
    let mut many_entries: String = String::from("{");
    for idx in 0..258 {
        if idx > 0 {
            many_entries.push(',');
        }
        many_entries.push_str(&format!("\"k{idx}\":1"));
    }
    many_entries.push('}');
    assert!(JsonFormatter::format_json(&many_entries).is_ok());
    let mut two_half_objs: String = String::from("{\"a\":{");
    for idx in 0..129 {
        if idx > 0 {
            two_half_objs.push(',');
        }
        two_half_objs.push_str(&format!("\"a{idx}\":1"));
    }
    two_half_objs.push_str("},\"b\":{");
    for idx in 0..129 {
        if idx > 0 {
            two_half_objs.push(',');
        }
        two_half_objs.push_str(&format!("\"b{idx}\":1"));
    }
    two_half_objs.push_str("}}");
    assert!(JsonFormatter::format_json(&two_half_objs).is_ok());
    let mut many_nodes: String = String::from("{\"a\":{");
    for idx in 0..127 {
        if idx > 0 {
            many_nodes.push(',');
        }
        many_nodes.push_str(&format!("\"n{idx}\":[]"));
    }
    many_nodes.push_str("},\"b\":{");
    for idx in 0..129 {
        if idx > 0 {
            many_nodes.push(',');
        }
        many_nodes.push_str(&format!("\"m{idx}\":[]"));
    }
    many_nodes.push_str("}}");
    assert!(JsonFormatter::format_json(&many_nodes).is_ok());
    let mut many_items: String = String::from("[");
    for idx in 0..258 {
        if idx > 0 {
            many_items.push(',');
        }
        many_items.push_str(&idx.to_string());
    }
    many_items.push(']');
    assert!(JsonFormatter::format_json(&many_items).is_ok());
    let mut two_half_arrs: String = String::from("[[");
    for idx in 0..129 {
        if idx > 0 {
            two_half_arrs.push(',');
        }
        two_half_arrs.push_str(&idx.to_string());
    }
    two_half_arrs.push_str("],[");
    for idx in 0..129 {
        if idx > 0 {
            two_half_arrs.push(',');
        }
        two_half_arrs.push_str(&idx.to_string());
    }
    two_half_arrs.push_str("]]");
    assert!(JsonFormatter::format_json(&two_half_arrs).is_ok());
    let deep_obj: &str = "{\"a\":{\"b\":{\"c\":{\"d\":{\"e\":{\"f\":{\"g\":{\"h\":{\"i\":{\"j\":{\"k\":{\"l\":{\"m\":1}}}}}}}}}}}}}";
    assert!(JsonFormatter::format_json(deep_obj).is_ok());
    let deep_arr: &str = "[[[[[[[[[[[[[1]]]]]]]]]]]]]";
    assert!(JsonFormatter::format_json(deep_arr).is_ok());
    let nested_parity_cases: [&str; 13] = [
        "[[1,2],[3,4]]",
        "[{\"a\":1},{\"b\":2}]",
        "[{\"a\":1,\"b\":\"hello\"},{\"c\":[1,2,3],\"d\":{\"e\":true,\"f\":null}}]",
        "[\n{\n\"a\":1\n},\n{\"b\":2}\n]",
        "{\"items\":[{\"id\":1,\"tags\":[\"alpha\",\"beta\"]},{\"id\":2,\"tags\":[]}],\"meta\":{\"ok\":true,\"empty\":{}}}",
        "{\"matrix\":[[1,2,3,4,5,6,7,8,9,10],[11,12,13,14,15,16,17,18,19,20],[21,22,23,24,25,26,27,28,29,30]]}",
        "{\"long_array\":[{\"name\":\"service-alpha\",\"port\":8080,\"enabled\":true},{\"name\":\"service-beta\",\"port\":8081,\"enabled\":false}]}",
        "[{\"a\":1,\"b\":2,\"c\":3,\"d\":4,\"e\":5,\"f\":6,\"g\":7,\"h\":8,\"i\":9,\"j\":10}]",
        "[[]]",
        "[{}]",
        "{\"a\":[{\"b\":[1,2,3]}]}",
        "{\"name\":\"demo\",\"version\":\"1.0.0\",\"scripts\":{\"build\":\"tsc\",\"test\":\"vitest\"},\"keywords\":[\"a\",\"b\"],\"deps\":{}}",
        "[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40]",
    ];
    let mut exact_256_obj: String = String::from("{");
    for idx in 0..256 {
        if idx > 0 {
            exact_256_obj.push(',');
        }
        exact_256_obj.push_str(&format!("\"k{idx}\":{idx}"));
    }
    exact_256_obj.push('}');
    assert!(JsonFormatter::format_json(&exact_256_obj).is_ok());
    let mut exact_256_arr: String = String::from("[");
    for idx in 0..256 {
        if idx > 0 {
            exact_256_arr.push(',');
        }
        exact_256_arr.push_str(&idx.to_string());
    }
    exact_256_arr.push(']');
    assert!(JsonFormatter::format_json(&exact_256_arr).is_ok());
    let mut json_opts: Options = tidy::Options::default().json;
    json_opts.dialect = Dialect::Json;
    json_opts.width = 80;
    json_opts.tab_width = 2;
    json_opts.object_wrap = ObjectWrap::Preserve;
    let mut stringify_opts: Options = json_opts.clone();
    stringify_opts.dialect = Dialect::Stringify;
    for case in nested_parity_cases {
        let got_json: String = JsonFormatter::format_json(case).unwrap();
        let exp_json: String = format(case, &json_opts).unwrap();
        assert_eq!(got_json, exp_json, "json mismatch for: {case}");
        let got_str: String = JsonFormatter::format_json_stringify(case).unwrap();
        let exp_str: String = format(case, &stringify_opts).unwrap();
        assert_eq!(got_str, exp_str, "stringify mismatch for: {case}");
    }
    let json_fallback_cases: [&str; 38] = [
        "",
        "   ",
        "{\n\n\"a\": 1}",
        "{\r\n\r\n\"a\": 1}",
        "{\r\r\"a\": 1}",
        "{\"a\": \"esc\\n\"}",
        "{\"a\": \"\x01\"}",
        "{\"a\": \"\u{00E9}\"}",
        "{\"a\": \"unterminated",
        "{1: 2}",
        "{\"a\": tru}",
        "{\"a\": fals}",
        "{\"a\": nul}",
        "{\"a\": -}",
        "{\"a\": -0}",
        "{\"a\": 01}",
        "{\"a\": -a}",
        "{\"a\": 1.5}",
        "{\"a\": 1e2}",
        "{\"a\": 1E2}",
        "{\"a\": @}",
        "{",
        "{\n}",
        "{\"a\"",
        "{\"a\" 1}",
        "{\"a\": 1",
        "{\"a\": 1,",
        "{\"a\": 1,}",
        "{\"a\": 1 2}",
        "[",
        "[\n]",
        "[1",
        "[1,",
        "[1,]",
        "[1 2]",
        "{\"a\": 1} trailing",
        "{\"a\": 1, \"b\": [1, 2]}",
        "{\n  \"a\": 1\n}",
    ];
    for case in json_fallback_cases {
        let _: Result<String, io::Error> = JsonFormatter::format_json(case);
    }
    let mut flat_64: String = String::from("{");
    for idx in 0..64 {
        if idx > 0 {
            flat_64.push(',');
        }
        flat_64.push_str(&format!("\"k{idx}\":{idx}"));
    }
    flat_64.push('}');
    assert!(JsonFormatter::format_json(&flat_64).is_ok());
    for case in [
        "{\"a\":1}\r",
        "-",
        "0",
        "{\"k\":\"0123456789abcdef0123456789\\n\"}",
        "{\"k\":\"0123456789abcdef0123456789\x01\"}",
        "{\"k\":\"0123456789abcdef0123456789\u{00E9}\"}",
        "{\"k\":\"0123456789abcdef0123456789unterminated",
    ] {
        let _: Result<String, io::Error> = JsonFormatter::format_json(case);
    }
    assert!(JsonFormatter::format_json_stringify("{invalid").is_err());
    assert_eq!(JsonFormatter::format_jsonc("{invalid"), "{invalid");
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("bad.json"), "{invalid"),
        "{invalid"
    );
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("package.json"), "{invalid"),
        "{invalid"
    );
}

#[tokio::test]
async fn test_fmt_driver_detect_ignore_and_parallel_full_coverage() {
    let extra_kinds: [(&str, FileFormatKind); 25] = [
        ("", FileFormatKind::Unsupported),
        ("commit-msg", FileFormatKind::PlainText),
        ("pre-push", FileFormatKind::PlainText),
        (".hidden_unknown", FileFormatKind::Unsupported),
        ("DockerfileX", FileFormatKind::Unsupported),
        ("LICENSE.bak", FileFormatKind::Unsupported),
        ("Makefile.other", FileFormatKind::Unsupported),
        ("makefile", FileFormatKind::PlainTextPreserveTabs),
        ("custom.unknown", FileFormatKind::Unsupported),
        ("prefix.bin", FileFormatKind::Unsupported),
        ("a.", FileFormatKind::Unsupported),
        ("a.12345678901234567", FileFormatKind::Unsupported),
        ("a.rx", FileFormatKind::Unsupported),
        ("a.mk", FileFormatKind::PlainText),
        ("a.mx", FileFormatKind::Unsupported),
        ("a.tx", FileFormatKind::Unsupported),
        ("a.yx", FileFormatKind::Unsupported),
        ("a.jx", FileFormatKind::Unsupported),
        ("a.cx", FileFormatKind::Unsupported),
        ("a.sx", FileFormatKind::Unsupported),
        ("a.lx", FileFormatKind::Unsupported),
        ("a.hx", FileFormatKind::Unsupported),
        ("a.vx", FileFormatKind::Unsupported),
        ("a.wx", FileFormatKind::Unsupported),
        ("a.conf", FileFormatKind::PlainText),
    ];
    for (name, expected) in extra_kinds {
        assert_eq!(
            WorkspaceFormatter::detect_format_kind(Path::new(name)),
            expected
        );
    }
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new(""), "raw"),
        "raw"
    );
    assert_eq!(
        WorkspaceFormatter::format_text_by_path(Path::new("/"), "raw"),
        "raw"
    );
    assert!(
        WorkspaceFormatter::format_text_by_path(
            Path::new("a.tsx"),
            "export const X = () => <div />\n"
        )
        .contains("div")
    );
    assert!(
        WorkspaceFormatter::format_text_by_path(Path::new("a.scss"), ".a{color:\"red\"}\n")
            .contains("red")
    );
    assert!(
        WorkspaceFormatter::format_text_by_path(Path::new("a.less"), ".a{color:\"red\"}\n")
            .contains("red")
    );
    assert!(
        WorkspaceFormatter::format_text_by_path(
            Path::new("a.vue"),
            "<template><div /></template>\n"
        )
        .contains("div")
    );
    let root: PathBuf = temp_dir().join(format!("crate_cli_fmt_drv_{}", process::id()));
    let _: io::Result<()> = remove_dir_all(&root).await;
    create_dir_all(root.join("plain_ignore")).await.unwrap();
    write(
        root.join("plain_ignore/.prettierignore"),
        "# comment\n\n/\n/anchored.js\nskip_dir/\nfoo?.js\n**bar.js\na?b.js\n/a?b.js\n**/z*.js\na*/b*\nfoo**/bar.js\nfoo/**\nfoo/**x\n",
    )
    .await
    .unwrap();
    create_dir_all(root.join("plain_ignore/skip_dir"))
        .await
        .unwrap();
    create_dir_all(root.join("plain_ignore/a")).await.unwrap();
    create_dir_all(root.join("plain_ignore/foo")).await.unwrap();
    create_dir_all(root.join("plain_ignore/fooz"))
        .await
        .unwrap();
    write(root.join("plain_ignore/a/b.js"), "const ab = \"1\"\n")
        .await
        .unwrap();
    write(root.join("plain_ignore/foo/x.js"), "const fx = \"1\"\n")
        .await
        .unwrap();
    write(root.join("plain_ignore/fooz/bar.js"), "const fz = \"1\"\n")
        .await
        .unwrap();
    write(root.join("plain_ignore/anchored.js"), "const a = \"1\"\n")
        .await
        .unwrap();
    write(root.join("plain_ignore/skip_dir/x.js"), "const b = \"2\"\n")
        .await
        .unwrap();
    write(root.join("plain_ignore/foo1.js"), "const c = \"3\"\n")
        .await
        .unwrap();
    write(root.join("plain_ignore/zzbar.js"), "const d = \"4\"\n")
        .await
        .unwrap();
    let long_seg: String = "a".repeat(140);
    let long_dir: PathBuf = root.join("plain_ignore").join(&long_seg).join(&long_seg);
    create_dir_all(&long_dir).await.unwrap();
    write(long_dir.join("ok.js"), "const e = \"5\"\n")
        .await
        .unwrap();
    #[cfg(unix)]
    {
        write(
            root.join("plain_ignore/back\\slash.js"),
            "const f = \"6\"\n",
        )
        .await
        .unwrap();
        let bad_utf8: PathBuf = root.join("plain_ignore/bad_utf8.js");
        write(&bad_utf8, [0xFFu8, 0xFEu8]).await.unwrap();
        let _: io::Result<Output> = Command::new("mkfifo")
            .arg(root.join("plain_ignore/pipe_fifo"))
            .output();
    }
    let plain_rep: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&root.join("plain_ignore"), false).unwrap();
    assert!(plain_rep.get_files_formatted() >= 1);
    let anc_dir: PathBuf = root.join("ancestor_ignore");
    create_dir_all(anc_dir.join("foo")).await.unwrap();
    write(anc_dir.join(".prettierignore"), "foo/\n!foo/\n")
        .await
        .unwrap();
    write(anc_dir.join("foo/bar.js"), "const z = \"1\"\n")
        .await
        .unwrap();
    let anc_rep: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&anc_dir, false).unwrap();
    assert_eq!(anc_rep.get_files_scanned(), 0);
    let missing_rep: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&root.join("nonexistent_entry"), false)
            .unwrap();
    assert_eq!(missing_rep.get_files_scanned(), 0);
    let single_unsupported: PathBuf = root.join("plain.py");
    write(&single_unsupported, "x=1\n").await.unwrap();
    let single_unsup_rep: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&single_unsupported, false).unwrap();
    assert_eq!(single_unsup_rep.get_files_scanned(), 0);
    let par_dir: PathBuf = root.join("parallel_text");
    create_dir_all(&par_dir).await.unwrap();
    for idx in 0..24 {
        let content: &str = if idx % 2 == 0 {
            "#   Unformatted\n"
        } else {
            "# Formatted\n"
        };
        write(par_dir.join(format!("f{idx:02}.md")), content)
            .await
            .unwrap();
    }
    #[cfg(unix)]
    {
        let ro_path: PathBuf = par_dir.join("f00.md");
        set_permissions(&ro_path, Permissions::from_mode(0o444)).unwrap();
        assert!(WorkspaceFormatter::format_workspace_text_files(&par_dir, false).is_err());
        set_permissions(&ro_path, Permissions::from_mode(0o644)).unwrap();
        for idx in 0..24 {
            let content: &str = if idx % 2 == 0 {
                "#   Unformatted\n"
            } else {
                "# Formatted\n"
            };
            write(par_dir.join(format!("f{idx:02}.md")), content)
                .await
                .unwrap();
        }
    }
    let par_rep: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&par_dir, false).unwrap();
    assert_eq!(par_rep.get_files_scanned(), 24);
    assert_eq!(par_rep.get_files_formatted(), 12);
    let _: io::Result<()> = remove_dir_all(&root).await;
}

#[test]
fn test_fmt_markdown_fast_embed_and_quirks_full_coverage() {
    let long_cell: String = "a".repeat(36);
    let exact_32: String = "b".repeat(32);
    let fast_md: String = format!(
        concat!(
            "# Heading 1\n",
            "## Heading with a,b;c?d=e+f!g(h)/i-j.k:l\n",
            "```\n",
            "plain code\n",
            "```\n",
            "```plain-text\n",
            "dash lang\n",
            "```\n",
            "```json\n",
            "{{\"k\": 1}}\n",
            "```\n",
            "```yaml\n",
            "a: \"b\"\n",
            "```\n",
            "| Left | Center | Right | None | Empty |\n",
            "|:-----|:------:|------:|------|-------|\n",
            "| {long_cell} | x | y | {exact_32} | |\n",
            "| 1 | 2 | 3 | 4 | 5 |\n",
            "- ul1\n",
            "  - ul2\n",
            "1. ol1\n",
            "2. ol2\n",
            "```rust\n",
            "fn main() {{}}\n",
            "```\n",
        ),
        long_cell = long_cell,
        exact_32 = exact_32
    );
    let fast_out: String = MarkdownFormatter::format_markdown(&fast_md);
    assert!(fast_out.contains("# Heading 1"));
    assert!(fast_out.contains("| :---"));
    assert!(fast_out.contains("1. ol1\n2. ol2\n"));
    let crlf_table: &str = "| A | B |\r\n|---|---|\r\n| 1 | 2 |\r\n\r\n```txt\r\nhi\r\n```\r\n";
    let _: String = MarkdownFormatter::format_markdown(crlf_table);
    let mut wide_row: String = String::from("|");
    let mut wide_delim: String = String::from("|");
    for idx in 0..17 {
        wide_row.push_str(&format!(" c{idx} |"));
        wide_delim.push_str("---|");
    }
    let mut tall_table: String = String::from("| A |\n|---|\n");
    for idx in 0..33 {
        tall_table.push_str(&format!("| r{idx} |\n"));
    }
    let md_fast_bailouts: [String; 42] = [
        "".to_owned(),
        "   \n   \n".to_owned(),
        "# \u{00E9}\n".to_owned(),
        "# heading  two  spaces\n".to_owned(),
        "# http://example.com\n".to_owned(),
        "####### too deep\n".to_owned(),
        "#\n".to_owned(),
        "#no_space\n".to_owned(),
        "#   \n".to_owned(),
        "# trailing #\n".to_owned(),
        "# *em*\n".to_owned(),
        "````txt\nhi\n````\n".to_owned(),
        "```bad lang!\nhi\n```\n".to_owned(),
        "```js\nconst a = \"x\"\n```\n".to_owned(),
        "```txt\nunclosed".to_owned(),
        "```txt\n```\n".to_owned(),
        "```txt\nline\r\n```\n".to_owned(),
        "```json\n{invalid}\n```\n".to_owned(),
        "```yaml\na: [[\n```\n".to_owned(),
        "|\n".to_owned(),
        "| a\n".to_owned(),
        format!("{wide_row}\n{wide_delim}\n{wide_row}\n"),
        "| *em* |\n|---|\n| x |\n".to_owned(),
        "| a |\n".to_owned(),
        "| a |\nnot_delim\n".to_owned(),
        "| a |\n|---|---|\n| 1 |\n".to_owned(),
        "| a |\n| |\n| 1 |\n".to_owned(),
        "| a |\n|:|\n| 1 |\n".to_owned(),
        "| a |\n|-x-|\n| 1 |\n".to_owned(),
        "| a | b |\n|---|\n| 1 | 2 |\n".to_owned(),
        "| a |\n|---|\n".to_owned(),
        "| a |\n|---|\n| \u{00E9} |\n".to_owned(),
        "| a | b |\n|---|---|\n| 1 |\n".to_owned(),
        "| a |\n|---|\n| 1 |\n\ntext\n".to_owned(),
        tall_table,
        " - odd_ul\n".to_owned(),
        "- a\n\n- b\n".to_owned(),
        "- a\n    - deep\n".to_owned(),
        "  - leading_indent\n".to_owned(),
        "- *em*\n".to_owned(),
        "1. a\n\n2. b\n".to_owned(),
        "2. bad_start\n".to_owned(),
    ];
    for case in &md_fast_bailouts {
        let _: String = MarkdownFormatter::format_markdown(case);
    }
    let md_more_bailouts: [&str; 14] = [
        "1. a\n3. skip\n",
        "1. *em*\n",
        "1234. too_many_digits\n",
        "1a not_ol\n",
        "1.no_space\n",
        "| a |\n|---|\n| 1 |",
        "-   \n",
        "# HeadingNoNewline",
        "| a |\n|---|",
        "| a |\n\n",
        "| a |\n|---\n",
        "-\n",
        "1\n",
        "2. badstart\n",
    ];
    for case in md_more_bailouts {
        let _: String = MarkdownFormatter::format_markdown(case);
    }
    let md_embedded_all: &str = concat!(
        "```superlongunknownlanguage123\nraw\n```\n\n",
        "```jsonc\n{\"a\": 1, /* c */}\n```\n\n",
        "```json5\n{a: '1',}\n```\n\n",
        "```cjs\nmodule.exports = \"x\"\n```\n\n",
        "```jsx\nconst a = <div className='x' />\n```\n\n",
        "```cts\nconst x: number = 1\n```\n\n",
        "```tsx\nconst X = () => <div className='x' />\n```\n\n",
        "```css\n---\na: \"1\"\n---\nbody{color:\"red\"}\n```\n\n",
        "```scss\n.a { .b { color: \"red\"; } }\n```\n\n",
        "```less\n@x: 1;\n.a { width: @x; }\n```\n\n",
        "```html\n<style>body{color:\"red\"}</style>\n```\n\n",
        "```vue\n<template><div /></template>\n<style>.a{color:\"red\"}</style>\n```\n\n",
        "- list\n\n",
        "  ```yaml\n  a: \"1\"\n  ```\n\n",
        "  ```json\n  {\"a\": 1}\n  ```\n\n",
        "  ```jsonc\n  {\"a\": 1,}\n  ```\n\n",
        "  ```json5\n  {a: '1',}\n  ```\n\n",
        "  ```js\n  const x = \"1\"\n  ```\n\n",
        "  ```ts\n  const x: string = \"1\"\n  ```\n\n",
        "  ```css\n  ---\n  k: \"v\"\n  ---\n  body{color:\"red\"}\n  ```\n\n",
        "  ```html\n  <style>body{color:\"red\"}</style>\n  ```\n\n",
        "  ```vue\n  <template><div /></template>\n  <style>.a{color:\"red\"}</style>\n  ```\n\n",
        "  ````md\n  ```txt\n  inner\n  ```\n  ````\n",
    );
    let emb_out: String = MarkdownFormatter::format_markdown(md_embedded_all);
    assert!(emb_out.contains("```vue"));
    let deep_md_embed: &str = concat!(
        "```````markdown\n",
        "``````markdown\n",
        "`````markdown\n",
        "````markdown\n",
        "```markdown\n",
        "# level 5\n",
        "```\n",
        "````\n",
        "`````\n",
        "``````\n",
        "```````\n",
    );
    let _: String = MarkdownFormatter::format_markdown(deep_md_embed);
    let triple_em_cases: [&str; 12] = [
        "---\ntitle: ***keep***\n---\n\n***bold*** and ___under___",
        "+++\ntitle = \"***keep***\"\n+++\n\n***bold***\r\n",
        "---\nno closing frontmatter ***bold***\n",
        "```txt\n***keep***\n```\n\n~~~txt\n***keep2***\n~~~\n\n***after***\n",
        "> - item\n>\n>   ***quoted***\n\nparagraph ***a***\n    indented_cont ***b***\n",
        "\tcode ***keep***\n\n* * *\n\n* _ *\n\n# Heading\n\n    indented ***keep***\n\n####### not heading\n\n- - -\n\n- - x\n\n***end***\n",
        "\\***esc*** \\é ***ok*** `***code***` `` `***c2***` `` ``unclosed ***x***\n",
        "[a]( https://x.com \"title \\\"q\\\"\" ) [b](https://y.com (paren) ) [c](https://z.com) [d](<https://a.com/\\>x>) [e](<bad<>) [f](<unclosed) [g](bad(unbal) [h](ok(bal)) ***ok***\n",
        "<https://a.com/***x***> <span>***y***</span> <!-***z***-> <1not> <a<b <unclosed < ***ok***\n",
        "a___no___ ***\\*x*** ***`***`y*** ***unclosed ****four**** *** space*** ***x***é ___a___b ***ok***\n",
        "1) ordered\n1.\n-     five_spaces\n+\titem\n1234567890. too_long\n1x not_list\n-no_space\n``not_fence\n```backtick`in_info\n***ok***\n",
        "***a***\r\n",
    ];
    for case in triple_em_cases {
        let _: String = MarkdownFormatter::format_markdown(case);
    }
    let quirks_cases: [&str; 12] = [
        "---\na: \"1\"\n---\n\n[a](https://x.com \"t\")\n",
        "+++\na = \"1\"\n+++\n\n[a](https://x.com \"t\")\n",
        "---\nno close [a](https://x.com \"t\")\n",
        "```\n```\n\n> ```\n> ```\n\n~~~\n~~~\n",
        "```txt\nline\n```\n\n```\n```\n",
        "- item\n  - nested\n    ```\n    ```\n\noutside [a](https://x.com \"t\")\n",
        "para [a](https://x.com \"t\")\n    cont [b](https://y.com \"u\")\n",
        "[^fn]: not link def \"title\"\n[esc\\]]: https://x.com \"title\"\n[no_colon] \"t\"\n[no_dest]: \n[no_title]: https://x.com\n[unclosed]: https://x.com \"open\n[trailing]: https://x.com \"t\" extra\n[keep_dq]: https://x.com \"it's (keep)\"\n[paren]: https://x.com \"it's \\\"quoted\\\"\"\n[esc_utf]: https://x.com \"\\é \\\"q\\\" \\a é\"\n",
        "\\é \\[x](https://x.com \"t\") `code \"[a](https://x.com \"t\")\"` [ok]( https://x.com \"t\" ) [bad](https://x.com \"t\" x) [no_t](https://x.com) [u](https://x.com \"unclosed) é\n",
        "[def]: https://x.com \"t\" [inline](https://y.com \"u\")\n",
        "```txt\nline1\n```",
        "~~~\n~~~\n\n[a](https://x.com \"keep 'single'\")\n",
    ];
    for case in quirks_cases {
        let _: String = MarkdownFormatter::format_markdown(case);
    }
    let extra_triple_cases: [&str; 22] = [
        "```txt\n    ```\n```\n\n***after***\n",
        "*\t*\t*\n\n-\t-\t-\n\n___under___\n",
        "***ok*** \\",
        "***ok*** \\x",
        "***ok*** `code`",
        "***ok*** ]",
        "***ok*** ]x",
        "***ok*** *",
        "foo ***",
        "*****five*****",
        "\\***only_escaped***\n",
        "***x*** [a](   ",
        "***x*** [a](\thttps://x.com)",
        "***x*** [a](https://x.com",
        "***x*** [a](https://x.com\t't')",
        "***x*** [a](<https://x.com>x)",
        "***x*** [a](https://x.com \"unclosed",
        "***x*** [a](https://x.com \"\\",
        "***x*** [a](https://x.com \"t\"   ",
        "***x*** [a](https://x.com \"t\"\t)",
        "***x*** [a](https://x.com \"t\" extra)",
        "***x*** [a](https://x.com \"t\"",
    ];
    for case in extra_triple_cases {
        let _: String = MarkdownFormatter::format_markdown(case);
    }
    let extra_triple_more: [&str; 9] = [
        "***x*** <a",
        ">a\n\n***x***\n",
        "123\n\n-   \n\n#\n\n#\tH\n\n#nospace\n\n***x***\n",
        "`code` ***ok***\n",
        "***x*** [a](https://x.com   ",
        "***x*** [a](<https://x.com\\",
        "***x*** [a](https://x.com\\",
        "***x*** [a]()",
        "***x*** [a](bad(unbal",
    ];
    for case in extra_triple_more {
        let _: String = MarkdownFormatter::format_markdown(case);
    }
    let extra_quirks_cases: [&str; 19] = [
        "[a](https://x.com \"t\")\n\n```txt\n    ```\nbody\n```\n",
        "***\n\n[a](https://x.com \"t\")\n",
        "[def]: https://x.com \"see [a](https://y.com \\\"u\\\")\"\n",
        "[^fn]: \"x\"\n\n[def]: https://x.com \"t\"\n",
        "[a\\]]: https://x.com \"t\"\n",
        "[unclosed \"x\"\n\n[def]: https://x.com \"t\"\n",
        "[no_colon] \"x\"\n\n[def]: https://x.com \"t\"\n",
        "[a]: <unclosed \"x\"\n",
        "[a]:\t\"x\"\n",
        "[a]: https://x.com\t\"t\"\n",
        "[p1]: https://x.com \"it's \\\"q\\\" (p\"\n\n[p2]: https://x.com \"it's \\\"q\\\" p)\"\n",
        "\"q\" x](   )\n",
        "\"q\" x](\ta\t\"t\"\t)\n",
        "\"q\" x](\n\n\"q\" x](a\\b \"t\")\n\n\"q\" x](a\t\n",
        "\"q\" x](<a\\>>\"t\")\n\n\"q\" x](a \"t\"  \n\n\"q\" x](a \"t\" x)\n",
        "\"q\" x](a \"t\") `code` \\x ]\n\n\"q\" x](a \"t\\\"\")\n\n\"q\" x](a \"\\\\\"\n",
        "[a](https://x.com \"t\") `code`\n",
        "`code` [a](https://x.com \"t\")\n",
        "<!--\n***\n[\"\\\n[\"a\"]:\n[\"a\"]:\thttps://x.com\t\"t\"\n[\"a\"]: https://x.com   \n\"q\" x](\thttps://x.com\t\"t\"\t)\n\"q\" x](https://x.com   \n[p1]: https://x.com \"it's \\\"q\\\" (p\"\n[p2]: https://x.com \"it's \\\"q\\\" p)\"\n-->\n",
    ];
    for case in extra_quirks_cases {
        let _: String = MarkdownFormatter::format_markdown(case);
    }
}

#[test]
fn test_toml_fast_path_dotted_keys_and_prettierignore_globs() {
    let toml_in: &str = "[package]\nname = \"demo\"\nversion.workspace = true\nedition.workspace = true\n\n[dependencies]\nserde = { version = \"1.0\", features = [\"derive\"] }\n";
    let toml_out: String = TomlFormatter::format_toml(toml_in);
    assert_eq!(toml_out, toml_in);
    assert_eq!(TomlFormatter::format_toml(&toml_out), toml_out);
}

#[tokio::test]
async fn test_parallel_multi_directory_discovery_and_workspace_formatting() {
    static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(1);
    let seq: u64 = NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed);
    let root: PathBuf = temp_dir().join(format!("crate_cli_parallel_dirs_{}_{seq}", process::id()));
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    create_dir_all(&root).await.unwrap();
    write(
        root.join(".prettierignore"),
        "ignored_dir/\nignored.json\ncrate_0/ignored_sub/\ncrate_0/skip_nested.json\n",
    )
    .await
    .unwrap();
    write(root.join("ignored.json"), "{\"x\":1}\n")
        .await
        .unwrap();
    write(root.join("root.json"), "{\"a\":1,\"b\":2}\n")
        .await
        .unwrap();
    write(root.join("README.txt"), "plain\n").await.unwrap();
    create_dir_all(root.join("ignored_dir")).await.unwrap();
    write(root.join("ignored_dir/skip.json"), "{\"skip\":1}\n")
        .await
        .unwrap();
    create_dir_all(root.join("target")).await.unwrap();
    write(root.join("target/skip.json"), "{\"skip\":2}\n")
        .await
        .unwrap();
    let mut members: Vec<String> = Vec::new();
    for idx in 0..6usize {
        let dir_name: String = format!("crate_{idx}");
        let dir: PathBuf = root.join(&dir_name);
        create_dir_all(dir.join("src")).await.unwrap();
        write(
            dir.join("Cargo.toml"),
            format!("[package]\nname = \"{dir_name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
        )
        .await
        .unwrap();
        write(dir.join("data.json"), "{\"z\":1,\"a\":2}\n")
            .await
            .unwrap();
        write(
            dir.join("src/lib.rs"),
            "#[derive(Debug, Clone)]\npub struct Demo;\n",
        )
        .await
        .unwrap();
        members.push(format!("\"{dir_name}\""));
    }
    write(
        root.join("Cargo.toml"),
        format!("[workspace]\nmembers = [{}]\n", members.join(", ")),
    )
    .await
    .unwrap();
    #[cfg(unix)]
    {
        let _: Result<(), io::Error> = symlink(root.join("root.json"), root.join("link.json"));
        let _: Result<(), io::Error> = symlink(
            root.join("root.json"),
            root.join("crate_0/nested_link.json"),
        );
    }
    create_dir_all(root.join("crate_0/ignored_sub"))
        .await
        .unwrap();
    write(root.join("crate_0/ignored_sub/skip.json"), "{\"skip\":3}\n")
        .await
        .unwrap();
    create_dir_all(root.join("crate_0/target")).await.unwrap();
    write(root.join("crate_0/target/skip.json"), "{\"skip\":5}\n")
        .await
        .unwrap();
    write(root.join("crate_0/skip_nested.json"), "{\"skip\":4}\n")
        .await
        .unwrap();
    let report: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&root, false).unwrap();
    assert_eq!(report.get_files_scanned(), 14);
    assert!(report.get_files_formatted() >= 7);
    let check_ok: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&root, true).unwrap();
    assert_eq!(check_ok.get_files_formatted(), 0);
    let manifest_path: PathBuf = root.join("Cargo.toml");
    let unified: UnifiedFmtReport = WorkspaceFormatter::execute_unified_fmt(&manifest_path, false)
        .await
        .unwrap();
    assert_eq!(unified.get_files_scanned(), 14);
    let sorted_lib: String = read_to_string(root.join("crate_0/src/lib.rs"))
        .await
        .unwrap();
    assert!(sorted_lib.contains("#[derive(Clone, Debug)]"));
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[tokio::test]
async fn test_parallel_rustfmt_editions_targets_check_write_and_glob_fallback() {
    let root: PathBuf = temp_dir().join("crate_cli_parallel_rustfmt_sharding");
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    create_dir_all(root.join("pkg_ws/src/sub")).await.unwrap();
    create_dir_all(root.join("pkg_ws/src/target"))
        .await
        .unwrap();
    create_dir_all(root.join("pkg_ws/tests")).await.unwrap();
    create_dir_all(root.join("pkg_legacy/src")).await.unwrap();
    create_dir_all(root.join("pkg_empty")).await.unwrap();
    write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"pkg_ws\", \"pkg_legacy\", \"pkg_empty\"]\n\n[workspace.package]\nedition = \"2024\"\n",
    )
    .await
    .unwrap();
    write(
        root.join("pkg_ws/Cargo.toml"),
        "[package]\nname = \"pkg_ws\"\nversion = \"0.1.0\"\nedition.workspace = true\nbuild = \"custom_build.rs\"\n\n[lib]\npath = \"custom_lib.rs\"\n\n[[bin]]\nname = \"pkg_bin\"\npath = \"custom_bin.rs\"\n\n[[bin]]\nname = \"pkg_dup\"\npath = \"src/sub/mod.rs\"\n\n[[bin]]\nname = \"pkg_no_path\"\n\n[[example]]\nname = \"pkg_dir_path\"\npath = \"src\"\n\n[[test]]\nname = \"pkg_dup_lib\"\npath = \"custom_lib.rs\"\n",
    )
    .await
    .unwrap();
    write(root.join("pkg_ws/custom_build.rs"), "fn main() {}\n")
        .await
        .unwrap();
    write(
        root.join("pkg_ws/custom_lib.rs"),
        "pub fn a() -> i32 { 1 }\n",
    )
    .await
    .unwrap();
    write(root.join("pkg_ws/custom_bin.rs"), "fn main() {}\n")
        .await
        .unwrap();
    write(root.join("pkg_ws/src/readme.txt"), "not rust\n")
        .await
        .unwrap();
    write(
        root.join("pkg_ws/src/sub/mod.rs"),
        "pub fn b() -> i32 {2}\n",
    )
    .await
    .unwrap();
    write(root.join("pkg_ws/src/target/ignored.rs"), "fn x(){}\n")
        .await
        .unwrap();
    write(root.join("pkg_ws/tests/t.rs"), "#[test]\nfn t() {}\n")
        .await
        .unwrap();
    write(
        root.join("pkg_legacy/Cargo.toml"),
        "[package]\nname = \"pkg_legacy\"\nversion = \"0.1.0\"\nedition = { workspace = false }\n",
    )
    .await
    .unwrap();
    write(root.join("pkg_legacy/build.rs"), "fn main() {}\n")
        .await
        .unwrap();
    write(root.join("pkg_legacy/src/lib.rs"), "pub fn legacy() {}\n")
        .await
        .unwrap();
    write(
        root.join("pkg_empty/Cargo.toml"),
        "[package]\nname = \"pkg_empty\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .await
    .unwrap();
    let manifest_path: PathBuf = root.join("Cargo.toml");
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&manifest_path, true)
            .await
            .is_err()
    );
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&manifest_path, false)
            .await
            .is_ok()
    );
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&manifest_path, true)
            .await
            .is_ok()
    );
    let single_root: PathBuf = root.join("single_pkg");
    create_dir_all(single_root.join("src/sub")).await.unwrap();
    create_dir_all(single_root.join("src/target"))
        .await
        .unwrap();
    write(
        single_root.join("Cargo.toml"),
        "# comment\n\n[package]\nname = \"single_pkg\"\nversion = \"0.1.0\"\nedition.workspace = true\n\n[dependencies]\nfoo = \"1\"\n",
    )
    .await
    .unwrap();
    write(single_root.join("build.rs"), "fn main() {}\n")
        .await
        .unwrap();
    write(single_root.join("src/lib.rs"), "pub fn ok() {}\n")
        .await
        .unwrap();
    write(single_root.join("src/sub/nested.rs"), "pub fn n() {}\n")
        .await
        .unwrap();
    write(single_root.join("src/sub/readme.txt"), "skip\n")
        .await
        .unwrap();
    write(single_root.join("src/target/skip.rs"), "fn s(){}\n")
        .await
        .unwrap();
    write(
        single_root.join("sample.json"),
        "{\n  \"k\": \"0123456789abcdef01234567\",\n  \"tail\": 1\n}\n",
    )
    .await
    .unwrap();
    let bad_rs_root: PathBuf = root.join("bad_rs_pkg");
    create_dir_all(bad_rs_root.join("src")).await.unwrap();
    write(
        bad_rs_root.join("Cargo.toml"),
        "[package]\nname = \"bad_rs_pkg\"\nversion = \"0.1.0\"\nedition = \"2024\"\nbuild = false\n",
    )
    .await
    .unwrap();
    write(bad_rs_root.join("src/lib.rs"), "pub fn bad( {\n")
        .await
        .unwrap();
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&bad_rs_root.join("Cargo.toml"), false)
            .await
            .is_err()
    );
    let edge_ed_root: PathBuf = root.join("edge_ed_pkg");
    create_dir_all(edge_ed_root.join("src")).await.unwrap();
    write(
        edge_ed_root.join("Cargo.toml"),
        "[package]\nname = \"edge_ed_pkg\"\nversion = \"0.1.0\"\nedition.workspace = false\n\n[[bin]]\nname = \"b\"\npath = \"src/lib.rs\"\n",
    )
    .await
    .unwrap();
    write(edge_ed_root.join("src/lib.rs"), "pub fn ok() {}\n")
        .await
        .unwrap();
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&edge_ed_root.join("Cargo.toml"), true)
            .await
            .is_ok()
    );
    let bin_only_root: PathBuf = root.join("bin_only_pkg");
    create_dir_all(bin_only_root.join("src")).await.unwrap();
    write(
        bin_only_root.join("Cargo.toml"),
        "[package]\nname = \"bin_only_pkg\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[[bin]]\nname = \"b\"\npath = \"src/lib.rs\"\n",
    )
    .await
    .unwrap();
    write(bin_only_root.join("src/lib.rs"), "pub fn ok() {}\n")
        .await
        .unwrap();
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&bin_only_root.join("Cargo.toml"), true)
            .await
            .is_ok()
    );
    let lib_only_root: PathBuf = root.join("lib_only_pkg");
    create_dir_all(lib_only_root.join("src")).await.unwrap();
    write(
        lib_only_root.join("Cargo.toml"),
        "[package]\nname = \"lib_only_pkg\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lib]\npath = \"src/lib.rs\"\n",
    )
    .await
    .unwrap();
    write(lib_only_root.join("src/lib.rs"), "pub fn ok() {}\n")
        .await
        .unwrap();
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&lib_only_root.join("Cargo.toml"), true)
            .await
            .is_ok()
    );
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&single_root.join("Cargo.toml"), true)
            .await
            .is_ok()
    );
    let glob_root: PathBuf = root.join("glob_ws");
    create_dir_all(glob_root.join("crates/m1/src"))
        .await
        .unwrap();
    write(
        glob_root.join("crates/m1/Cargo.toml"),
        "[package]\nname = \"m1\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .await
    .unwrap();
    write(glob_root.join("crates/m1/src/lib.rs"), "pub fn m() {}\n")
        .await
        .unwrap();
    for pattern in ["crates/*", "crates/m?", "crates/[m]1"] {
        write(
            glob_root.join("Cargo.toml"),
            format!("[workspace]\nmembers = [\"{pattern}\"]\n"),
        )
        .await
        .unwrap();
        assert!(
            WorkspaceFormatter::execute_unified_fmt(&glob_root.join("Cargo.toml"), true)
                .await
                .is_ok()
        );
    }
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[tokio::test]
async fn test_resolve_rustfmt_binary_and_parallel_workspace_discovery() {
    let root: PathBuf = temp_dir().join("crate_cli_resolve_rustfmt_and_par_ws");
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    let fake_home: PathBuf = root.join("home");
    let cargo_bin: PathBuf = fake_home.join(".cargo/bin");
    let tc_bin: PathBuf = fake_home.join(".rustup/toolchains/stable-test/bin");
    let nightly_bin: PathBuf = fake_home.join(".rustup/toolchains/nightly-test/bin");
    let ws_dir: PathBuf = root.join("ws");
    create_dir_all(&cargo_bin).await.unwrap();
    create_dir_all(&tc_bin).await.unwrap();
    create_dir_all(&nightly_bin).await.unwrap();
    create_dir_all(&ws_dir).await.unwrap();
    let proxy: PathBuf = cargo_bin.join("rustfmt");
    let real_stable: PathBuf = tc_bin.join("rustfmt");
    let real_nightly: PathBuf = nightly_bin.join("rustfmt");
    write(&proxy, "").await.unwrap();
    write(&real_stable, "").await.unwrap();
    write(&real_nightly, "").await.unwrap();
    let non_proxy: PathBuf = root.join("custom/rustfmt");
    assert_eq!(
        WorkspaceFormatter::resolve_rustfmt_binary(&non_proxy, &ws_dir, None),
        non_proxy
    );
    assert_eq!(
        WorkspaceFormatter::resolve_rustfmt_binary(Path::new("rustfmt"), &ws_dir, None),
        PathBuf::from("rustfmt")
    );
    assert_eq!(
        WorkspaceFormatter::resolve_rustfmt_binary(&proxy, &ws_dir, None),
        proxy
    );
    let settings: PathBuf = fake_home.join(".rustup/settings.toml");
    write(
        &settings,
        "# header\n\nversion = \"12\"\ndefault_toolchain_extra = \"x\"\ndefault_toolchain = unquoted\ndefault_toolchain = \"\"\ndefault_toolchain = \"stable-test\"\n[overrides]\n",
    )
    .await
    .unwrap();
    assert_eq!(
        WorkspaceFormatter::resolve_rustfmt_binary(&proxy, &ws_dir, None),
        real_stable
    );
    assert_eq!(
        WorkspaceFormatter::resolve_rustfmt_binary(&proxy, &ws_dir, Some("")),
        real_stable
    );
    assert_eq!(
        WorkspaceFormatter::resolve_rustfmt_binary(&proxy, &ws_dir, Some("nightly-test")),
        real_nightly
    );
    assert_eq!(
        WorkspaceFormatter::resolve_rustfmt_binary(&proxy, &ws_dir, Some("missing-tc")),
        proxy
    );
    write(
        &settings,
        "default_toolchain = \"stable-test\"\n[overrides]\n\"/tmp/a\" = \"nightly\"\n",
    )
    .await
    .unwrap();
    assert_eq!(
        WorkspaceFormatter::resolve_rustfmt_binary(&proxy, &ws_dir, None),
        proxy
    );
    write(&settings, "default_toolchain = \"stable-test\"\n")
        .await
        .unwrap();
    let pin_toml: PathBuf = ws_dir.join("rust-toolchain.toml");
    write(&pin_toml, "[toolchain]\nchannel = \"nightly\"\n")
        .await
        .unwrap();
    assert_eq!(
        WorkspaceFormatter::resolve_rustfmt_binary(&proxy, &ws_dir, None),
        proxy
    );
    let _: Result<(), io::Error> = fs::remove_file(&pin_toml).await;
    let pin_legacy: PathBuf = ws_dir.join("rust-toolchain");
    write(&pin_legacy, "nightly\n").await.unwrap();
    assert_eq!(
        WorkspaceFormatter::resolve_rustfmt_binary(&proxy, &ws_dir, None),
        proxy
    );
    let _: Result<(), io::Error> = fs::remove_file(&pin_legacy).await;
    let mut members: Vec<String> = Vec::new();
    for idx in 0..5usize {
        let name: String = format!("m{idx}");
        let m_dir: PathBuf = ws_dir.join(&name);
        create_dir_all(m_dir.join("src")).await.unwrap();
        write(
            m_dir.join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
        )
        .await
        .unwrap();
        write(m_dir.join("src/lib.rs"), format!("pub fn f{idx}() {{}}\n"))
            .await
            .unwrap();
        members.push(format!("\"{name}\""));
    }
    write(
        ws_dir.join("Cargo.toml"),
        format!("[workspace]\nmembers = [{}]\n", members.join(", ")),
    )
    .await
    .unwrap();
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&ws_dir.join("Cargo.toml"), true)
            .await
            .is_ok()
    );
    let no_manifest_dir: PathBuf = root.join("no_manifest");
    create_dir_all(&no_manifest_dir).await.unwrap();
    write(no_manifest_dir.join("README.md"), "# Ok\n")
        .await
        .unwrap();
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&no_manifest_dir, true)
            .await
            .is_ok()
    );
    let derive_ws: PathBuf = root.join("derive_edges_ws");
    create_dir_all(derive_ws.join("src")).await.unwrap();
    write(
        derive_ws.join("Cargo.toml"),
        "[package]\nname = \"derive-edges\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .await
    .unwrap();
    write(
        derive_ws.join("src/lib.rs"),
        "pub mod inner {\n    #[derive(Debug, Clone)]\r\n    pub struct S0;\n}\n// #[derive(B, A)]",
    )
    .await
    .unwrap();
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&derive_ws.join("Cargo.toml"), false)
            .await
            .is_ok()
    );
    let formatted_derive: String = fs::read_to_string(derive_ws.join("src/lib.rs"))
        .await
        .unwrap();
    assert!(formatted_derive.contains("#[derive(Clone, Debug)]"));
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[tokio::test]
async fn test_fast_rust_target_scanner_edges_and_fallbacks() {
    let root: PathBuf = temp_dir().join("crate_cli_fast_rust_target_scanner_edges");
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    let ws: PathBuf = root.join("ws");
    create_dir_all(ws.join("p_direct/src/sub/target"))
        .await
        .unwrap();
    create_dir_all(ws.join("p_custom/src")).await.unwrap();
    create_dir_all(ws.join("p_custom/extra")).await.unwrap();
    create_dir_all(ws.join("p_inline_ed/src")).await.unwrap();
    create_dir_all(ws.join("p_ml/src")).await.unwrap();
    create_dir_all(ws.join("p_no_ed/src")).await.unwrap();
    write(
        ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"p_direct\", \"p_custom\", \"p_inline_ed\", \"p_ml\", \"p_no_ed\"]\n\n[workspace.package]\nedition = \"2024\"\n",
    )
    .await
    .unwrap();
    write(
        ws.join("p_direct/Cargo.toml"),
        "# comment\n\n[package]\nname = \"p_direct\"\nversion = \"0.1.0\"\nedition.workspace = true\n\n[dependencies]\n",
    )
    .await
    .unwrap();
    write(ws.join("p_direct/build.rs"), "fn main() {}\n")
        .await
        .unwrap();
    write(ws.join("p_direct/src/lib.rs"), "pub fn a() {}\n")
        .await
        .unwrap();
    write(ws.join("p_direct/src/sub/mod.rs"), "pub fn b() {}\n")
        .await
        .unwrap();
    write(ws.join("p_direct/src/sub/notes.txt"), "ignore\n")
        .await
        .unwrap();
    write(ws.join("p_direct/src/sub/target/gen.rs"), "pub fn g() {}\n")
        .await
        .unwrap();
    write(
        ws.join("p_custom/Cargo.toml"),
        "[package]\nname = \"p_custom\"\nversion = \"0.1.0\"\nedition = \"2021\"\nbuild = \"custom_build.rs\"\n\n[lib]\npath_note = \"ok\"\npath = \"extra/lib_custom.rs\"\n\n[[bin]]\nname = \"b\"\npath = \"extra/bin_custom.rs\"\n\n[[test]]\nname = \"t\"\npath = \"extra/test_custom.rs\"\n\n[[bench]]\nname = \"bn\"\npath = \"extra/bench_custom.rs\"\n\n[[example]]\nname = \"ex\"\npath = \"extra/ex_custom.rs\"\n",
    )
    .await
    .unwrap();
    write(ws.join("p_custom/custom_build.rs"), "fn main() {}\n")
        .await
        .unwrap();
    write(ws.join("p_custom/extra/lib_custom.rs"), "pub fn l() {}\n")
        .await
        .unwrap();
    write(ws.join("p_custom/extra/bin_custom.rs"), "fn main() {}\n")
        .await
        .unwrap();
    write(ws.join("p_custom/extra/test_custom.rs"), "fn t() {}\n")
        .await
        .unwrap();
    write(ws.join("p_custom/extra/bench_custom.rs"), "fn bn() {}\n")
        .await
        .unwrap();
    write(ws.join("p_custom/extra/ex_custom.rs"), "fn main() {}\n")
        .await
        .unwrap();
    write(
        ws.join("p_inline_ed/Cargo.toml"),
        "[package]\nname = \"p_inline_ed\"\nversion = \"0.1.0\"\nbuild-info = \"x\"\nedition.custom = true\n",
    )
    .await
    .unwrap();
    write(ws.join("p_inline_ed/src/lib.rs"), "pub fn c() {}\n")
        .await
        .unwrap();
    write(
        ws.join("p_ml/Cargo.toml"),
        "[package]\nname = \"p_ml\"\nversion = \"0.1.0\"\ndescription = \"\"\"\nmulti\nline\n\"\"\"\nedition = \"2021\"\nbuild = \"ml_build.rs\"\n\n[lib]\npath = \"src/lib.rs\"\n\n[[bin]]\nname = \"ml_bin\"\npath = \"src/main.rs\"\n\n[[bin]]\nname = \"ml_no_path\"\n",
    )
    .await
    .unwrap();
    write(ws.join("p_ml/ml_build.rs"), "fn main() {}\n")
        .await
        .unwrap();
    write(ws.join("p_ml/src/lib.rs"), "pub fn d() {}\n")
        .await
        .unwrap();
    write(ws.join("p_ml/src/main.rs"), "fn main() {}\n")
        .await
        .unwrap();
    write(
        ws.join("p_no_ed/Cargo.toml"),
        "[package]\nname = \"p_no_ed\"\nversion = \"0.1.0\"\n\n[lib]\npath = \"src/lib.rs\"\n",
    )
    .await
    .unwrap();
    write(ws.join("p_no_ed/src/lib.rs"), "pub fn e() {}\n")
        .await
        .unwrap();
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&ws.join("Cargo.toml"), true)
            .await
            .is_ok()
    );
    let ml_root: PathBuf = root.join("ml_root");
    create_dir_all(ml_root.join("m1/src")).await.unwrap();
    create_dir_all(ml_root.join("m2")).await.unwrap();
    write(
        ml_root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"m1\", \"m2\"]\n\n[workspace.package]\ndescription = \"\"\"\nroot\nmulti\n\"\"\"\nedition = \"2024\"\n",
    )
    .await
    .unwrap();
    write(
        ml_root.join("m1/Cargo.toml"),
        "[package]\nname = \"m1\"\nversion = \"0.1.0\"\nedition.workspace = true\n",
    )
    .await
    .unwrap();
    write(ml_root.join("m1/src/lib.rs"), "pub fn r() {}\n")
        .await
        .unwrap();
    write(
        ml_root.join("m2/Cargo.toml"),
        "[package]\nname = \"m2\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lib]\npath = \"lib.rs\"\n",
    )
    .await
    .unwrap();
    write(ml_root.join("m2/lib.rs"), "pub fn m2() {}\n")
        .await
        .unwrap();
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&ml_root.join("Cargo.toml"), false)
            .await
            .is_ok()
    );
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&ml_root.join("Cargo.toml"), true)
            .await
            .is_ok()
    );
    for glob_pat in ["m*", "m?", "[m]1"] {
        write(
            ml_root.join("Cargo.toml"),
            format!(
                "[workspace]\nmembers = [\"{glob_pat}\"]\n\n[workspace.package]\ndescription = \"\"\"\nroot\nmulti\n\"\"\"\nedition = \"2024\"\n"
            ),
        )
        .await
        .unwrap();
        assert!(
            WorkspaceFormatter::execute_unified_fmt(&ml_root.join("Cargo.toml"), true)
                .await
                .is_ok()
        );
    }
    let ml_pkg_root: PathBuf = root.join("ml_pkg_root");
    create_dir_all(ml_pkg_root.join("src")).await.unwrap();
    write(
        ml_pkg_root.join("Cargo.toml"),
        "[package]\nname = \"ml_pkg_root\"\nversion = \"0.1.0\"\nedition = \"2024\"\ndescription = \"\"\"\npkg\nmulti\n\"\"\"\n",
    )
    .await
    .unwrap();
    write(ml_pkg_root.join("src/lib.rs"), "pub fn p() {}\n")
        .await
        .unwrap();
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&ml_pkg_root.join("Cargo.toml"), false)
            .await
            .is_ok()
    );
    assert!(
        WorkspaceFormatter::execute_unified_fmt(&ml_pkg_root.join("Cargo.toml"), true)
            .await
            .is_ok()
    );
    let ml_no_mem: PathBuf = root.join("ml_no_mem");
    create_dir_all(&ml_no_mem).await.unwrap();
    write(
        ml_no_mem.join("Cargo.toml"),
        "[workspace]\nresolver = \"2\"\n\n[workspace.package]\ndescription = \"\"\"\nno\nmem\n\"\"\"\n",
    )
    .await
    .unwrap();
    let _: Result<UnifiedFmtReport, io::Error> =
        WorkspaceFormatter::execute_unified_fmt(&ml_no_mem.join("Cargo.toml"), false).await;
    let ml_broken: PathBuf = root.join("ml_broken");
    create_dir_all(&ml_broken).await.unwrap();
    write(ml_broken.join("Cargo.toml"), "[broken\ndesc = \"\"\"\n")
        .await
        .unwrap();
    let _: Result<UnifiedFmtReport, io::Error> =
        WorkspaceFormatter::execute_unified_fmt(&ml_broken.join("Cargo.toml"), false).await;
    let no_pkg_ws: PathBuf = root.join("no_pkg_ws");
    create_dir_all(no_pkg_ws.join("m/src")).await.unwrap();
    write(
        no_pkg_ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"m\"]\n",
    )
    .await
    .unwrap();
    write(no_pkg_ws.join("m/Cargo.toml"), "[dependencies]\n")
        .await
        .unwrap();
    let _: Result<UnifiedFmtReport, io::Error> =
        WorkspaceFormatter::execute_unified_fmt(&no_pkg_ws.join("Cargo.toml"), true).await;
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[test]
fn test_round64_toml_and_yaml_comment_fast_path_parity_and_bench() {
    let mut tidy_opts: tidy::Options = tidy::Options::default();
    let shared: Shared = Shared {
        width: Some(80),
        indent: Some(2),
        tabs: Some(false),
        eol: Some(Eol::Lf),
        whitespace: Some(Whitespace::Auto),
        single_quote: Some(true),
        trailing_comma: Some(true),
        bracket_spacing: Some(true),
        bracket_same_line: Some(false),
        single_attribute_per_line: Some(false),
        format_embedded: Some(true),
        ..Shared::default()
    };
    tidy_opts.share(&shared);
    tidy_opts.yaml.wrap = Wrap::Preserve;
    tidy_opts.toml.column_width = 80;
    tidy_opts.toml.tab_width = 4;
    tidy_opts.toml.tabs = false;
    tidy_opts.toml.eol = Eol::Lf;
    tidy_opts.toml.align_entries = false;
    tidy_opts.toml.align_comments = true;
    tidy_opts.toml.align_single_comments = true;
    tidy_opts.toml.array_trailing_comma = true;
    tidy_opts.toml.array_auto_expand = true;
    tidy_opts.toml.array_auto_collapse = true;
    tidy_opts.toml.inline_table_expand = true;
    tidy_opts.toml.compact_arrays = true;
    tidy_opts.toml.compact_inline_tables = false;
    tidy_opts.toml.compact_entries = false;
    tidy_opts.toml.indent_tables = false;
    tidy_opts.toml.indent_entries = false;
    tidy_opts.toml.trailing_newline = true;
    tidy_opts.toml.reorder_keys = false;
    tidy_opts.toml.reorder_arrays = false;
    tidy_opts.toml.reorder_inline_tables = false;
    tidy_opts.toml.allowed_blank_lines = 2;

    let toml_cases: [&str; 10] = [
        "# Workspace package manifest\n[package]\nname = \"demo\"\nversion = \"1.0.0\"\n# Hash inside string\nurl = \"https:a#b\"\n",
        "   # Trimmed header comment   \n#\n\n[dependencies]\n# Core dependency\nfoo = { version = \"1.0\", default-features = false }\n",
        "# Only a comment\n",
        "# Comment with control byte\x01\nk = 1\n",
        "# Inline comment triggers fallback\nk = 1 # inline\n",
        "[pkg] # header inline comment\nk = 1\n",
        "# Very long comment exceeding eighty columns triggers the conservative fallback path safely\nk = 1\n",
        "a = 1\n\n# trailing comment\n\n",
        "key_with_long_name_and_single_quote = 'ok'\n",
        "key_with_long_name_and_backslash = \"a\\nb\"\n",
    ];
    for case in toml_cases {
        let actual: String = TomlFormatter::format_toml(case);
        let expected: String = tidy::toml::format(case, &tidy_opts.toml)
            .unwrap_or_else(|_: tidy::Error| case.to_owned());
        assert_eq!(actual, expected, "TOML parity mismatch for: {case:?}");
    }

    let yaml_cases: [&str; 12] = [
        "# Top-level CI configuration\nname: build\n\n# Runtime settings\nenv:\n  rust_log: info\n  # Nested sibling comment\n  mode: \"prod#1\"\n",
        "# Only a comment\n",
        "root:\n  # Comment right after pending parent falls back\n  a: 1\n",
        "root:\n  a: 1\n# Outdented comment falls back\n  b: 2\n",
        "seq:\n- a\n# Comment inside zero-indent sequence falls back\n- b\n",
        "# Control byte\x01 in comment falls back\na: 1\n",
        "a: 1 # inline comment falls back\n",
        "a: plain#hash\n",
        "long_ascii_yaml_key_clean: value_without_forbidden_bytes\n",
        "long_ascii_yaml_key_dollar: value_with_$dollar\n",
        "long_ascii_yaml_key_brace: value_with_{brace}\n",
        "long_ascii_yaml_key_qmark: value_with_?qmark\n",
    ];
    for case in yaml_cases {
        let actual: String = YamlFormatter::format_yaml(case);
        let expected: String = tidy::yaml::format(case, &tidy_opts.yaml)
            .unwrap_or_else(|_: tidy::Error| case.to_owned());
        assert_eq!(actual, expected, "YAML parity mismatch for: {case:?}");
    }

    let mut big_toml: String = String::from(
        "# Generated Cargo manifest\n[package]\nname = \"bench-crate\"\nversion = \"1.2.3\"\nedition = \"2024\"\n\n[dependencies]\n",
    );
    for idx in 0..40usize {
        big_toml.push_str(&format!(
            "# Dependency group {idx}\ndep_{idx} = {{ version = \"1.{idx}.0\", features = [\"fast\", \"simd\"] }}\n"
        ));
    }
    let mut big_yaml: String = String::from(
        "# CI pipeline config\nname: workspace-ci\n\nenv:\n  cargo_term_color: always\n  # Global flags\n  rust_backtrace: \"1\"\n\nsettings:\n  enabled: true\n",
    );
    for idx in 0..40usize {
        big_yaml.push_str(&format!(
            "  # Worker setting {idx}\n  worker_{idx}: \"enabled-{idx}\"\n"
        ));
    }
    assert_eq!(
        TomlFormatter::format_toml(&big_toml),
        tidy::toml::format(&big_toml, &tidy_opts.toml).unwrap()
    );
    assert_eq!(
        YamlFormatter::format_yaml(&big_yaml),
        tidy::yaml::format(&big_yaml, &tidy_opts.yaml).unwrap()
    );
    let rounds: usize = 200;
    let t0: Instant = Instant::now();
    let mut acc: usize = 0;
    for _ in 0..rounds {
        acc += TomlFormatter::format_toml(black_box(&big_toml)).len();
    }
    let toml_us: f64 = t0.elapsed().as_nanos() as f64 / (rounds as f64 * 1_000.0);
    let t1: Instant = Instant::now();
    for _ in 0..rounds {
        acc += tidy::toml::format(black_box(&big_toml), &tidy_opts.toml)
            .unwrap()
            .len();
    }
    let tidy_toml_us: f64 = t1.elapsed().as_nanos() as f64 / (rounds as f64 * 1_000.0);
    let t2: Instant = Instant::now();
    for _ in 0..rounds {
        acc += YamlFormatter::format_yaml(black_box(&big_yaml)).len();
    }
    let yaml_us: f64 = t2.elapsed().as_nanos() as f64 / (rounds as f64 * 1_000.0);
    let t3: Instant = Instant::now();
    for _ in 0..rounds {
        acc += tidy::yaml::format(black_box(&big_yaml), &tidy_opts.yaml)
            .unwrap()
            .len();
    }
    let tidy_yaml_us: f64 = t3.elapsed().as_nanos() as f64 / (rounds as f64 * 1_000.0);
    black_box(acc);
    println!(
        "[bench crate-cli] toml_commented={toml_us:.2}us (tidy={tidy_toml_us:.2}us) yaml_commented={yaml_us:.2}us (tidy={tidy_yaml_us:.2}us)"
    );
}

#[test]
fn test_round76_toml_canonical_validator_and_yaml_clean_run_coverage() {
    let long_toml_hdr: String = format!("[{}]\n", "t".repeat(82));
    let toml_cases: [&str; 34] = [
        "# header\n[pkg]\nname = \"demo\"\nzero = 0\nneg = -42\npos = 123\nok = true\nno = false\nempty = []\narr = [\"a\", \"b\"]\nnums = [1, 2]\ntbl = { a = 1, b = \"x\", c = [1, 2] }\n\n",
        "[pkg]\na = 1\n  \nb = 2\n\n\n\nc = 3\n",
        "a=1\n  \nb = 2\n",
        "a = 1\n   ",
        "  # indented comment\n  [pkg]  \na = 1",
        "a = 1\n# trailing comment no lf",
        "a = 1\n[trailing_header_no_lf]",
        long_toml_hdr.as_str(),
        "a = \"\"\"multi\"\"\"\n",
        "a = \"unterminated\n",
        "a = true1\nb = tx\nc = false1\nd = fx\n",
        "a = -\nb = -0\nc = 01\nd = 0_1\ne = -x\n",
        "a = 1a\nb = 1_0\nc = 1.5\nd = 1-2\ne = 1:2\nf = 1+2\n",
        "a = @\n",
        "a = [1,2]\n",
        "a = [1,\n",
        "a = [1\n",
        "a = [1 x]\n",
        "a = [bad]\n",
        "a = {a = 1}\n",
        "a = { a = 1}\n",
        "a = { a=1 }\n",
        "a = { a =1 }\n",
        "a = { abc\n",
        "a = { a = 1,b = 2 }\n",
        "a = { a = 1, }\n",
        "a = { a = 1\n",
        "a = { a = { b = 1 } }\n",
        "a = { a = bad }\n",
        "a = { = 1 }\nb = { a = 1 x }\n",
        "a = 1 extra\n",
        "key=123\n",
        "key  = 1\n",
        "key =123\nd = 1\n\n\n",
    ];
    for sample in toml_cases {
        let formatted: String = TomlFormatter::format_toml(sample);
        let idempotent: String = TomlFormatter::format_toml(&formatted);
        assert_eq!(formatted, idempotent);
    }
    let long_val: String = "x".repeat(84);
    let long_key: String = format!("{}:", "k".repeat(82));
    let long_quoted: String = format!("q: \"{}\"\n", "v".repeat(82));
    let long_plain: String = format!("p: {long_val}\n");
    let yaml_cases: [&str; 16] = [
        "a: 1\n  \nb: 2\n",
        "q: \"a\"\n  \nb: 2\n",
        "a: 1\n   ",
        "a: 1\n# trailing comment",
        "q: \"a\"\n# trailing comment",
        "a: 1\nb: plain_no_lf",
        "q: \"a\"\nb: plain_no_lf",
        "a:1\n",
        "a:  1\n",
        "parent:",
        "a: 1\nq: \"hello\"\nb: 2\n",
        "q: \"a\\\"b\"\n",
        long_key.as_str(),
        long_quoted.as_str(),
        long_plain.as_str(),
        "a: 1\n\n",
    ];
    for sample in yaml_cases {
        let formatted: String = YamlFormatter::format_yaml(sample);
        let idempotent: String = YamlFormatter::format_yaml(&formatted);
        assert_eq!(formatted, idempotent);
    }
}

#[test]
fn test_round78_json_and_markdown_fast_path_coverage() {
    let deep_arr: String = format!("{}{}{}\n", "[".repeat(13), "1", "]".repeat(13));
    let deep_obj: String = format!("{}{}{}\n", "{\"a\":".repeat(13), "1", "}".repeat(13));
    let long_inline_obj: String = format!("{{ \"k\": \"{}\" }}\n", "a".repeat(76));
    let long_inline_arr: String = format!("[\"{}\", \"{}\"]\n", "a".repeat(40), "b".repeat(40));
    let json_cases: [&str; 46] = [
        "{}\n",
        "[]\n",
        "\"scalar\"\n",
        "-42\n",
        "true\n",
        "false\n",
        "null\n",
        "{ \"a\": 1, \"b\": \"x\" }\n",
        "[1, 2, 3]\n",
        "[{ \"a\": 1 }, { \"b\": 2 }]\n",
        "{\n  \"a\": 1,\n  \"b\": [1, 2, 3],\n  \"c\": { \"x\": true },\n  \"d\": []\n}\n",
        "[\n  { \"a\": 1, \"b\": 2 },\n  { \"c\": 3, \"d\": 4 }\n]\n",
        "[\n  [1, 2],\n  [3, 4]\n]\n",
        "[\n  [\n    \"alpha\",\n    \"beta\"\n  ]\n]\n",
        "{\n  \"nested\": [\n    { \"a\": 1, \"b\": 2 },\n    { \"c\": 3, \"d\": 4 }\n  ]\n}\n",
        deep_arr.as_str(),
        deep_obj.as_str(),
        long_inline_obj.as_str(),
        long_inline_arr.as_str(),
        "{\n  \"a\":1\n}\n",
        "{\n \"a\": 1\n}\n",
        "{\n  \"a\": 1,\r\n  \"b\": 2\n}\n",
        "{ \"a\":1 }\n",
        "{ \"a\": {\n  \"b\": 1\n} }\n",
        "{ \"a\": 1 ]\n",
        "{\"a\":1}\n",
        "{\n  \"a\": 1\n]\n",
        "{\n  \"a\": 1\n  \"b\": 2\n}\n",
        "[\n  1,\n  2\n]\n",
        "[\n  \"a\"\n]\n",
        "[\n  \"a\",\n  \"b\"\n}\n",
        "[\n  \"a\"\n  \"b\"\n]\n",
        "[\n \"a\"\n]\n",
        "[{\n  \"a\": 1\n}]\n",
        "[1, 2 }\n",
        "[{ \"a\": 1, \"b\": 2 }, { \"c\": 3, \"d\": 4 }]\n",
        "[[1, 2], [3, 4]]\n",
        "{\n  \"x\": {\n    \"a\": 1\n  }\n}\n",
        "{\n  \"a\": 1\n} \n",
        "{\n",
        "[\n",
        "{\n  \"a\": [\n    \"x\",\n    \"y\"\n  ]\n}\n",
        "{\n  \"a\": {\n    \"b\": 1\n  },\n  \"c\": \"d\"\n}\n",
        "{\n  \"a\": {\n    \"b\": 1\n }\n}\n",
        "{\n  \"a\": [\n    \"x\"\n ]\n}\n",
        "[1,2]\n",
    ];
    for sample in json_cases {
        let res: Result<String, io::Error> = JsonFormatter::format_json(sample);
        if let Ok(formatted) = res {
            let idempotent: String = JsonFormatter::format_json(&formatted).unwrap();
            assert_eq!(formatted, idempotent);
        }
        let res_str: Result<String, io::Error> = JsonFormatter::format_json_stringify(sample);
        if let Ok(formatted) = res_str {
            let idempotent: String = JsonFormatter::format_json_stringify(&formatted).unwrap();
            assert_eq!(formatted, idempotent);
        }
    }
    let md_cases: [&str; 23] = [
        "# Title\n\nPlain paragraph line.\n\n- item one\n- item two\n\n1. step one\n2. step two\n\n```json\n{\n  \"a\": 1\n}\n```\n\nAnother paragraph.\n",
        "# Title\n\n\nPlain paragraph.\n\n",
        "  Plain padded paragraph  \r\n\r\n# Heading\r\n\r\n* star item\r\n\r\n1. first\r\n",
        "First line\nSecond line\n",
        "Paragraph\n# Heading\n",
        "Paragraph\n```json\n{\"a\":1}\n```\n",
        "Paragraph\n| a | b |\n| - | - |\n| 1 | 2 |\n",
        "Paragraph\n- item\n",
        "Paragraph\n1. item\n",
        "# Title\n\n```sh\necho ok\r\n```\n",
        "# Title\n\n```json\n{\"a\":1}\n```\n",
        "# Title\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\nFinal paragraph",
        "Simple paragraph without trailing newline",
        "\n\n# Leading Blank\n\n- a\n- b\n\n1. one\n2. two\n\n```sh\necho hi\n```\n\n",
        "# Title\n   \n# Next  \n\n- item  \n\n1. first  \n\nParagraph  \n",
        "# Title\n\n```sh  \necho hi\n```",
        "# Title\n\n```sh\necho hi\n```\r\n",
        "# Title\r\n\r\n- item\n\n1. one\n",
        "# Title\n\n- a\n1. b\n",
        "```sh\r\necho hi\n```\n",
        "# Title\n\n```sh  \necho hi\n```\n",
        "- item",
        "1. item",
    ];
    for sample in md_cases {
        let formatted: String = MarkdownFormatter::format_markdown(sample);
        let idempotent: String = MarkdownFormatter::format_markdown(&formatted);
        assert_eq!(formatted, idempotent);
    }
}

#[tokio::test]
async fn test_round83_cow_fast_paths_and_yaml_seq_coverage() {
    let root: PathBuf = temp_dir().join(format!("crate_cli_r83_cov_{}", process::id()));
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    create_dir_all(&root).await.unwrap();
    write(root.join("canon.md"), "# Title\n\nParagraph.\n")
        .await
        .unwrap();
    write(root.join("fallback.md"), "> Blockquote line\n")
        .await
        .unwrap();
    write(
        root.join("canon.yaml"),
        "items:\n  - name: alpha\n  - beta\n",
    )
    .await
    .unwrap();
    write(root.join("fallback.yaml"), "note: |\n  block text\n")
        .await
        .unwrap();
    write(root.join(".prettierrc"), "semi: true\n")
        .await
        .unwrap();
    write(root.join("canon.json"), "{\n  \"a\": 1\n}\n")
        .await
        .unwrap();
    write(root.join("fallback.json"), "{\"a\":\"hello\\nworld\"}\n")
        .await
        .unwrap();
    write(root.join("package.json"), "{\n  \"name\": \"demo\"\n}\n")
        .await
        .unwrap();
    let sub: PathBuf = root.join("sub");
    create_dir_all(&sub).await.unwrap();
    write(
        sub.join("package.json"),
        "{\"name\":\"demo\\napp\",\"version\":\"1.0.0\"}\n",
    )
    .await
    .unwrap();
    write(root.join("canon.toml"), "a = 1\n").await.unwrap();
    write(root.join("fallback.toml"), "a = '''multi\nline'''\n")
        .await
        .unwrap();
    write(root.join("script.js"), "const x = 1;\n")
        .await
        .unwrap();
    WorkspaceFormatter::format_workspace_text_files(&root, false).unwrap();
    WorkspaceFormatter::format_workspace_text_files(&root, true).unwrap();
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    let mut deep_yaml: String = String::new();
    for lvl in 0..16_usize {
        for _ in 0..lvl {
            deep_yaml.push_str("  ");
        }
        deep_yaml.push_str(&format!("k{lvl}:\n"));
    }
    for _ in 0..16_usize {
        deep_yaml.push_str("  ");
    }
    deep_yaml.push_str("- leaf\n");
    let yaml_samples: Vec<&str> = vec![
        &deep_yaml,
        "items:\n  -  extra_space\n",
        "items:\n  - name: \"quoted\"\n",
        "items:\n  - alpha\n  - 42\n",
        "items:\n  - alpha",
        "items:\n  - a: \"x\"\n  - alpha",
        "a: \"x\"\nitems:\n  - alpha",
        "items:\n  - \"quoted\"\n  - [1, 2]\n",
        "\na: 1\n",
        "a: 1\n\n",
        "a: 1\n\n\n",
    ];
    for sample in yaml_samples {
        let formatted: String = YamlFormatter::format_yaml(sample);
        assert_eq!(YamlFormatter::format_yaml(&formatted), formatted);
    }
    let toml_samples: [&str; 6] = [
        "# comment without lf",
        "a=1\n# later comment without lf",
        "a = 1\n# clean then no lf",
        "\na = 1\n",
        "a = 1\n\n",
        "a = 1\n\n\n",
    ];
    for sample in toml_samples {
        let formatted: String = TomlFormatter::format_toml(sample);
        assert_eq!(TomlFormatter::format_toml(&formatted), formatted);
    }
    let md_samples: [&str; 3] = ["\n# Title\n", "# Title\n\n", "# Title\n\n\n"];
    for sample in md_samples {
        let formatted: String = MarkdownFormatter::format_markdown(sample);
        assert_eq!(MarkdownFormatter::format_markdown(&formatted), formatted);
    }
}

#[tokio::test]
async fn test_round88_plain_text_simd_and_derive_overflow_coverage() {
    assert_eq!(TextFormatter::format_plain_text("\n\n", false), "");
    assert_eq!(
        TextFormatter::format_plain_text("alpha\n\nbeta\n", false),
        "alpha\n\nbeta\n"
    );
    assert_eq!(
        TextFormatter::format_plain_text("alpha\n\n\n", false),
        "alpha\n"
    );
    assert_eq!(
        TextFormatter::format_plain_text("alpha\r\nbeta\n", false),
        "alpha\nbeta\n"
    );
    assert_eq!(
        TextFormatter::format_plain_text("trailing_space \n", false),
        "trailing_space\n"
    );
    assert_eq!(
        TextFormatter::format_plain_text("trailing_tab\t\n", false),
        "trailing_tab\n"
    );
    assert_eq!(
        TextFormatter::format_plain_text("\tlead_tab\n", false),
        "  lead_tab\n"
    );
    assert_eq!(
        TextFormatter::format_plain_text("\tlead_tab\n", true),
        "\tlead_tab\n"
    );
    let short_in_32b: String = format!("short\n{}", "a".repeat(32));
    assert_eq!(
        TextFormatter::format_plain_text(&short_in_32b, false),
        format!("{short_in_32b}\n")
    );
    let long_2nd_half: String = format!("{}\n{}", "a".repeat(20), "b".repeat(40));
    assert_eq!(
        TextFormatter::format_plain_text(&long_2nd_half, false),
        format!("{long_2nd_half}\n")
    );
    let long_16b_tail: String = format!("{}\n", "c".repeat(42));
    assert_eq!(
        TextFormatter::format_plain_text(&long_16b_tail, false),
        long_16b_tail
    );
    let match_in_16b: String = format!("{}\n{}", "w".repeat(10), "z".repeat(8));
    assert_eq!(
        TextFormatter::format_plain_text(&match_in_16b, false),
        format!("{match_in_16b}\n")
    );
    let no_lf_25: String = "x".repeat(25);
    assert_eq!(
        TextFormatter::format_plain_text(&no_lf_25, false),
        format!("{no_lf_25}\n")
    );
    let long_cr: String = format!(
        "{}\r\n{}\r{}",
        "d".repeat(20),
        "e".repeat(40),
        "f".repeat(5)
    );
    assert_eq!(
        TextFormatter::normalize_line_endings(&long_cr),
        format!("{}\n{}\n{}", "d".repeat(20), "e".repeat(40), "f".repeat(5))
    );
    let root: PathBuf = temp_dir().join(format!("crate_cli_r88_derive_{}", process::id()));
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    create_dir_all(root.join("src")).await.unwrap();
    write(
        root.join("Cargo.toml"),
        "[package]\nname = \"derive-overflow\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .await
    .unwrap();
    let rs_src: &str = concat!(
        "#[cfg(feature = \"nonexistent\")]\n",
        "#[derive(A01, A02, A03, A04, A05, A06, A07, A08, A09, A10, A11, A12, A13, A14, A15, A16, A17, A18)]\n",
        "pub struct SortedBig;\n",
        "#[cfg(feature = \"nonexistent\")]\n",
        "#[derive(Z18, Z17, Z16, Z15, Z14, Z13, Z12, Z11, Z10, Z09, Z08, Z07, Z06, Z05, Z04, Z03, Z02, Z01)]\n",
        "pub struct UnsortedBig;\n",
    );
    write(root.join("src/lib.rs"), rs_src).await.unwrap();
    let _: UnifiedFmtReport =
        WorkspaceFormatter::execute_unified_fmt(&root.join("Cargo.toml"), false)
            .await
            .unwrap();
    let after: String = read_to_string(root.join("src/lib.rs")).await.unwrap();
    assert!(after.contains("Z01, Z02, Z03"));
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[test]
fn test_round92_json_large_arena_spaces_and_toml_quote_coverage() {
    let mut large_obj: String = String::from("{");
    for i in 0..1030usize {
        if i > 0 {
            large_obj.push(',');
        }
        large_obj.push_str(&format!("\"k{i}\":{i}"));
    }
    large_obj.push('}');
    let formatted_obj: String = JsonFormatter::format_json(&large_obj).unwrap();
    assert!(formatted_obj.contains("\"k1029\": 1029"));
    let mut large_arr: String = String::from("[");
    for i in 0..1030usize {
        if i > 0 {
            large_arr.push(',');
        }
        large_arr.push_str(&format!("\"v{i}\""));
    }
    large_arr.push(']');
    let formatted_arr: String = JsonFormatter::format_json(&large_arr).unwrap();
    assert!(formatted_arr.contains("\"v1029\""));
    let mut nested_overflow_obj: String = String::from("{\"a\":{");
    for i in 0..520usize {
        if i > 0 {
            nested_overflow_obj.push(',');
        }
        nested_overflow_obj.push_str(&format!("\"x{i}\":1"));
    }
    nested_overflow_obj.push_str("},\"b\":{");
    for i in 0..520usize {
        if i > 0 {
            nested_overflow_obj.push(',');
        }
        nested_overflow_obj.push_str(&format!("\"y{i}\":2"));
    }
    nested_overflow_obj.push_str("}}");
    let formatted_nested_obj: String = JsonFormatter::format_json(&nested_overflow_obj).unwrap();
    assert!(formatted_nested_obj.contains("\"y519\": 2"));
    let mut nested_overflow_arr: String = String::from("[[");
    for i in 0..520usize {
        if i > 0 {
            nested_overflow_arr.push(',');
        }
        nested_overflow_arr.push_str(&format!("\"p{i}\""));
    }
    nested_overflow_arr.push_str("],[");
    for i in 0..520usize {
        if i > 0 {
            nested_overflow_arr.push(',');
        }
        nested_overflow_arr.push_str(&format!("\"q{i}\""));
    }
    nested_overflow_arr.push_str("]]");
    let formatted_nested_arr: String = JsonFormatter::format_json(&nested_overflow_arr).unwrap();
    assert!(formatted_nested_arr.contains("\"q519\""));
    let deep_canon: &str = "{\n  \"a\": {\n    \"b\": {\n      \"c\": {\n        \"d\": {\n          \"e\": \"1234567890123456789012345678901234567890123456789012345678901234567890\"\n        }\n      }\n    }\n  }\n}\n";
    assert_eq!(JsonFormatter::format_json(deep_canon).unwrap(), deep_canon);
    let bad_indent_8: &str =
        "{\n  \"a\": {\n    \"b\": {\n      \"c\": {\n      \t\"d\": 1\n      }\n    }\n  }\n}\n";
    assert!(JsonFormatter::format_json(bad_indent_8).is_ok());
    let bad_indent_2: &str = "{\n \t\"a\": 1\n}\n";
    assert!(JsonFormatter::format_json(bad_indent_2).is_ok());
    let truncated_spaces: &str = "{\n  \"a\": {\n    \"b\": {\n      \"c\": {\n    ";
    assert!(JsonFormatter::format_json(truncated_spaces).is_err());
    assert!(JsonFormatter::format_json("{ \"a\"\n").is_err());
    let mut exact_obj: String = String::from("{");
    for i in 0..1024usize {
        if i > 0 {
            exact_obj.push(',');
        }
        exact_obj.push_str(&format!("\"e{i}\":{i}"));
    }
    exact_obj.push('}');
    assert!(
        JsonFormatter::format_json(&exact_obj)
            .unwrap()
            .contains("\"e1023\": 1023")
    );
    let mut exact_arr: String = String::from("[");
    for i in 0..1024usize {
        if i > 0 {
            exact_arr.push(',');
        }
        exact_arr.push_str(&format!("{i}"));
    }
    exact_arr.push(']');
    assert!(
        JsonFormatter::format_json(&exact_arr)
            .unwrap()
            .contains("1023")
    );
    let bad_toml_unclosed: &str = "key = \"unclosed\n";
    let _: String = TomlFormatter::format_toml(bad_toml_unclosed);
}

#[tokio::test]
async fn test_round94_jsonc_fast_path_and_string_simd_coverage() {
    let canon_jsonc: &str = concat!(
        "{\n",
        "  \"a\": 1,\n",
        "  \"nested\": {\n",
        "    \"k\": \"v\",\n",
        "  },\n",
        "  \"items\": [\n",
        "    \"alpha_item_0123456789\",\n",
        "    \"beta_item_0123456789_0123456789_0123456789\",\n",
        "    \"gamma_item_0123456789\",\n",
        "  ],\n",
        "  \"inlineObj\": { \"x\": 1, \"y\": 2 },\n",
        "  \"inlineArr\": [1, 2, 3],\n",
        "  \"emptyObj\": {},\n",
        "  \"emptyArr\": [],\n",
        "}\n",
    );
    assert_eq!(JsonFormatter::format_jsonc(canon_jsonc), canon_jsonc);
    let dirty_jsonc_trailing: &str = "{\"a\":1,\"b\":[1,2,],\"c\":{\"k\":\"v\",},}";
    let formatted_dirty: String = JsonFormatter::format_jsonc(dirty_jsonc_trailing);
    assert_eq!(
        JsonFormatter::format_jsonc(&formatted_dirty),
        formatted_dirty
    );
    let missing_trailing_obj: &str = "{\n  \"a\": 1,\n  \"b\": 2\n}\n";
    assert_eq!(
        JsonFormatter::format_jsonc(missing_trailing_obj),
        "{\n  \"a\": 1,\n  \"b\": 2,\n}\n"
    );
    let missing_trailing_arr: &str = "[\n  \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\",\n  \"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\",\n  \"cccccccccccccccccccccccccccccc\"\n]\n";
    assert_eq!(
        JsonFormatter::format_jsonc(missing_trailing_arr),
        "[\n  \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\",\n  \"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\",\n  \"cccccccccccccccccccccccccccccc\",\n]\n"
    );
    let bad_wrap_obj: &str = "{\n  \"a\": {\n    \"x\": 1,\n  },\n  \"b\": [\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"],\n}\n";
    let fixed_wrap_obj: String = JsonFormatter::format_jsonc(bad_wrap_obj);
    assert_eq!(JsonFormatter::format_jsonc(&fixed_wrap_obj), fixed_wrap_obj);
    let bad_wrap_arr: &str = "[\n  [\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"],\n  \"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\",\n]\n";
    let fixed_wrap_arr: String = JsonFormatter::format_jsonc(bad_wrap_arr);
    assert_eq!(JsonFormatter::format_jsonc(&fixed_wrap_arr), fixed_wrap_arr);
    let numbers_jsonc: &str =
        "[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,]";
    let formatted_nums: String = JsonFormatter::format_jsonc(numbers_jsonc);
    assert!(formatted_nums.ends_with(",\n]\n"));
    assert_eq!(JsonFormatter::format_jsonc(&formatted_nums), formatted_nums);
    assert_eq!(JsonFormatter::format_jsonc("{\"a\":1,"), "{\"a\":1,");
    assert_eq!(JsonFormatter::format_jsonc("[1,"), "[1,");
    assert_eq!(
        JsonFormatter::format_json("{\"a\":1,}").unwrap(),
        "{ \"a\": 1 }\n"
    );
    assert_eq!(JsonFormatter::format_json("[1,]").unwrap(), "[1]\n");
    let long_esc_json: &str = "{\"k\":\"0123456789abcdef0123456789abcdef\\\"tail\",\"m\":\"0123456789abcdef0123456789abcdef0123456789abcdef\\\\end\"}";
    let long_esc_out: String = JsonFormatter::format_json(long_esc_json).unwrap();
    assert!(long_esc_out.contains("\\\"tail"));
    assert!(long_esc_out.contains("\\\\end"));
    let root: PathBuf = temp_dir().join("crate_cli_round94_jsonc_cow_ws");
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    create_dir_all(&root).await.unwrap();
    write(root.join("canon.jsonc"), canon_jsonc).await.unwrap();
    write(root.join("comment.jsonc"), "// keep\n{\"a\": 1,}\n")
        .await
        .unwrap();
    assert!(WorkspaceFormatter::format_workspace_text_files(&root, true).is_err());
    let write_rep: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&root, false).unwrap();
    assert_eq!(write_rep.get_files_scanned(), 2);
    assert_eq!(write_rep.get_files_formatted(), 1);
    let check_ok: UnifiedFmtReport =
        WorkspaceFormatter::format_workspace_text_files(&root, true).unwrap();
    assert_eq!(check_ok.get_files_formatted(), 0);
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[test]
fn test_round97_toml_multiline_array_fast_path_parity_and_edges() {
    let mut tidy_opts: tidy::Options = tidy::Options::default();
    let shared: Shared = Shared {
        width: Some(80),
        indent: Some(2),
        tabs: Some(false),
        eol: Some(Eol::Lf),
        whitespace: Some(Whitespace::Auto),
        single_quote: Some(true),
        trailing_comma: Some(true),
        bracket_spacing: Some(true),
        bracket_same_line: Some(false),
        single_attribute_per_line: Some(false),
        format_embedded: Some(true),
        ..Shared::default()
    };
    tidy_opts.share(&shared);
    tidy_opts.toml.column_width = 80;
    tidy_opts.toml.tab_width = 4;
    tidy_opts.toml.tabs = false;
    tidy_opts.toml.eol = Eol::Lf;
    tidy_opts.toml.align_entries = false;
    tidy_opts.toml.align_comments = true;
    tidy_opts.toml.align_single_comments = true;
    tidy_opts.toml.array_trailing_comma = true;
    tidy_opts.toml.array_auto_expand = true;
    tidy_opts.toml.array_auto_collapse = true;
    tidy_opts.toml.inline_table_expand = true;
    tidy_opts.toml.compact_arrays = true;
    tidy_opts.toml.compact_inline_tables = false;
    tidy_opts.toml.compact_entries = false;
    tidy_opts.toml.indent_tables = false;
    tidy_opts.toml.indent_entries = false;
    tidy_opts.toml.trailing_newline = true;
    tidy_opts.toml.reorder_keys = false;
    tidy_opts.toml.reorder_arrays = false;
    tidy_opts.toml.reorder_inline_tables = false;
    tidy_opts.toml.allowed_blank_lines = 2;
    let mut overflow_canon: String = String::from("[workspace]\nmembers = [\n");
    let mut overflow_dirty: String = String::from("[workspace]\nmembers=[\n");
    for i in 0..68usize {
        overflow_canon.push_str(&format!("    \"member-crate-{i:03}\",\n"));
        if i + 1 == 68 {
            overflow_dirty.push_str(&format!("  \"member-crate-{i:03}\"\n"));
        } else {
            overflow_dirty.push_str(&format!("  \"member-crate-{i:03}\" ,\n"));
        }
    }
    overflow_canon.push_str("]\n");
    overflow_dirty.push_str("]\n");
    let long_single_item: String = format!("items = [\n    \"{}\",\n]\n", "a".repeat(78));
    let cases: Vec<&str> = vec![
        "[workspace]\nmembers = [\n    \"alpha-service-one\",\n    \"bravo-service-two\",\n    \"charlie-service-three\",\n    \"delta-service-four\",\n]\n",
        "members=[\n  \"alpha-service-one\",\n  \"bravo-service-two\",\n  \"charlie-service-three\",\n  \"delta-service-four\"\n]\n",
        "[workspace]\nmembers = [\n  \"alpha-service-one\" ,\n    \"bravo-service-two\", \n  \"charlie-service-three\",\n  \"delta-service-four\",\n]",
        "a=1\nmembers = [\n  \"alpha-service-one\",\n  \"bravo-service-two\",\n  \"charlie-service-three\",\n  \"delta-service-four\",\n]\n",
        "short = [\n    \"x\",\n    \"y\",\n]\n",
        "[pkg]\nshort = [\n    \"x\",\n    \"y\",\n]\n",
        "a=1\nshort = [\n    \"x\",\n    \"y\",\n]\n",
        overflow_canon.as_str(),
        overflow_dirty.as_str(),
        long_single_item.as_str(),
        "empty = [\n]\n",
        "blank = [\n    \"a\",\n\n    \"b\",\n]\n",
        "no_comma = [\n    \"a\"\n    \"b\",\n]\n",
        "bad_prim = [\n    invalid_ident,\n]\n",
        "two_on_line = [\n    \"a\", \"b\",\n]\n",
        "unclosed = [\n    \"a\",\n",
        "unclosed_no_lf = [\n    \"a\",",
        "key = [  \n    \"alpha-service-one\",\n    \"bravo-service-two\",\n    \"charlie-service-three\",\n    \"delta-service-four\",\n]\n",
        "key  =[\n    \"alpha-service-one\",\n    \"bravo-service-two\",\n    \"charlie-service-three\",\n    \"delta-service-four\",\n]\n",
        "key=  [\n    \"alpha-service-one\",\n    \"bravo-service-two\",\n    \"charlie-service-three\",\n    \"delta-service-four\",\n]\n",
        "members = [\n    \"alpha-service-one\",\n    \"bravo-service-two\",\n    \"charlie-service-three\",\n    \"delta-service-four\",\n  ]\n",
        "members = [\n    \"alpha-service-one\",\n    \"bravo-service-two\",\n    \"charlie-service-three\",\n    \"delta-service-four\",\n]  \n",
        "nums = [\n    1,\n    2\n]\n",
        "bad_trail = [\n    \"a\"x\n]\n",
    ];
    for case in cases {
        let actual: String = TomlFormatter::format_toml(case);
        let expected: String = tidy::toml::format(case, &tidy_opts.toml)
            .unwrap_or_else(|_: tidy::Error| case.to_owned());
        assert_eq!(actual, expected, "TOML parity mismatch for: {case:?}");
        assert_eq!(TomlFormatter::format_toml(&actual), actual);
    }
}

#[test]
fn test_round100_json_fast_escaped_strings_and_floats_parity() {
    let mut json_opts: Options = tidy::Options::default().json;
    json_opts.dialect = Dialect::Json;
    json_opts.width = 80;
    json_opts.tab_width = 2;
    json_opts.object_wrap = ObjectWrap::Preserve;
    let cases: [&str; 35] = [
        "{\"msg\":\"hello \\\"world\\\" \\\\ \\/ \\b \\f \\n \\r \\t \\u0041 \\u00e9 \\uABCD\",\"ok\":true}",
        "{\n  \"msg\": \"hello \\\"world\\\" \\\\ \\/ \\b \\f \\n \\r \\t \\u0041\",\n  \"score\": 1.5,\n  \"neg\": -0.75,\n  \"zero\": 0.0,\n  \"nzero\": -0.0,\n  \"sci1\": 1e5,\n  \"sci2\": 1.5e-4,\n  \"sci3\": 4.5e2\n}\n",
        "{\"a\":1.5,\"b\":-0.75,\"c\":0.0,\"d\":-0.0,\"e\":1.0,\"f\":1e5,\"g\":1.5e-4,\"h\":4.5e2}",
        "{\"trailing_zero\":1.50,\"upper_e\":1E5,\"plus_e\":1e+5,\"lead_zero_e\":1.2e-05,\"zero_e\":1e0,\"neg_zero\":-0}",
        "{\"bad_esc\":\"\\x\"}",
        "{\"trunc_esc\":\"\\",
        "{\"short_u\":\"\\u12\"}",
        "{\"eof_u\":\"\\u12",
        "{\"bad_u1\":\"\\ug123\"}",
        "{\"bad_u2\":\"\\u1g23\"}",
        "{\"bad_u\":\"\\u123g\"}",
        "{\"eof_after_esc\":\"\\nabc",
        "{\"ctrl_after_esc\":\"\\n\x01\"}",
        "{\"ctrl\":\"a\x01b\"}",
        "{\"utf8\":\"caf\u{00e9}\"}",
        "{\"unterm\":\"abc",
        "{\"dot_end\":1.}",
        "{\"exp_end\":1e}",
        "{\"exp_minus_end\":1e-}",
        "{\"exp_zero_neg\":1e-0}",
        "{\"exp_trail\":1e5x}",
        "{\"frac_trail\":1.5x}",
        "{\"int_trail\":12a}",
        "{\"minus_only\":-}",
        "{\"lead_zero\":01}",
        "{\"escaped_key\\\"1\":\"val\\\\2\",\"arr\":[1.25,-2.5e-3,\"a\\nb\"]}",
        "{\"u_hi\":\"\\u00aF\",\"u_lo\":\"\\u0000\"}",
        "{\"arr\":[0,1,-1,0.5,-0.5,12.345e-6,9.87e12]}",
        "{\"s\":\"\\\\\"}",
        "{\"s\":\"\\\"\\n\\t\"}",
        "{\"empty\":\"\",\"nested\":{\"x\":-12.34,\"y\":\"a\\/b\\bc\\fd\\re\"}}",
        "1.5",
        "1e",
        "1e-",
        "1e5",
    ];
    for case in cases {
        let actual: Result<String, io::Error> = JsonFormatter::format_json(case);
        let expected: Result<String, tidy::Error> = format(case, &json_opts);
        match (actual, expected) {
            (Ok(got), Ok(exp)) => {
                assert_eq!(got, exp, "JSON parity mismatch for: {case:?}");
                assert_eq!(JsonFormatter::format_json(&got).unwrap(), got);
            }
            (Err(_), Err(_)) => {}
            (got, exp) => panic!("JSON Ok/Err mismatch for {case:?}: got={got:?}, exp={exp:?}"),
        }
    }
}

#[tokio::test]
async fn test_execute_unified_fmt_inherits_ancestor_workspace_edition() {
    let root: PathBuf = temp_dir().join("crate_cli_ancestor_ws_edition_test");
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
    let rust2024_src: &str = "pub fn check(input: Option<usize>) -> bool {\n    if let Some(limit) = input\n        && limit > 0\n    {\n        return true;\n    }\n    false\n}\n";
    let fast_ws: PathBuf = root.join("fast_ws");
    let fast_member: PathBuf = fast_ws.join("pages/drop");
    create_dir_all(fast_member.join("src")).await.unwrap();
    write(
        fast_ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"pages/drop\"]\nresolver = \"2\"\n\n[workspace.package]\nedition = \"2024\"\n",
    )
    .await
    .unwrap();
    write(
        fast_member.join("Cargo.toml"),
        "[package]\nname = \"drop_member\"\nversion = \"0.1.0\"\nedition.workspace = true\n",
    )
    .await
    .unwrap();
    write(fast_member.join("src/lib.rs"), rust2024_src)
        .await
        .unwrap();
    let fast_check: Result<UnifiedFmtReport, io::Error> =
        WorkspaceFormatter::execute_unified_fmt(&fast_member, true).await;
    assert!(
        fast_check.is_ok(),
        "fast ancestor workspace edition 2024 check failed: {fast_check:?}"
    );
    let fast_write: Result<UnifiedFmtReport, io::Error> =
        WorkspaceFormatter::execute_unified_fmt(&fast_member, false).await;
    assert!(
        fast_write.is_ok(),
        "fast ancestor workspace edition 2024 write failed: {fast_write:?}"
    );
    let ml_ws: PathBuf = root.join("ml_ws");
    let mid_plain: PathBuf = ml_ws.join("mid_plain");
    let mid_ml: PathBuf = mid_plain.join("mid_ml");
    let mid_bad: PathBuf = mid_ml.join("mid_bad");
    let ml_member: PathBuf = mid_bad.join("leaf");
    create_dir_all(ml_member.join("src")).await.unwrap();
    write(
        ml_ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"mid_plain/mid_ml/mid_bad/leaf\"]\n\n[workspace.package]\ndescription = \"\"\"\nmulti\nline\n\"\"\"\nedition = \"2024\"\n",
    )
    .await
    .unwrap();
    write(
        mid_plain.join("Cargo.toml"),
        "[package]\nname = \"mid_plain\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .await
    .unwrap();
    write(
        mid_ml.join("Cargo.toml"),
        "[package]\nname = \"mid_ml\"\nversion = \"0.1.0\"\ndescription = \"\"\"\nmid\nml\n\"\"\"\n",
    )
    .await
    .unwrap();
    write(mid_bad.join("Cargo.toml"), "[broken\ndesc = \"\"\"\n")
        .await
        .unwrap();
    write(
        ml_member.join("Cargo.toml"),
        "[package]\nname = \"ml_leaf\"\nversion = \"0.1.0\"\nedition.workspace = true\n",
    )
    .await
    .unwrap();
    write(ml_member.join("src/lib.rs"), rust2024_src)
        .await
        .unwrap();
    let ml_check: Result<UnifiedFmtReport, io::Error> =
        WorkspaceFormatter::execute_unified_fmt(&ml_member, true).await;
    assert!(
        ml_check.is_ok(),
        "multiline ancestor workspace edition 2024 check failed: {ml_check:?}"
    );
    let inner_ws: PathBuf = fast_ws.join("inner_ws");
    let inner_member: PathBuf = inner_ws.join("member");
    create_dir_all(inner_member.join("src")).await.unwrap();
    write(
        inner_ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"member\"]\n",
    )
    .await
    .unwrap();
    write(
        inner_member.join("Cargo.toml"),
        "[package]\nname = \"inner_member\"\nversion = \"0.1.0\"\nedition.workspace = true\n",
    )
    .await
    .unwrap();
    write(inner_member.join("src/lib.rs"), rust2024_src)
        .await
        .unwrap();
    let boundary_check: Result<UnifiedFmtReport, io::Error> =
        WorkspaceFormatter::execute_unified_fmt(&inner_member, true).await;
    assert!(
        boundary_check.is_err(),
        "nearest workspace boundary without edition must not inherit outer edition"
    );
    let standalone: PathBuf = root.join("standalone");
    create_dir_all(standalone.join("src")).await.unwrap();
    write(
        standalone.join("Cargo.toml"),
        "[package]\nname = \"standalone\"\nversion = \"0.1.0\"\nedition.workspace = true\n",
    )
    .await
    .unwrap();
    write(standalone.join("src/lib.rs"), "pub fn ok() {}\n")
        .await
        .unwrap();
    let standalone_check: Result<UnifiedFmtReport, io::Error> =
        WorkspaceFormatter::execute_unified_fmt(&standalone, true).await;
    assert!(standalone_check.is_ok());
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}
