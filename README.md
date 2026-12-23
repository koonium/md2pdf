# md2pdf

A single-binary, OS-independent Rust CLI that converts Markdown into clean, single-page, metadata-free PDFs—with zero external dependencies.

No headless Chrome, no Pandoc, no Python, no LaTeX. Powered by an embedded Typst engine compiled directly into the executable.

## Features

- **All-in-one binary:** Runs identically on Windows, macOS, and Linux with nothing else installed. Static **Inter** and **JetBrains Mono** fonts are bundled directly into the executable for consistent primary typography everywhere, with automatic OS font fallback for Emoji, CJK, and Arabic scripts.
- **Continuous single-page output (with optional pagination):** Uses native auto-height layout by default so your PDF ends cleanly below your last line of text—no awkward mid-code-block page splits and no trailing whitespace. Pass `--paginated` (with optional `--page-size a4|letter`) for multi-page documents with page numbers, non-orphaned headings, and repeating table headers.
- **Privacy by default:** Strips `Creator`, `Producer`, `Author`, and XMP metadata from the generated PDF.
- **Built for technical reports & advisories:** Native syntax highlighting with language badges and hanging-indent code wrapping, LaTeX inline & display math (`$...$` / `$$...$$`, currency-safe), GitHub-style callouts (`[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, `[!CAUTION]`), bare URL autolinks, inline `<sub>`/`<sup>`/`<kbd>`, tabular-numeral zebra-striped tables with adaptive density for wide tables, footnotes, clickable internal heading anchors, crisp vector task lists, YAML frontmatter stripping, and automatic line wrapping for long URLs, CLI commands, and SHA-256 hashes.
- **Safe overwrite protection:** Prompts `[y/N]` before replacing an existing destination PDF (bypass with `-y`).

## Installation

```bash
git clone https://github.com/koonium/md2pdf.git
cd md2pdf
cargo install --path .
```

Static `.ttf` files for **Inter** and **JetBrains Mono** (SIL OFL 1.1) are bundled in `assets/fonts/` and embedded automatically by `build.rs`. You can add or replace `.ttf`/`.otf` files in `assets/fonts/` before building to customize fonts.

## Usage

```bash
# Convert to a single continuous page (outputs report.pdf)
md2pdf report.md

# Custom output filename
md2pdf report.md -o advisory.pdf

# Overwrite an existing PDF without prompting
md2pdf report.md -y

# Optionally set PDF Author metadata (blank by default)
md2pdf report.md --author "Your Handle"

# Split long documents into paginated A4 or US Letter pages (with page numbers & repeating table headers)
md2pdf report.md --paginated
md2pdf report.md --paginated --page-size letter
```

## License

MIT