mod latex_math;
mod md_to_typst;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Parser, ValueEnum};
use typst_as_lib::typst_kit_options::TypstKitFontOptions;
use typst_as_lib::TypstEngine;
use typst_pdf::PdfOptions;

include!(concat!(env!("OUT_DIR"), "/embedded_fonts.rs"));

const TEMPLATE_TYP: &str = include_str!("template.typ");

/// Adobe Acrobat / ISO 32000-1 single-page coordinate limit (200 inches).
const MAX_COMPATIBLE_SINGLE_PAGE_PT: f64 = 14_400.0;

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
enum PageSize {
    #[default]
    A4,
    Letter,
}

#[derive(Clone, Copy, Debug, Default)]
struct RenderOptions<'a> {
    author: Option<&'a str>,
    paginated: bool,
    page_size: PageSize,
}

#[derive(Parser)]
#[command(
    name = "md2pdf",
    version,
    about = "Zero-dependency Markdown to clean, single-page, metadata-free PDF"
)]
struct Cli {
    /// Input Markdown file
    input: PathBuf,

    /// Output PDF path (defaults to <input>.pdf)
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Overwrite existing output file without prompting
    #[arg(short = 'y', long)]
    yes: bool,

    /// Optional author metadata (left blank by default)
    #[arg(long)]
    author: Option<String>,

    /// Split output across standard pages with page numbers and repeating table headers
    #[arg(long)]
    paginated: bool,

    /// Page size/width (a4 or letter)
    #[arg(long, value_enum, default_value_t = PageSize::A4)]
    page_size: PageSize,

    /// Dump generated Typst source to stdout for debugging
    #[arg(long)]
    dump_typst: bool,
}

fn confirm_overwrite(path: &Path) -> Result<bool> {
    print!(
        "File '{}' already exists. Replace it? [y/N]: ",
        path.display()
    );
    io::stdout().flush()?;

    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

fn encode_pdf_text_string(text: &str) -> lopdf::Object {
    if text.is_ascii() {
        lopdf::Object::String(text.as_bytes().to_vec(), lopdf::StringFormat::Literal)
    } else {
        let mut bytes = Vec::with_capacity(2 + text.len() * 2);
        bytes.extend_from_slice(&[0xFE, 0xFF]);
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(&unit.to_be_bytes());
        }
        lopdf::Object::String(bytes, lopdf::StringFormat::Hexadecimal)
    }
}

fn strip_metadata(pdf_bytes: &[u8], author: Option<&str>) -> Result<Vec<u8>> {
    let mut doc = lopdf::Document::load_mem(pdf_bytes)?;

    doc.trailer.remove(b"Info");
    if let Ok(catalog) = doc.catalog_mut() {
        catalog.remove(b"Metadata");
    }

    if let Some(name) = author.filter(|s| !s.is_empty()) {
        let mut info = lopdf::Dictionary::new();
        info.set("Author", encode_pdf_text_string(name));
        let info_id = doc.add_object(info);
        doc.trailer.set("Info", info_id);
    }

    doc.prune_objects();

    let mut clean = Vec::new();
    doc.save_to(&mut clean)?;
    Ok(clean)
}

fn page_setup_override(paginated: bool, page_size: PageSize) -> &'static str {
    match (paginated, page_size) {
        (false, PageSize::A4) => "",
        (false, PageSize::Letter) => {
            "#set page(width: 215.9mm, height: auto, margin: (x: 18mm, y: 18mm))\n"
        }
        (true, PageSize::A4) => {
            "#set page(\n  width: 210mm,\n  height: 297mm,\n  margin: (x: 18mm, y: 20mm),\n  footer: align(center, context text(size: 8pt, fill: rgb(\"#64748b\"), counter(page).display(\"1 / 1\", both: true))),\n)\n"
        }
        (true, PageSize::Letter) => {
            "#set page(\n  width: 215.9mm,\n  height: 279.4mm,\n  margin: (x: 18mm, y: 20mm),\n  footer: align(center, context text(size: 8pt, fill: rgb(\"#64748b\"), counter(page).display(\"1 / 1\", both: true))),\n)\n"
        }
    }
}

fn build_typst_source(markdown: &str, opts: RenderOptions<'_>) -> String {
    let page_cfg = page_setup_override(opts.paginated, opts.page_size);
    let body_typ = md_to_typst::convert(markdown);
    format!("{TEMPLATE_TYP}\n{page_cfg}{body_typ}")
}

fn render_pdf(markdown: &str, base_dir: &Path, opts: RenderOptions<'_>) -> Result<Vec<u8>> {
    let full_source = build_typst_source(markdown, opts);

    // Load bundled custom fonts first (if present in assets/fonts/), then Typst's built-in fonts
    let mut fonts: Vec<&'static [u8]> = Vec::new();
    fonts.extend_from_slice(CUSTOM_FONTS);
    fonts.extend(typst_assets::fonts());

    let engine = TypstEngine::builder()
        .main_file(full_source)
        .fonts(fonts)
        .search_fonts_with(TypstKitFontOptions::new().include_system_fonts(true))
        .with_file_system_resolver(base_dir)
        .build();

    let doc = engine
        .compile()
        .output
        .map_err(|err| anyhow::anyhow!("Typst compilation failed: {err}"))?;

    let raw_pdf = typst_pdf::pdf(&doc, &PdfOptions::default())
        .map_err(|errs| anyhow::anyhow!("PDF export failed: {errs:?}"))?;

    strip_metadata(&raw_pdf, opts.author)
}

