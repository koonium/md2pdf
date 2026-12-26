mod code_lang;
mod latex_math;
mod md_to_typst;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::Parser;
use typst_as_lib::typst_kit_options::TypstKitFontOptions;
use typst_as_lib::TypstEngine;
use typst_pdf::PdfOptions;

include!(concat!(env!("OUT_DIR"), "/embedded_fonts.rs"));

const TEMPLATE_TYP: &str = include_str!("template.typ");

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

fn build_typst_source(markdown: &str) -> String {
    let body_typ = md_to_typst::convert(markdown);
    format!("{TEMPLATE_TYP}\n{body_typ}")
}

fn render_pdf(markdown: &str, base_dir: &Path, author: Option<&str>) -> Result<Vec<u8>> {
    let full_source = build_typst_source(markdown);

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

    strip_metadata(&raw_pdf, author)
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

    if cli.dump_typst {
        print!("{}", build_typst_source(&markdown));
        return Ok(());
    }

    let base_dir = input_abs.parent().unwrap_or_else(|| Path::new("."));
    let clean_pdf = render_pdf(&markdown, base_dir, cli.author.as_deref())?;

    fs::write(&output, clean_pdf)
        .with_context(|| format!("Failed to write {}", output.display()))?;

    println!("Saved {}", output.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_clean_single_page_metadata_free_pdf() {
        let md = "# Report\n\nHello **world** with `code`.\n\n- item 1\n- item 2\n";
        let pdf = render_pdf(md, Path::new("."), None).expect("PDF render failed");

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
    fn renders_empty_and_whitespace_documents() {
        for md in ["", "   \n\t\n  "] {
            let pdf = render_pdf(md, Path::new("."), None).expect("empty PDF render failed");
            let doc = lopdf::Document::load_mem(&pdf).expect("valid PDF");
            assert_eq!(doc.get_pages().len(), 1);
        }
    }

    #[test]
    fn encodes_ascii_and_unicode_author_metadata() {
        let ascii_pdf = render_pdf("# Hi", Path::new("."), Some("koonium")).expect("ASCII author");
        let doc = lopdf::Document::load_mem(&ascii_pdf).expect("valid PDF");
        let info_id = doc.trailer.get(b"Info").unwrap().as_reference().unwrap();
        let info = doc.get_dictionary(info_id).unwrap();
        let author = info.get(b"Author").unwrap().as_str().unwrap();
        assert_eq!(author, b"koonium");

        let utf8_pdf =
            render_pdf("# Hi", Path::new("."), Some("José García")).expect("UTF-8 author");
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
    fn embeds_vendored_ibm_plex_fonts() {
        assert!(
            CUSTOM_FONTS.len() >= 10,
            "expected vendored IBM Plex Sans + IBM Plex Mono fonts in assets/fonts/"
        );
        let md = "# Heading\n\nBody text with `inline_code`.\n\n```rust\nlet x = 1;\n```\n";
        let pdf = render_pdf(md, Path::new("."), None).expect("PDF render failed");
        let raw = String::from_utf8_lossy(&pdf);
        assert!(
            raw.contains("IBMPlexSans"),
            "expected IBM Plex Sans font embedded in PDF"
        );
        assert!(
            raw.contains("IBMPlexMono"),
            "expected IBM Plex Mono font embedded in PDF"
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
                  1. Outer ordered\n   - Level 1 bullet\n     1. Nested alpha\n        - Level 2 bullet\n          1. Nested roman\n             - Level 3 bullet\n               - Level 4 bullet\n\n\
                  - [x] Done task\n- [ ] Pending task\n  - [x] Nested checked\n- Regular mixed item\n\n\
                  > Quote\n>> Nested quote\n\n\
                  | A | B | C |\n| :--- | :---: | ---: |\n\
                  | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | \
                  e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 | \
                  a<br>b<br />c |\n\n\
                  ```rust\nfn main() { println!(\"#typst $x$\"); }\n```\n\n\
                  ```rs\nlet short_alias = 1;\n```\n\n\
                  ```csharp\nvar cs = 1;\n```\n\n\
                  ```ps1\nGet-Date\n```\n\n\
                  ```txt\nplain text\n```\n\n\
                  ```unknownlang\nraw fallback content\n```\n\n\
                  H<sub>2</sub>O, E = mc<sup>2</sup>, <kbd>Ctrl+C</kbd>, bare https://example.com.\n\n\
                  Math: $x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}$, $e^{i\\pi} + 1 = 0$, price $100 and $200.\n\n\
                  $$\n\\int_{-\\infty}^{\\infty} e^{-x^2} \\, dx = \\sqrt{\\pi}\n$$\n\n\
                  $$\n\\mathbf{A} = \\begin{pmatrix}\na_{11} & a_{12} \\\\\na_{21} & a_{22}\n\\end{pmatrix}\n$$\n\n\
                  [^1]: First footnote with `code` and [link](https://example.com).\n\
                  [^2]: Second footnote.\n";
        let pdf = render_pdf(md, Path::new("."), None).expect("edge cases failed to compile");
        let doc = lopdf::Document::load_mem(&pdf).expect("valid PDF");
        assert_eq!(doc.get_pages().len(), 1);
    }

    #[test]
    fn compiles_footnote_edge_cases_into_single_page_pdf() {
        let md = "# Heading[^1]\n\n\
                  Body **bold[^2]** *italic[^3]* `code`[^4] $x^2$[^5] chain[^6] empty[^7] \
                  and multi-digit[^8][^9][^10].\n\n\
                  | H[^1] | V |\n| --- | --- |\n| cell[^2] | `tok`[^3] |\n\n\
                  > Quote[^4]\n\n\
                  > [!NOTE]\n> Callout[^5]\n\n\
                  [^1]: `inline_code` at start of line 1.\n\
                  [^2]: $\\frac{a+b}{c}$ at start of line 1.\n\
                  [^3]: Multi-paragraph footnote.\n\n    Second paragraph.\n\
                  [^4]:\n    ```rust\n    let x = 1;\n    ```\n\
                  [^5]:\n    - Nested list item\n\
                  [^6]: References [^sub].\n\
                  [^sub]: Chained footnote.\n\
                  [^7]:\n\
                  [^8]: Eight.\n\
                  [^9]: Nine.\n\
                  [^10]: Ten.\n\
                  [^unused]: Points to [^ghost].\n\
                  [^ghost]: Excluded.\n";
        let pdf =
            render_pdf(md, Path::new("."), None).expect("footnote edge cases failed to compile");
        let doc = lopdf::Document::load_mem(&pdf).expect("valid PDF");
        assert_eq!(doc.get_pages().len(), 1);
    }
}
