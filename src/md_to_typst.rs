use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

enum ListKind {
    Bullet,
    Ordered(Option<u64>),
}

enum Container {
    Item(String),
    BlockQuote(String),
}

struct TableState {
    alignments: Vec<Alignment>,
    header_cells: Vec<String>,
    body_cells: Vec<String>,
    in_header: bool,
    current_cell: Option<String>,
}

struct ImageState {
    dest_url: String,
    is_remote: bool,
    alt: String,
}

pub fn convert(markdown: &str) -> String {
    let markdown = markdown.strip_prefix('\u{FEFF}').unwrap_or(markdown);

    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(markdown, opts);
    let mut out = String::new();

    let mut heading_depth: usize = 0;
    let mut image_stack: Vec<ImageState> = Vec::new();
    let mut in_code_block = false;
    let mut in_html_comment = false;
    let mut code_buf = String::new();
    let mut list_stack: Vec<ListKind> = Vec::new();
    let mut link_stack: Vec<bool> = Vec::new();
    let mut containers: Vec<Container> = Vec::new();
    let mut table_state: Option<TableState> = None;

    for event in parser {
        if in_code_block {
            match event {
                Event::Text(t) | Event::Code(t) => code_buf.push_str(&t),
                Event::End(TagEnd::CodeBlock) => {
                    in_code_block = false;
                    let normalized = code_buf
                        .trim_end_matches(&['\r', '\n'][..])
                        .replace("\r\n", "\n");
                    let wrappable = normalized
                        .split('\n')
                        .map(|line| insert_soft_breaks(line, 60))
                        .collect::<Vec<_>>()
                        .join("\n");
                    let rendered = format!("\n#codeblock({});\n\n", typst_str(&wrappable));
                    code_buf.clear();
                    push_target(&mut out, &mut containers, &mut table_state, &rendered);
                }
                _ => {}
            }
            continue;
        }

        if !image_stack.is_empty() {
            match event {
                Event::Start(Tag::Image { dest_url, .. }) => {
                    image_stack.push(ImageState {
                        is_remote: is_remote_image_url(&dest_url),
                        dest_url: dest_url.to_string(),
                        alt: String::new(),
                    });
                }
                Event::Text(t) | Event::Code(t) => {
                    if let Some(img) = image_stack.last_mut() {
                        img.alt.push_str(&t);
                    }
                }
                Event::SoftBreak | Event::HardBreak => {
                    if let Some(img) = image_stack.last_mut() {
                        img.alt.push(' ');
                    }
                }
                Event::End(TagEnd::Image) => {
                    if let Some(img) = image_stack.pop() {
                        if image_stack.is_empty() {
                            let rendered = if !img.is_remote {
                                format!(
                                    "\n#block(above: 10pt, below: 12pt, image({}));\n",
                                    typst_str(&img.dest_url)
                                )
                            } else {
                                let label = img.alt.trim();
                                let in_active_link = link_stack.iter().any(|&a| a);
                                let max_tok = if in_table_cell(&table_state) { 20 } else { 32 };
                                if !in_active_link && is_valid_typst_url(&img.dest_url) {
                                    let display = if label.is_empty() {
                                        img.dest_url.as_str()
                                    } else {
                                        label
                                    };
                                    let wrappable = insert_soft_breaks(display, max_tok);
                                    format!(
                                        "#link({})[#{};];",
                                        typst_str(&img.dest_url),
                                        typst_str(&wrappable)
                                    )
                                } else if in_active_link {
                                    let display = if label.is_empty() { "[image]" } else { label };
                                    let wrappable = insert_soft_breaks(display, max_tok);
                                    format!("#{};", typst_str(&wrappable))
                                } else {
                                    let display = if label.is_empty() { "[image]" } else { label };
                                    let wrappable = insert_soft_breaks(display, max_tok);
                                    format!("#emph[#{};];", typst_str(&wrappable))
                                }
                            };
                            push_target(&mut out, &mut containers, &mut table_state, &rendered);
                        }
                    }
                }
                _ => {}
            }
            continue;
        }

        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    heading_depth += 1;
                    let n = match level {
                        HeadingLevel::H1 => 1,
                        HeadingLevel::H2 => 2,
                        HeadingLevel::H3 => 3,
                        HeadingLevel::H4 => 4,
                        HeadingLevel::H5 => 5,
                        HeadingLevel::H6 => 6,
                    };
                    let prefix = format!("\n#heading(level: {n})[");
                    push_target(&mut out, &mut containers, &mut table_state, &prefix);
                }
                Tag::Paragraph => {}
                Tag::BlockQuote(_) => {
                    containers.push(Container::BlockQuote(String::new()));
                }
                Tag::CodeBlock(CodeBlockKind::Fenced(_) | CodeBlockKind::Indented) => {
                    in_code_block = true;
                    code_buf.clear();
                }
                Tag::List(start) => {
                    if let Some(Container::Item(buf)) = containers.last_mut() {
                        if !buf.is_empty() && !buf.ends_with('\n') {
                            buf.push('\n');
                        }
                    }
                    let kind = match start {
                        Some(1) => ListKind::Ordered(None),
                        Some(n) => ListKind::Ordered(Some(n)),
                        None => ListKind::Bullet,
                    };
                    list_stack.push(kind);
                }
                Tag::Item => {
                    containers.push(Container::Item(String::new()));
                }
                Tag::Strong => {
                    push_target(&mut out, &mut containers, &mut table_state, "#strong[");
                }
                Tag::Emphasis => {
                    push_target(&mut out, &mut containers, &mut table_state, "#emph[");
                }
                Tag::Strikethrough => {
                    push_target(&mut out, &mut containers, &mut table_state, "#strike[");
                }
                Tag::Link { dest_url, .. } => {
                    let active = is_valid_typst_url(&dest_url);
                    link_stack.push(active);
                    if active {
                        let s = format!("#link({})[", typst_str(&dest_url));
                        push_target(&mut out, &mut containers, &mut table_state, &s);
                    }
                }
                Tag::Image { dest_url, .. } => {
                    image_stack.push(ImageState {
                        is_remote: is_remote_image_url(&dest_url),
                        dest_url: dest_url.to_string(),
                        alt: String::new(),
                    });
                }
                Tag::Table(alignments) => {
                    table_state = Some(TableState {
                        alignments,
                        header_cells: Vec::new(),
                        body_cells: Vec::new(),
                        in_header: false,
                        current_cell: None,
                    });
                }
                Tag::TableHead => {
                    if let Some(t) = table_state.as_mut() {
                        t.in_header = true;
                    }
                }
                Tag::TableRow => {}
                Tag::TableCell => {
                    if let Some(t) = table_state.as_mut() {
                        t.current_cell = Some(String::new());
                    }
                }
                _ => {}
            },

            Event::End(tag_end) => match tag_end {
                TagEnd::Heading(_) => {
                    heading_depth = heading_depth.saturating_sub(1);
                    push_target(&mut out, &mut containers, &mut table_state, "];\n\n");
                }
                TagEnd::Paragraph => {
                    push_target(&mut out, &mut containers, &mut table_state, "\n\n");
                }
                TagEnd::BlockQuote(_) => {
                    if let Some(Container::BlockQuote(buf)) = containers.pop() {
                        let rendered = format!("\n#mdquote[{}];\n\n", buf.trim());
                        push_target(&mut out, &mut containers, &mut table_state, &rendered);
                    }
                }
                TagEnd::List(_) => {
                    list_stack.pop();
                    push_target(&mut out, &mut containers, &mut table_state, "\n");
                }
                TagEnd::HtmlBlock => {
                    in_html_comment = false;
                }
                TagEnd::Item => {
                    if let Some(Container::Item(buf)) = containers.pop() {
                        let marker = match list_stack.last_mut() {
                            Some(ListKind::Ordered(None)) => "+".to_string(),
                            Some(ListKind::Ordered(Some(n))) => {
                                let m = format!("{n}.");
                                *n += 1;
                                m
                            }
                            _ => "-".to_string(),
                        };
                        let content = buf.trim().replace('\n', "\n  ");
                        let line = format!("{marker} {content}\n");
                        push_target(&mut out, &mut containers, &mut table_state, &line);
                    }
                }
                TagEnd::Strong | TagEnd::Emphasis | TagEnd::Strikethrough => {
                    push_target(&mut out, &mut containers, &mut table_state, "];");
                }
                TagEnd::Link => {
                    if link_stack.pop().unwrap_or(false) {
                        push_target(&mut out, &mut containers, &mut table_state, "];");
                    }
                }
                TagEnd::TableHead => {
                    if let Some(t) = table_state.as_mut() {
                        t.in_header = false;
                    }
                }
                TagEnd::TableCell => {
                    if let Some(t) = table_state.as_mut() {
                        if let Some(cell) = t.current_cell.take() {
                            if t.in_header {
                                t.header_cells.push(cell.trim().to_string());
                            } else {
                                t.body_cells.push(cell.trim().to_string());
                            }
                        }
                    }
                }
                TagEnd::Table => {
                    if let Some(t) = table_state.take() {
                        let cols = t.alignments.len().max(1);
                        let mut aligns: Vec<&str> = t
                            .alignments
                            .iter()
                            .map(|a| match a {
                                Alignment::Center => "center",
                                Alignment::Right => "right",
                                Alignment::Left | Alignment::None => "left",
                            })
                            .collect();
                        if aligns.is_empty() {
                            aligns.push("left");
                        }

                        let mut tbl = format!(
                            "\n#block(above: 10pt, below: 13pt, table(\n  columns: ({}),\n  align: ({}),\n",
                            vec!["auto"; cols].join(", "),
                            aligns.join(", ")
                        );
                        if !t.header_cells.is_empty() {
                            tbl.push_str("  table.header(\n");
                            for cell in &t.header_cells {
                                tbl.push_str(&format!("    [{cell}],\n"));
                            }
                            tbl.push_str("  ),\n");
                        }
                        for cell in &t.body_cells {
                            tbl.push_str(&format!("  [{cell}],\n"));
                        }
                        tbl.push_str("));\n\n");
                        push_target(&mut out, &mut containers, &mut table_state, &tbl);
                    }
                }
                _ => {}
            },

            Event::Text(text) => {
                let max_tok = if in_table_cell(&table_state) { 20 } else { 32 };
                let wrappable = insert_soft_breaks(&text, max_tok);
                let literal = format!("#{};", typst_str(&wrappable));
                push_target(&mut out, &mut containers, &mut table_state, &literal);
            }
            Event::Html(text) | Event::InlineHtml(text) => {
                let cleaned = strip_html_comments(&text, &mut in_html_comment);
                if cleaned.trim().is_empty() {
                    continue;
                }
                if is_br_tag(&cleaned) {
                    push_target(&mut out, &mut containers, &mut table_state, "#linebreak();");
                } else {
                    let max_tok = if in_table_cell(&table_state) { 20 } else { 32 };
                    let wrappable = insert_soft_breaks(&cleaned, max_tok);
                    let literal = format!("#{};", typst_str(&wrappable));
                    push_target(&mut out, &mut containers, &mut table_state, &literal);
                }
            }
            Event::Code(code) => {
                let max_tok = if in_table_cell(&table_state) { 20 } else { 28 };
                let wrappable = insert_soft_breaks(&code, max_tok);
                let snippet = if heading_depth > 0 {
                    format!("#hcode({});", typst_str(&wrappable))
                } else {
                    format!("#icode({});", typst_str(&wrappable))
                };
                push_target(&mut out, &mut containers, &mut table_state, &snippet);
            }
            Event::TaskListMarker(checked) => {
                let mark = if checked { "#\"☑ \";" } else { "#\"☐ \";" };
                push_target(&mut out, &mut containers, &mut table_state, mark);
            }
            Event::SoftBreak => {
                push_target(&mut out, &mut containers, &mut table_state, " ");
            }
            Event::HardBreak => {
                push_target(&mut out, &mut containers, &mut table_state, "#linebreak();");
            }
            Event::Rule => {
                push_target(
                    &mut out,
                    &mut containers,
                    &mut table_state,
                    "\n#mdrule();\n\n",
                );
            }
            _ => {}
        }
    }

    out
}