fn first_page_height_pt(pdf_bytes: &[u8]) -> Option<f64> {
    let doc = lopdf::Document::load_mem(pdf_bytes).ok()?;
    let (_, page_id) = doc.get_pages().into_iter().next()?;
    let page = doc.get_dictionary(page_id).ok()?;
    let mbox = page.get(b"MediaBox").ok()?.as_array().ok()?;
    if mbox.len() != 4 {
        return None;
    }
    let y0 = pdf_num(&mbox[1])?;
    let y1 = pdf_num(&mbox[3])?;
    Some((y1 - y0).abs())
}

fn pdf_num(obj: &lopdf::Object) -> Option<f64> {
    match obj {
        lopdf::Object::Integer(i) => Some(*i as f64),
        lopdf::Object::Real(r) => Some(*r as f64),
        _ => None,
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let input_abs = fs::canonicalize(&cli.input)
        .with_context(|| format!("File not found: {}", cli.input.display()))?;
    let output = cli
        .output
        .unwrap_or_else(|| cli.input.with_extension("pdf"));

    if !cli.dump_typst && !cli.yes && output.exists() && !confirm_overwrite(&output)? {
        println!("Aborted.");
        return Ok(());
    }

    let markdown = fs::read_to_string(&input_abs)
        .with_context(|| format!("Failed to read {}", cli.input.display()))?;

    let opts = RenderOptions {
        author: cli.author.as_deref(),
        paginated: cli.paginated,
        page_size: cli.page_size,
    };

    if cli.dump_typst {
        print!("{}", build_typst_source(&markdown, opts));
        return Ok(());
    }

    let base_dir = input_abs.parent().unwrap_or_else(|| Path::new("."));
    let clean_pdf = render_pdf(&markdown, base_dir, opts)?;

    if !cli.paginated {
        if let Some(height) = first_page_height_pt(&clean_pdf) {
            if height > MAX_COMPATIBLE_SINGLE_PAGE_PT {
                eprintln!(
                    "Warning: single-page height ({height:.0} pt) exceeds the 14,400 pt (200 in) limit enforced by Adobe Acrobat. Re-run with --paginated for broad PDF viewer compatibility."
                );
            }
        }
    }

    fs::write(&output, clean_pdf)
        .with_context(|| format!("Failed to write {}", output.display()))?;

    println!("Saved {}", output.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_opts() -> RenderOptions<'static> {
        RenderOptions::default()
    }

    #[test]
    fn renders_clean_single_page_metadata_free_pdf() {
        let md = "# Report\n\nHello **world** with `code`.\n\n- item 1\n- item 2\n";
        let pdf = render_pdf(md, Path::new("."), default_opts()).expect("PDF render failed");

        let doc = lopdf::Document::load_mem(&pdf).expect("valid PDF");
        assert_eq!(doc.get_pages().len(), 1, "expected single continuous page");
        assert!(
            doc.trailer.get(b"Info").is_err(),
            "Info dict should be stripped"
        );
        let catalog = doc.catalog().expect("catalog");
        assert!(
            catalog.get(b"Metadata").is_err(),
            "XMP Metadata should be stripped"
        );
    }

    #[test]
    fn renders_paginated_multi_page_pdf_with_repeating_table_headers() {
        let mut md =
            String::from("# Paginated Audit\n\n| # | Item | Details |\n| -: | --- | --- |\n");
        for i in 1..=80 {
            md.push_str(&format!(
                "| {i} | CVE-2026-{i:04} | Verification row number {i} for pagination. |\n"
            ));
        }
        let opts = RenderOptions {
            paginated: true,
            page_size: PageSize::A4,
            ..default_opts()
        };
        let pdf = render_pdf(&md, Path::new("."), opts).expect("paginated PDF render failed");
        let doc = lopdf::Document::load_mem(&pdf).expect("valid PDF");
        assert!(
            doc.get_pages().len() >= 2,
            "expected multi-page output in --paginated mode"
        );
        let h = first_page_height_pt(&pdf).expect("page height");
        assert!(
            (h - 841.89).abs() < 2.0,
            "expected A4 height (~841.89pt), got {h}"
        );
    }

    #[test]
    fn renders_empty_and_whitespace_documents() {
        for md in ["", "   \n\t\n  "] {
            let pdf =
                render_pdf(md, Path::new("."), default_opts()).expect("empty PDF render failed");
            let doc = lopdf::Document::load_mem(&pdf).expect("valid PDF");
            assert_eq!(doc.get_pages().len(), 1);
        }
    }

    #[test]
    fn encodes_ascii_and_unicode_author_metadata() {
        let ascii_opts = RenderOptions {
            author: Some("koonium"),
            ..default_opts()
        };
        let ascii_pdf = render_pdf("# Hi", Path::new("."), ascii_opts).expect("ASCII author");
        let doc = lopdf::Document::load_mem(&ascii_pdf).expect("valid PDF");
        let info_id = doc.trailer.get(b"Info").unwrap().as_reference().unwrap();
        let info = doc.get_dictionary(info_id).unwrap();
        let author = info.get(b"Author").unwrap().as_str().unwrap();
        assert_eq!(author, b"koonium");

        let utf8_opts = RenderOptions {
            author: Some("José García"),
            ..default_opts()
        };
        let utf8_pdf = render_pdf("# Hi", Path::new("."), utf8_opts).expect("UTF-8 author");
        let doc = lopdf::Document::load_mem(&utf8_pdf).expect("valid PDF");
        let info_id = doc.trailer.get(b"Info").unwrap().as_reference().unwrap();
        let info = doc.get_dictionary(info_id).unwrap();
        let author_bytes = info.get(b"Author").unwrap().as_str().unwrap();
        assert_eq!(&author_bytes[..2], &[0xFE, 0xFF], "expected UTF-16BE BOM");
        let units: Vec<u16> = author_bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_be_bytes(c))
            .collect();
        assert_eq!(String::from_utf16(&units).unwrap(), "José García");
    }

    #[test]
    fn embeds_vendored_inter_and_jetbrains_mono_fonts() {
        assert!(
            CUSTOM_FONTS.len() >= 9,
            "expected vendored Inter + JetBrains Mono fonts in assets/fonts/"
        );
        let md = "# Heading\n\nBody text with `inline_code`.\n\n```rust\nlet x = 1;\n```\n";
        let pdf = render_pdf(md, Path::new("."), default_opts()).expect("PDF render failed");
        let raw = String::from_utf8_lossy(&pdf);
        assert!(raw.contains("Inter"), "expected Inter font embedded in PDF");
        assert!(
            raw.contains("JetBrainsMono"),
            "expected JetBrainsMono font embedded in PDF"
        );
    }

    #[test]
    fn compiles_all_markdown_edge_cases_without_error() {
        let md = "\u{FEFF}---\ntitle: Internal Advisory\ndate: 2026-12-23\n---\n\n\
                  # H1 with `code`\n\
                  ## H2\n### H3\n#### H4\n##### H5\n###### H6\n\n\
                  Jump to [H2](#h2), [duplicate](#h2-1), or [missing](#nope).\n\n\
                  ## H2\n\n\
                  <!-- hidden comment -->\n\n\
                  <!--\nmulti-line\ncomment\n-->\n\n\
                  Text with #hash $100 $200 @at [br] {cu} \\slash\\ and footnotes[^1][^1][^2][^missing].\n\n\
                  > [!NOTE]\n> Helpful note.\n\n\
                  > [!TIP]\n> Useful tip.\n\n\
                  > [!IMPORTANT]\n> Key detail.\n\n\
                  > [!WARNING]\n> Watch out.\n\n\
                  > [!CAUTION]\n> Dangerous action.\n\n\
                  ![Remote badge](https://example.com/badge.svg)\n\
                  [![Linked badge](https://example.com/badge.svg)](https://example.com)\n\n\
                  5. Five\n6. Six\n\n\
                  0. Zero\n1. One\n\n\
                  - [x] Done task\n- [ ] Pending task\n  - [x] Nested checked\n- Regular mixed item\n\n\
                  > Quote\n>> Nested quote\n\n\
                  | A | B | C |\n| :--- | :---: | ---: |\n\
                  | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | \
                  e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 | \
                  a<br>b<br />c |\n\n\
                  ```rust\nfn main() { println!(\"#typst $x$\"); }\n```\n\n\
                  ```unknownlang\nraw fallback content\n```\n\n\
                  H<sub>2</sub>O, E = mc<sup>2</sup>, <kbd>Ctrl+C</kbd>, bare https://example.com.\n\n\
                  Math: $x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}$, $e^{i\\pi} + 1 = 0$, price $100 and $200.\n\n\
                  $$\n\\int_{-\\infty}^{\\infty} e^{-x^2} \\, dx = \\sqrt{\\pi}\n$$\n\n\
                  $$\n\\mathbf{A} = \\begin{pmatrix}\na_{11} & a_{12} \\\\\na_{21} & a_{22}\n\\end{pmatrix}\n$$\n\n\
                  [^1]: First footnote with `code` and [link](https://example.com).\n\
                  [^2]: Second footnote.\n";
        let pdf =
            render_pdf(md, Path::new("."), default_opts()).expect("edge cases failed to compile");
        let doc = lopdf::Document::load_mem(&pdf).expect("valid PDF");
        assert_eq!(doc.get_pages().len(), 1);
    }
}
