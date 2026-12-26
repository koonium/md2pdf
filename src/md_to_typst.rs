use std::collections::{HashMap, HashSet};

use pulldown_cmark::{
    Alignment, BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd,
};

use crate::code_lang;
use crate::latex_math::{latex_to_typst, looks_like_currency};

enum ListKind {
    Bullet,
    Ordered(Option<u64>),
}

struct ListItem {
    task: Option<bool>,
    content: String,
}

enum Container {
    List {
        kind: ListKind,
        items: Vec<ListItem>,
        loose: bool,
    },
    Item {
        task: Option<bool>,
        buf: String,
    },
    BlockQuote {
        kind: Option<BlockQuoteKind>,
        buf: String,
    },
    FootnoteDef {
        label: String,
        buf: String,
    },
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

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum InlineHtmlTag {
    Sub,
    Sup,
    Kbd,
}

impl InlineHtmlTag {
    fn typst_prefix(self) -> &'static str {
        match self {
            Self::Sub => "#sub[",
            Self::Sup => "#super[",
            Self::Kbd => "#mdkbd[",
        }
    }
}

struct DocMeta {
    heading_slugs: HashMap<String, usize>,
    footnote_order: Vec<String>,
    footnote_numbers: HashMap<String, usize>,
    html_close_counts: HashMap<InlineHtmlTag, usize>,
}

fn parser_options() -> Options {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_GFM);
    opts.insert(Options::ENABLE_YAML_STYLE_METADATA_BLOCKS);
    opts.insert(Options::ENABLE_FOOTNOTES);
    opts.insert(Options::ENABLE_MATH);
    opts
}

fn scan_document(markdown: &str, opts: Options) -> DocMeta {
    let mut heading_slugs = HashMap::new();
    let mut slug_counts: HashMap<String, usize> = HashMap::new();
    let mut defined_footnotes = HashSet::new();
    let mut root_footnote_refs: Vec<String> = Vec::new();
    let mut def_footnote_refs: HashMap<String, Vec<String>> = HashMap::new();
    let mut footnote_def_stack: Vec<String> = Vec::new();
    let mut html_close_counts: HashMap<InlineHtmlTag, usize> = HashMap::new();

    let mut heading_index = 0usize;
    let mut in_heading = false;
    let mut heading_text = String::new();
    let mut in_metadata = false;
    let mut in_code_block = false;
    let mut image_depth = 0usize;

    for event in Parser::new_ext(markdown, opts) {
        if in_metadata {
            if matches!(event, Event::End(TagEnd::MetadataBlock(_))) {
                in_metadata = false;
            }
            continue;
        }
        if in_code_block {
            if matches!(event, Event::End(TagEnd::CodeBlock)) {
                in_code_block = false;
            }
            continue;
        }
        if image_depth > 0 {
            match event {
                Event::Start(Tag::Image { .. }) => image_depth += 1,
                Event::End(TagEnd::Image) => image_depth -= 1,
                _ => {}
            }
            continue;
        }

        match event {
            Event::Start(Tag::MetadataBlock(_)) => in_metadata = true,
            Event::Start(Tag::CodeBlock(_)) => in_code_block = true,
            Event::Start(Tag::Image { .. }) => image_depth += 1,
            Event::Start(Tag::Heading { .. }) => {
                in_heading = true;
                heading_text.clear();
            }
            Event::End(TagEnd::Heading(_)) => {
                if in_heading {
                    in_heading = false;
                    let base = slugify_heading(&heading_text);
                    if !base.is_empty() {
                        let count = slug_counts.entry(base.clone()).or_insert(0);
                        let unique = if *count == 0 {
                            base
                        } else {
                            format!("{base}-{}", *count)
                        };
                        *count += 1;
                        heading_slugs.entry(unique).or_insert(heading_index);
                    }
                    heading_index += 1;
                }
            }
            Event::Start(Tag::FootnoteDefinition(label)) => {
                let key = label.to_string();
                defined_footnotes.insert(key.clone());
                footnote_def_stack.push(key);
            }
            Event::End(TagEnd::FootnoteDefinition) => {
                footnote_def_stack.pop();
            }
            Event::FootnoteReference(label) => {
                let key = label.to_string();
                if let Some(parent) = footnote_def_stack.last() {
                    def_footnote_refs
                        .entry(parent.clone())
                        .or_default()
                        .push(key);
                } else {
                    root_footnote_refs.push(key);
                }
            }
            Event::InlineHtml(html) | Event::Html(html) => {
                if let Some((tag, false)) = parse_inline_html_tag(&html) {
                    *html_close_counts.entry(tag).or_insert(0) += 1;
                }
            }
            Event::Text(t) | Event::Code(t) | Event::InlineMath(t) if in_heading => {
                heading_text.push_str(&t);
            }
            Event::SoftBreak | Event::HardBreak if in_heading => {
                heading_text.push(' ');
            }
            _ => {}
        }
    }

    let mut footnote_order = Vec::new();
    let mut footnote_numbers = HashMap::new();
    for label in root_footnote_refs {
        if defined_footnotes.contains(&label) && !footnote_numbers.contains_key(&label) {
            let n = footnote_order.len() + 1;
            footnote_order.push(label.clone());
            footnote_numbers.insert(label, n);
        }
    }
    let mut cursor = 0;
    while cursor < footnote_order.len() {
        let current = footnote_order[cursor].clone();
        cursor += 1;
        if let Some(nested) = def_footnote_refs.get(&current) {
            for label in nested {
                if defined_footnotes.contains(label) && !footnote_numbers.contains_key(label) {
                    let n = footnote_order.len() + 1;
                    footnote_order.push(label.clone());
                    footnote_numbers.insert(label.clone(), n);
                }
            }
        }
    }

    DocMeta {
        heading_slugs,
        footnote_order,
        footnote_numbers,
        html_close_counts,
    }
}