fn in_table_cell(table: &Option<TableState>) -> bool {
    table
        .as_ref()
        .and_then(|t| t.current_cell.as_ref())
        .is_some()
}

fn push_target(
    out: &mut String,
    containers: &mut [Container],
    table: &mut Option<TableState>,
    text: &str,
) {
    if let Some(t) = table.as_mut() {
        if let Some(cell) = t.current_cell.as_mut() {
            cell.push_str(text);
            return;
        }
    }
    if let Some(c) = containers.last_mut() {
        match c {
            Container::Item(buf) | Container::BlockQuote(buf) => buf.push_str(text),
        }
        return;
    }
    out.push_str(text);
}

fn strip_html_comments(input: &str, in_comment: &mut bool) -> String {
    let mut out = String::new();
    let mut rest = input;
    while !rest.is_empty() {
        if *in_comment {
            if let Some(idx) = rest.find("-->") {
                *in_comment = false;
                rest = &rest[idx + 3..];
            } else {
                return out;
            }
        } else if let Some(idx) = rest.find("<!--") {
            out.push_str(&rest[..idx]);
            *in_comment = true;
            rest = &rest[idx + 4..];
        } else {
            out.push_str(rest);
            break;
        }
    }
    out
}

fn is_br_tag(s: &str) -> bool {
    let trimmed = s.trim();
    let Some(inner) = trimmed.strip_prefix('<').and_then(|t| t.strip_suffix('>')) else {
        return false;
    };
    let inner = inner.trim();
    let inner = inner.strip_suffix('/').unwrap_or(inner).trim();
    inner.eq_ignore_ascii_case("br")
}

