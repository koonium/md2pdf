# md2pdf

A single-binary, OS-independent Rust CLI that converts Markdown into clean, single-page, metadata-free PDFs—with zero external dependencies.

No headless Chrome, no Pandoc, no Python, no LaTeX. Powered by an embedded Typst engine compiled directly into the executable.

## Features

- **All-in-one binary:** Runs identically on Windows, macOS, and Linux with nothing else installed.
- **Continuous single-page output:** Uses native auto-height layout so your PDF ends cleanly below your last line of text—no awkward mid-code-block page splits and no trailing whitespace.
- **Privacy by default:** Strips `Creator`, `Producer`, `Author`, and XMP metadata from the generated PDF.
- **Built for technical reports & advisories:** Crisp typography, shaded code blocks with accent borders, clean tables, and automatic line wrapping for long URLs, CLI commands, and SHA-256 hashes.
- **Safe overwrite protection:** Prompts `[y/N]` before replacing an existing destination PDF (bypass with `-y`).

## Installation

```bash
git clone https://github.com/koonium/md2pdf.git
cd md2pdf
cargo install --path .
```

*(Optional, recommended for identical sans-serif + monospace rendering across all OSes)*: Place static `.ttf` files for **Inter** (`Regular`, `Bold`, `Italic`, `BoldItalic`) and **JetBrains Mono** (`Regular`, `Bold`) inside `assets/fonts/` before building. `build.rs` embeds them directly into the binary.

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
```

## License

MIT