pub fn convert(markdown: &str) -> String {
    let markdown = markdown.strip_prefix('\u{FEFF}').unwrap_or(markdown);
    let opts = parser_options();
    let mut meta = scan_document(markdown, opts);

    let parser = Parser::new_ext(markdown, opts);
    let mut out = String::new();

    let mut heading_depth: usize = 0;
    let mut heading_index: usize = 0;
    let mut image_stack: Vec<ImageState> = Vec::new();
    let mut in_metadata_block = false;
    let mut in_code_block = false;
    let mut code_lang: Option<String> = None;
    let mut in_html_comment = false;
    let mut code_buf = String::new();
    let mut pending_text = String::new();
    let mut link_stack: Vec<bool> = Vec::new();
    let mut open_html_tags: Vec<InlineHtmlTag> = Vec::new();
    let mut containers: Vec<Container> = Vec::new();
    let mut table_state: Option<TableState> = None;

    let mut footnote_defs: HashMap<String, String> = HashMap::new();

    for event in parser {
        if in_metadata_block {
            if matches!(event, Event::End(TagEnd::MetadataBlock(_))) {
                in_metadata_block = false;
            }
            continue;
        }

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
                    let rendered = match code_lang.take().and_then(|raw| code_lang::resolve(&raw)) {
                        Some(resolved) => match resolved.highlight {
                            Some(hi) => format!(
                                "\n#codeblock({}, lang: {}, label: {});\n\n",
                                typst_str(&wrappable),
                                typst_str(&hi),
                                typst_str(&resolved.label),
                            ),
                            None => format!(
                                "\n#codeblock({}, label: {});\n\n",
                                typst_str(&wrappable),
                                typst_str(&resolved.label),
                            ),
                        },
                        None => format!("\n#codeblock({});\n\n", typst_str(&wrappable)),
                    };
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
                                let local_path = decode_local_image_path(&img.dest_url);
                                format!(
                                    "\n#block(above: 10pt, below: 12pt, image({}));\n",
                                    typst_str(&local_path)
                                )
                            } else {
                                let label = img.alt.trim();
                                let in_active_link = link_stack.iter().any(|&a| a);
                                let max_tok = max_token_for_context(&table_state, 32);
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

        if let Event::Text(text) = event {
            pending_text.push_str(&text);
            continue;
        }
        flush_pending_text(
            &mut pending_text,
            &link_stack,
            &mut out,
            &mut containers,
            &mut table_state,
        );

        match event {
            Event::Start(tag) => match tag {
                Tag::MetadataBlock(_) => {
                    in_metadata_block = true;
                }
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
                Tag::Paragraph => {
                    if matches!(containers.last(), Some(Container::Item { .. }))
                        && containers.len() >= 2
                    {
                        let parent_idx = containers.len() - 2;
                        if let Container::List { loose, .. } = &mut containers[parent_idx] {
                            *loose = true;
                        }
                    }
                }
                Tag::BlockQuote(kind) => {
                    containers.push(Container::BlockQuote {
                        kind,
                        buf: String::new(),
                    });
                }
                Tag::CodeBlock(kind) => {
                    in_code_block = true;
                    code_buf.clear();
                    code_lang = match kind {
                        CodeBlockKind::Fenced(info) => parse_fence_lang(&info),
                        CodeBlockKind::Indented => None,
                    };
                }
                Tag::List(start) => {
                    if let Some(Container::Item { buf, .. }) = containers.last_mut() {
                        if !buf.is_empty() && !buf.ends_with('\n') {
                            buf.push('\n');
                        }
                    }
                    let kind = match start {
                        Some(1) => ListKind::Ordered(None),
                        Some(n) => ListKind::Ordered(Some(n)),
                        None => ListKind::Bullet,
                    };
                    containers.push(Container::List {
                        kind,
                        items: Vec::new(),
                        loose: false,
                    });
                }
                Tag::Item => {
                    containers.push(Container::Item {
                        task: None,
                        buf: String::new(),
                    });
                }
                Tag::FootnoteDefinition(label) => {
                    containers.push(Container::FootnoteDef {
                        label: label.to_string(),
                        buf: String::new(),
                    });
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
                    if let Some(idx) = resolve_heading_anchor(&dest_url, &meta.heading_slugs) {
                        link_stack.push(true);
                        let s = format!("#link(<md-h-{idx}>)[");
                        push_target(&mut out, &mut containers, &mut table_state, &s);
                    } else if is_valid_typst_url(&dest_url) {
                        link_stack.push(true);
                        let s = format!("#link({})[", typst_str(&dest_url));
                        push_target(&mut out, &mut containers, &mut table_state, &s);
                    } else {
                        link_stack.push(false);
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
                    close_open_html_tags(
                        &mut open_html_tags,
                        &mut out,
                        &mut containers,
                        &mut table_state,
                    );
                    heading_depth = heading_depth.saturating_sub(1);
                    let suffix = format!("]<md-h-{heading_index}>\n\n");
                    heading_index += 1;
                    push_target(&mut out, &mut containers, &mut table_state, &suffix);
                }
                TagEnd::Paragraph => {
                    close_open_html_tags(
                        &mut open_html_tags,
                        &mut out,
                        &mut containers,
                        &mut table_state,
                    );
                    push_target(&mut out, &mut containers, &mut table_state, "\n\n");
                }
                TagEnd::BlockQuote(_) => {
                    close_open_html_tags(
                        &mut open_html_tags,
                        &mut out,
                        &mut containers,
                        &mut table_state,
                    );
                    if let Some(Container::BlockQuote { kind, buf }) = containers.pop() {
                        let rendered = match kind {
                            Some(k) => {
                                let name = callout_kind_name(k);
                                format!("\n#mdcallout(\"{name}\")[{}];\n\n", buf.trim())
                            }
                            None => format!("\n#mdquote[{}];\n\n", buf.trim()),
                        };
                        push_target(&mut out, &mut containers, &mut table_state, &rendered);
                    }
                }
                TagEnd::List(_) => {
                    if let Some(Container::List { kind, items, loose }) = containers.pop() {
                        let list_depth = containers
                            .iter()
                            .filter(|c| matches!(c, Container::List { .. }))
                            .count();
                        let ordered_depth = containers
                            .iter()
                            .filter(|c| {
                                matches!(
                                    c,
                                    Container::List {
                                        kind: ListKind::Ordered(_),
                                        ..
                                    }
                                )
                            })
                            .count();
                        let bullet_depth = containers
                            .iter()
                            .filter(|c| {
                                matches!(
                                    c,
                                    Container::List {
                                        kind: ListKind::Bullet,
                                        ..
                                    }
                                )
                            })
                            .count();
                        let rendered = render_list(
                            kind,
                            items,
                            list_depth > 0,
                            !loose,
                            ordered_depth,
                            bullet_depth,
                        );
                        push_target(&mut out, &mut containers, &mut table_state, &rendered);
                    }
                }
                TagEnd::HtmlBlock => {
                    in_html_comment = false;
                }
                TagEnd::Item => {
                    close_open_html_tags(
                        &mut open_html_tags,
                        &mut out,
                        &mut containers,
                        &mut table_state,
                    );
                    if let Some(Container::Item { task, buf }) = containers.pop() {
                        let item = ListItem {
                            task,
                            content: buf.trim().to_string(),
                        };
                        if let Some(Container::List { items, .. }) = containers.last_mut() {
                            items.push(item);
                        } else {
                            let line = format!("- {}\n", item.content.replace('\n', "\n  "));
                            push_target(&mut out, &mut containers, &mut table_state, &line);
                        }
                    }
                }
                TagEnd::FootnoteDefinition => {
                    close_open_html_tags(
                        &mut open_html_tags,
                        &mut out,
                        &mut containers,
                        &mut table_state,
                    );
                    if let Some(Container::FootnoteDef { label, buf }) = containers.pop() {
                        footnote_defs.insert(label, buf.trim().to_string());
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
                    close_open_html_tags(
                        &mut open_html_tags,
                        &mut out,
                        &mut containers,
                        &mut table_state,
                    );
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
                            "\n#mdtable({cols}, table(\n  columns: ({}),\n  align: ({}),\n",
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

            Event::Text(_) => unreachable!("Text events are coalesced before match"),
            Event::InlineMath(math) => {
                let rendered = if looks_like_currency(&math) {
                    let max_tok = max_token_for_context(&table_state, 32);
                    let literal = insert_soft_breaks(&format!("${math}$"), max_tok);
                    format!("#{};", typst_str(&literal))
                } else {
                    let typst_math = latex_to_typst(&math);
                    let trimmed = typst_math.trim();
                    if trimmed.is_empty() {
                        String::new()
                    } else {
                        format!("${trimmed}$")
                    }
                };
                push_target(&mut out, &mut containers, &mut table_state, &rendered);
            }
            Event::DisplayMath(math) => {
                let typst_math = latex_to_typst(&math);
                let trimmed = typst_math.trim();
                if !trimmed.is_empty() {
                    let rendered = format!("\n$ {trimmed} $\n\n");
                    push_target(&mut out, &mut containers, &mut table_state, &rendered);
                }
            }
            Event::Html(text) | Event::InlineHtml(text) => {
                let cleaned = strip_html_comments(&text, &mut in_html_comment);
                if cleaned.trim().is_empty() {
                    continue;
                }
                if is_br_tag(&cleaned) {
                    push_target(&mut out, &mut containers, &mut table_state, "#linebreak();");
                } else if let Some((tag, is_open)) = parse_inline_html_tag(&cleaned) {
                    if is_open {
                        let already_open = open_html_tags.iter().filter(|&&t| t == tag).count();
                        let remaining = meta.html_close_counts.get(&tag).copied().unwrap_or(0);
                        if remaining > already_open {
                            open_html_tags.push(tag);
                            push_target(
                                &mut out,
                                &mut containers,
                                &mut table_state,
                                tag.typst_prefix(),
                            );
                        } else {
                            let literal = format!("#{};", typst_str(&cleaned));
                            push_target(&mut out, &mut containers, &mut table_state, &literal);
                        }
                    } else {
                        if let Some(cnt) = meta.html_close_counts.get_mut(&tag) {
                            *cnt = cnt.saturating_sub(1);
                        }
                        if open_html_tags.last().copied() == Some(tag) {
                            open_html_tags.pop();
                            push_target(&mut out, &mut containers, &mut table_state, "];");
                        } else {
                            let literal = format!("#{};", typst_str(&cleaned));
                            push_target(&mut out, &mut containers, &mut table_state, &literal);
                        }
                    }
                } else {
                    let max_tok = max_token_for_context(&table_state, 32);
                    let wrappable = insert_soft_breaks(&cleaned, max_tok);
                    let literal = format!("#{};", typst_str(&wrappable));
                    push_target(&mut out, &mut containers, &mut table_state, &literal);
                }
            }
            Event::Code(code) => {
                let max_tok = max_token_for_context(&table_state, 28);
                let wrappable = insert_soft_breaks(&code, max_tok);
                let snippet = if heading_depth > 0 {
                    format!("#hcode({});", typst_str(&wrappable))
                } else {
                    format!("#icode({});", typst_str(&wrappable))
                };
                push_target(&mut out, &mut containers, &mut table_state, &snippet);
            }
            Event::TaskListMarker(checked) => {
                if let Some(Container::Item { task, .. }) = containers.last_mut() {
                    *task = Some(checked);
                } else {
                    let mark = format!("#taskbox({checked}); ");
                    push_target(&mut out, &mut containers, &mut table_state, &mark);
                }
            }
            Event::FootnoteReference(label) => {
                let key = label.as_ref();
                if let Some(&num) = meta.footnote_numbers.get(key) {
                    let snippet = format!("#mdfnref(<md-fn-{num}>, {num});");
                    push_target(&mut out, &mut containers, &mut table_state, &snippet);
                } else {
                    let fallback = format!("#{};", typst_str(&format!("[^{key}]")));
                    push_target(&mut out, &mut containers, &mut table_state, &fallback);
                }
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
        }
    }

    flush_pending_text(
        &mut pending_text,
        &link_stack,
        &mut out,
        &mut containers,
        &mut table_state,
    );
    close_open_html_tags(
        &mut open_html_tags,
        &mut out,
        &mut containers,
        &mut table_state,
    );

    if !meta.footnote_order.is_empty() {
        out.push_str("\n#mdfootnotes(\n");
        for (idx, label) in meta.footnote_order.iter().enumerate() {
            let num = idx + 1;
            let body = footnote_defs.get(label).map(String::as_str).unwrap_or("");
            out.push_str(&format!("  [#metadata(none)<md-fn-{num}>{body}],\n"));
        }
        out.push_str(");\n");
    }

    out
}

fn flush_pending_text(
    pending_text: &mut String,
    link_stack: &[bool],
    out: &mut String,
    containers: &mut [Container],
    table: &mut Option<TableState>,
) {
    if pending_text.is_empty() {
        return;
    }
    let max_tok = max_token_for_context(table, 32);
    let allow_autolinks = !link_stack.iter().any(|&a| a);
    let rendered = render_text_with_autolinks(pending_text, max_tok, allow_autolinks);
    pending_text.clear();
    push_target(out, containers, table, &rendered);
}

fn close_open_html_tags(
    open_html_tags: &mut Vec<InlineHtmlTag>,
    out: &mut String,
    containers: &mut [Container],
    table: &mut Option<TableState>,
) {
    while open_html_tags.pop().is_some() {
        push_target(out, containers, table, "];");
    }
}

fn parse_inline_html_tag(raw: &str) -> Option<(InlineHtmlTag, bool)> {
    let trimmed = raw.trim();
    let inner = trimmed.strip_prefix('<')?.strip_suffix('>')?.trim();
    let (is_open, name) = match inner.strip_prefix('/') {
        Some(rest) => (false, rest.trim()),
        None => (true, inner),
    };
    let tag = if name.eq_ignore_ascii_case("sub") {
        InlineHtmlTag::Sub
    } else if name.eq_ignore_ascii_case("sup") {
        InlineHtmlTag::Sup
    } else if name.eq_ignore_ascii_case("kbd") {
        InlineHtmlTag::Kbd
    } else {
        return None;
    };
    Some((tag, is_open))
}

fn escape_prose_backticks(s: &str) -> String {
    if !s.contains('`') {
        return s.to_string();
    }
    // IBM Plex Sans has a legacy -570 GPOS kern pair between vowels and ASCII
    // grave accent (`), which pulls ` onto the preceding vowel (e.g. `codè`).
    // Inserting a zero-width Word Joiner (U+2060) before ` breaks the kern pair
    // while keeping ` attached to the preceding character across line wraps.
    let mut out = String::with_capacity(s.len() + 6);
    let mut prev: Option<char> = None;
    for ch in s.chars() {
        if ch == '`' && prev.is_some_and(|p| !p.is_whitespace()) {
            out.push('\u{2060}');
        }
        out.push(ch);
        prev = Some(ch);
    }
    out
}

fn render_text_with_autolinks(text: &str, max_tok: usize, allow_links: bool) -> String {
    let text = escape_prose_backticks(text);
    let text = text.as_str();
    if !allow_links || (!text.contains("http://") && !text.contains("https://")) {
        let wrappable = insert_soft_breaks(text, max_tok);
        return format!("#{};", typst_str(&wrappable));
    }

    let mut out = String::new();
    let mut cursor = 0usize;

    while cursor < text.len() {
        let rest = &text[cursor..];
        let next_http = rest.find("http://");
        let next_https = rest.find("https://");
        let rel = match (next_http, next_https) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => break,
        };
        let url_start = cursor + rel;

        // Only autolink when preceded by start-of-string or a safe boundary character
        let valid_boundary = if url_start == 0 {
            true
        } else {
            let prev = text[..url_start].chars().next_back().unwrap();
            prev.is_whitespace() || matches!(prev, '(' | '[' | '{' | '<' | '"' | '\'' | '—' | '–')
        };

        if !valid_boundary {
            let skip_end = url_start + 7; // past "http://"
            let chunk = &text[cursor..skip_end.min(text.len())];
            out.push_str(&format!(
                "#{};",
                typst_str(&insert_soft_breaks(chunk, max_tok))
            ));
            cursor = skip_end.min(text.len());
            continue;
        }

        let mut url_end = url_start;
        for (offset, ch) in text[url_start..].char_indices() {
            if ch.is_whitespace() || matches!(ch, '<' | '>' | '"' | '\'') {
                break;
            }
            url_end = url_start + offset + ch.len_utf8();
        }

        let raw_url = &text[url_start..url_end];
        let trimmed_url = trim_url_trailing_punct(raw_url);
        let actual_end = url_start + trimmed_url.len();

        if is_valid_typst_url(trimmed_url) {
            if url_start > cursor {
                let prefix = &text[cursor..url_start];
                out.push_str(&format!(
                    "#{};",
                    typst_str(&insert_soft_breaks(prefix, max_tok))
                ));
            }
            let display = insert_soft_breaks(trimmed_url, max_tok);
            out.push_str(&format!(
                "#link({})[#{};];",
                typst_str(trimmed_url),
                typst_str(&display)
            ));
            cursor = actual_end;
        } else {
            let chunk = &text[cursor..url_end];
            out.push_str(&format!(
                "#{};",
                typst_str(&insert_soft_breaks(chunk, max_tok))
            ));
            cursor = url_end;
        }
    }

    if cursor < text.len() {
        let tail = &text[cursor..];
        out.push_str(&format!(
            "#{};",
            typst_str(&insert_soft_breaks(tail, max_tok))
        ));
    }

    out
}

fn trim_url_trailing_punct(mut url: &str) -> &str {
    while let Some(last) = url.chars().next_back() {
        if matches!(last, '.' | ',' | ';' | ':' | '!' | '?' | '*' | '_' | '~') {
            url = &url[..url.len() - last.len_utf8()];
        } else if last == ')' {
            let opens = url.chars().filter(|&c| c == '(').count();
            let closes = url.chars().filter(|&c| c == ')').count();
            if closes > opens {
                url = &url[..url.len() - 1];
            } else {
                break;
            }
        } else if last == ']' {
            let opens = url.chars().filter(|&c| c == '[').count();
            let closes = url.chars().filter(|&c| c == ']').count();
            if closes > opens {
                url = &url[..url.len() - 1];
            } else {
                break;
            }
        } else if last == '}' {
            let opens = url.chars().filter(|&c| c == '{').count();
            let closes = url.chars().filter(|&c| c == '}').count();
            if closes > opens {
                url = &url[..url.len() - 1];
            } else {
                break;
            }
        } else {
            break;
        }
    }
    url
}

fn render_list(
    kind: ListKind,
    items: Vec<ListItem>,
    nested: bool,
    tight: bool,
    ordered_depth: usize,
    bullet_depth: usize,
) -> String {
    let lead = if nested { "" } else { "\n" };
    let trail = if nested { ";\n" } else { ";\n\n" };
    let has_tasks = items.iter().any(|item| item.task.is_some());
    if has_tasks {
        let mut out = format!("{lead}#mdtasklist(nested: {nested}, tight: {tight},\n");
        for item in items {
            match item.task {
                Some(checked) => {
                    out.push_str(&format!("  [#taskitem({checked})[{}]],\n", item.content));
                }
                None => {
                    out.push_str(&format!("  [#taskplain[{}]],\n", item.content));
                }
            }
        }
        out.push(')');
        out.push_str(trail);
        out
    } else {
        let mut out = match kind {
            ListKind::Ordered(start) => {
                let start_num = start.unwrap_or(1);
                format!(
                    "{lead}#mdenum({ordered_depth}, start: {start_num}, nested: {nested}, tight: {tight},\n"
                )
            }
            ListKind::Bullet => {
                format!("{lead}#mdlist({bullet_depth}, nested: {nested}, tight: {tight},\n")
            }
        };
        for item in items {
            out.push_str(&format!("  [{}],\n", item.content));
        }
        out.push(')');
        out.push_str(trail);
        out
    }
}

fn callout_kind_name(kind: BlockQuoteKind) -> &'static str {
    match kind {
        BlockQuoteKind::Note => "note",
        BlockQuoteKind::Tip => "tip",
        BlockQuoteKind::Important => "important",
        BlockQuoteKind::Warning => "warning",
        BlockQuoteKind::Caution => "caution",
    }
}

fn parse_fence_lang(info: &str) -> Option<String> {
    info.split(|c: char| c.is_whitespace() || c == ',')
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn slugify_heading(text: &str) -> String {
    let mut slug = String::new();
    for ch in text.trim().chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                slug.push(lower);
            }
        } else if ch == '-' || ch == '_' {
            slug.push(ch);
        } else if ch.is_whitespace() {
            slug.push('-');
        }
    }
    slug
}

fn resolve_heading_anchor(url: &str, heading_slugs: &HashMap<String, usize>) -> Option<usize> {
    let fragment = url.strip_prefix('#')?;
    if fragment.is_empty() {
        return None;
    }
    let decoded = percent_decode(fragment);
    let lowered = decoded.to_lowercase();
    if let Some(&idx) = heading_slugs.get(&lowered) {
        return Some(idx);
    }
    let normalized = slugify_heading(&decoded);
    heading_slugs.get(&normalized).copied()
}

fn decode_local_image_path(raw: &str) -> String {
    percent_decode(raw).replace('\\', "/")
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| input.to_string())
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn max_token_for_context(table: &Option<TableState>, outside_max: usize) -> usize {
    let Some(t) = table.as_ref() else {
        return outside_max;
    };
    if t.current_cell.is_none() {
        return outside_max;
    }
    match t.alignments.len() {
        0..=5 => 20,
        6..=8 => 14,
        _ => 10,
    }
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
            Container::Item { buf, .. }
            | Container::BlockQuote { buf, .. }
            | Container::FootnoteDef { buf, .. } => {
                buf.push_str(text);
                return;
            }
            Container::List { .. } => {}
        }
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
        assert!(out.contains("#heading(level: 1)[#\"Title\";]<md-h-0>"));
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
    fn converts_paired_sub_sup_kbd_and_preserves_unpaired_html() {
        let out = convert("H<sub>2</sub>O, E = mc<sup>2</sup>, <kbd>Ctrl+C</kbd>, stray <sub>.");
        assert!(out.contains("#sub[#\"2\";];"));
        assert!(out.contains("#super[#\"2\";];"));
        assert!(out.contains("#mdkbd[#\"Ctrl+C\";];"));
        assert!(out.contains("#\"<sub>\";"));
    }

    #[test]
    fn autolinks_bare_http_and_https_urls_with_trailing_punctuation() {
        let out = convert(
            "Visit https://markdownguide.org. Also (https://en.wikipedia.org/wiki/Rust_(lang)).",
        );
        assert!(
            out.contains("#link(\"https://markdownguide.org\")[#\"https://markdownguide.org\";];")
        );
        assert!(out.contains("#link(\"https://en.wikipedia.org/wiki/Rust_(lang)\")["));
    }

    #[test]
    fn converts_inline_and_display_latex_math_while_preserving_currency() {
        let out = convert(
            "Price is $100 and $200. Formula: $e^{i\\pi} + 1 = 0$.\n\n$$\n\\sqrt{\\pi}\n$$\n",
        );
        assert!(out.contains("$100 and $"));
        assert!(out.contains("$e^(i pi) + 1 = 0$"));
        assert!(out.contains("$ sqrt(pi) $"));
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
    fn local_images_do_not_force_full_width_and_decode_percent_paths() {
        let out = convert("![Icon](my%20small%20icon.png)");
        assert!(out.contains("image(\"my small icon.png\")"));
        assert!(!out.contains("width: 100%"));
    }

    #[test]
    fn fenced_code_blocks_resolve_language_labels_and_omit_unknown() {
        let out = convert("```rust,ignore\nfn main() {}\n```\n");
        assert!(out.contains("#codeblock(\"fn main() {}\", lang: \"rs\", label: \"RUST\");"));

        let short = convert("```py\nprint(1)\n```\n");
        assert!(short.contains("#codeblock(\"print(1)\", lang: \"py\", label: \"PYTHON\");"));

        let csharp = convert("```csharp\nvar x = 1;\n```\n");
        assert!(csharp.contains("#codeblock(\"var x = 1;\", lang: \"cs\", label: \"C#\");"));

        let pwsh = convert("```ps1\nGet-ChildItem\n```\n");
        assert!(pwsh.contains("#codeblock(\"Get-ChildItem\", label: \"POWERSHELL\");"));
        assert!(!pwsh.contains("lang:"));

        let plain = convert("```\nplain text\n```\n");
        assert!(plain.contains("#codeblock(\"plain text\");"));
        assert!(!plain.contains("lang:"));
        assert!(!plain.contains("label:"));

        let unknown = convert("```unknownlang\nfoo\n```\n");
        assert!(unknown.contains("#codeblock(\"foo\");"));
        assert!(!unknown.contains("label:"));

        let txt = convert("```txt\nhello\n```\n");
        assert!(txt.contains("#codeblock(\"hello\");"));
        assert!(!txt.contains("label:"));
    }

    #[test]
    fn renders_github_callouts_and_regular_quotes() {
        let md = "> [!WARNING]\n> Do not run as root.\n\n> Plain quote.\n";
        let out = convert(md);
        assert!(out.contains("#mdcallout(\"warning\")["));
        assert!(out.contains("#mdquote["));
    }

    #[test]
    fn strips_yaml_frontmatter_but_preserves_horizontal_rules() {
        let md = "---\ntitle: Secret Report\nauthor: Alice\n---\n\n# Body\n\n---\n\nAfter rule.\n";
        let out = convert(md);
        assert!(!out.contains("Secret Report"));
        assert!(!out.contains("Alice"));
        assert!(out.contains("#heading(level: 1)[#\"Body\";]<md-h-0>"));
        assert!(out.contains("#mdrule();"));
    }

    #[test]
    fn resolves_internal_heading_anchors_and_deduplicates_slugs() {
        let md = "# Overview\n\n## Details\n\n## Details\n\n\
                  [One](#overview) [Two](#details) [Three](#details-1) [Missing](#nope)\n";
        let out = convert(md);
        assert!(out.contains("#link(<md-h-0>)[#\"One\";];"));
        assert!(out.contains("#link(<md-h-1>)[#\"Two\";];"));
        assert!(out.contains("#link(<md-h-2>)[#\"Three\";];"));
        assert!(!out.contains("#link(<md-h-3>)"));
        assert!(out.contains("#\"Missing\";"));
    }

    #[test]
    fn renders_footnotes_with_deduplicated_references() {
        let md = "First[^a] and again[^a], then second[^b], plus missing[^c].\n\n\
                  [^b]: Second note.\n[^a]: First note.\n";
        let out = convert(md);
        assert_eq!(out.matches("#mdfnref(<md-fn-1>, 1);").count(), 2);
        assert_eq!(out.matches("#mdfnref(<md-fn-2>, 2);").count(), 1);
        assert!(out.contains("#mdfootnotes(\n"));
        assert!(out.contains("[#metadata(none)<md-fn-1>#\"First note.\";],"));
        assert!(out.contains("[#metadata(none)<md-fn-2>#\"Second note.\";],"));
        assert!(!out.contains("<md-fn-3>"));
    }

    #[test]
    fn ignores_unused_footnote_chains_and_handles_cycles_and_early_defs() {
        let md = "[^a]: Defined early, references [^b].\n\
                  [^b]: Loops back to [^a].\n\
                  [^unused]: Never referenced, points to [^ghost].\n\
                  [^ghost]: Should not appear.\n\n\
                  Body references [^a].\n";
        let out = convert(md);
        assert!(out.contains("Body references \";#mdfnref(<md-fn-1>, 1);"));
        assert!(out.contains("[#metadata(none)<md-fn-1>#\"Defined early, references \";#mdfnref(<md-fn-2>, 2);#\".\";],"));
        assert!(out.contains(
            "[#metadata(none)<md-fn-2>#\"Loops back to \";#mdfnref(<md-fn-1>, 1);#\".\";],"
        ));
        assert!(!out.contains("Should not appear"));
        assert!(!out.contains("<md-fn-3>"));
    }

    #[test]
    fn renders_task_lists_without_double_bullets() {
        let md = "- [x] Done\n- [ ] Todo\n";
        let out = convert(md);
        assert!(out.contains("#mdtasklist(nested: false, tight: true,"));
        assert!(out.contains("#taskitem(true)[#\"Done\";]"));
        assert!(out.contains("#taskitem(false)[#\"Todo\";]"));
        assert!(!out.contains('☑'));
        assert!(!out.contains('☐'));
    }

    #[test]
    fn tracks_nested_list_and_enum_depths_and_tightness() {
        let md = "1. Outer\n   - Bullet 0\n     1. Inner ordered\n        - Bullet 1\n\n\
                  - Loose one\n\n- Loose two\n";
        let out = convert(md);
        assert!(out.contains("#mdenum(0, start: 1, nested: false, tight: true,"));
        assert!(out.contains("#mdlist(0, nested: true, tight: true,"));
        assert!(out.contains("#mdenum(1, start: 1, nested: true, tight: true,"));
        assert!(out.contains("#mdlist(1, nested: true, tight: true,"));
        assert!(out.contains("#mdlist(0, nested: false, tight: false,"));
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

    #[test]
    fn adapts_table_wrapping_for_wide_tables() {
        let md = "| C1 | C2 | C3 | C4 | C5 | C6 | C7 | C8 | C9 | C10 |\n\
                  | - | - | - | - | - | - | - | - | - | - |\n\
                  | a | b | c | d | e | f | g | h | i | abcdefghijklmno |\n";
        let out = convert(md);
        assert!(out.contains("#mdtable(10, table("));
        assert!(
            out.contains("abcde\u{200B}fghij\u{200B}klmno\u{200B}"),
            "expected tighter 5-char chunking in 10-column table, got: {out}"
        );
    }
}