fn is_remote_image_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("data:")
}

fn is_valid_typst_url(url: &str) -> bool {
    if url.chars().any(char::is_whitespace) {
        return false;
    }
    let lower = url.to_ascii_lowercase();
    if let Some(rest) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        !host.is_empty()
    } else if let Some(rest) = lower.strip_prefix("mailto:") {
        !rest.is_empty()
    } else {
        false
    }
}

fn typst_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => {}
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn insert_soft_breaks(s: &str, max_token: usize) -> String {
    let mut out = String::with_capacity(s.len());
    let mut token = String::new();
    let chunk = (max_token / 2).max(1);

    let flush = |tok: &mut String, dst: &mut String| {
        if tok.chars().count() <= max_token {
            dst.push_str(tok);
        } else {
            let mut run = 0usize;
            for ch in tok.chars() {
                dst.push(ch);
                if matches!(
                    ch,
                    '/' | '\\'
                        | '&'
                        | '?'
                        | '='
                        | ','
                        | ';'
                        | ':'
                        | '.'
                        | '-'
                        | '_'
                        | '+'
                        | '%'
                        | '#'
                ) {
                    dst.push('\u{200B}');
                    run = 0;
                } else {
                    run += 1;
                    if run >= chunk {
                        dst.push('\u{200B}');
                        run = 0;
                    }
                }
            }
        }
        tok.clear();
    };

    for ch in s.chars() {
        if ch.is_whitespace() {
            flush(&mut token, &mut out);
            out.push(ch);
        } else {
            token.push(ch);
        }
    }
    flush(&mut token, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_utf8_bom() {
        let out = convert("\u{FEFF}# Title\n");
        assert!(out.contains("#heading(level: 1)[#\"Title\";];"));
    }

    #[test]
    fn strips_single_and_multiline_html_comments() {
        let md = "Before. <!-- hidden --> After.\n\n<!--\nsecret\nblock\n-->\n\nVisible.";
        let out = convert(md);
        assert!(!out.contains("hidden"));
        assert!(!out.contains("secret"));
        assert!(out.contains("Before."));
        assert!(out.contains("After."));
        assert!(out.contains("Visible."));
    }

    #[test]
    fn inserts_soft_breaks_in_long_plain_text_and_tables() {
        let hash = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let md = format!("| Hash |\n| --- |\n| {hash} |\n");
        let out = convert(&md);
        assert!(
            out.contains('\u{200B}'),
            "expected zero-width break points inside long table cell text"
        );
    }

    #[test]
    fn does_not_pollute_short_words_with_soft_breaks() {
        let out = convert("Normal technical prose without overflowing tokens.");
        assert!(!out.contains('\u{200B}'));
    }

    #[test]
    fn remote_images_degrade_to_links_without_image_call() {
        let out = convert("![CI Badge](https://example.com/badge.svg)");
        assert!(!out.contains("image("));
        assert!(out.contains("#link(\"https://example.com/badge.svg\")[#\"CI Badge\";];"));

        let linked =
            convert("[![CI Badge](https://example.com/badge.svg)](https://ci.example.com)");
        assert!(!linked.contains("image("));
        assert_eq!(linked.matches("#link(").count(), 1);
        assert!(linked.contains("CI Badge"));
    }

    #[test]
    fn local_images_do_not_force_full_width() {
        let out = convert("![Icon](small.png)");
        assert!(out.contains("image(\"small.png\")"));
        assert!(!out.contains("width: 100%"));
    }

    #[test]
    fn validates_urls_strictly() {
        assert!(is_valid_typst_url("https://example.com/path?a=1&b=2"));
        assert!(is_valid_typst_url("http://localhost:8080"));
        assert!(is_valid_typst_url("mailto:sec@example.com"));
        assert!(!is_valid_typst_url("https://"));
        assert!(!is_valid_typst_url("http://"));
        assert!(!is_valid_typst_url("mailto:"));
        assert!(!is_valid_typst_url("https://example.com/has space"));
        assert!(!is_valid_typst_url("./relative.md"));
        assert!(!is_valid_typst_url("#anchor"));
    }

    #[test]
    fn recognizes_br_tag_variants() {
        for tag in ["<br>", "<BR>", "<br/>", "<br />", "<BR  />", " <br/> "] {
            assert!(is_br_tag(tag), "expected {tag} to be recognized as <br>");
        }
        assert!(!is_br_tag("<br>extra"));
        assert!(!is_br_tag("<b>"));
    }
}
