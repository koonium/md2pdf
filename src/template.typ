#set page(width: 210mm, height: auto, margin: (x: 16mm, y: 18mm))

#let sans-fonts = ("Inter", "Liberation Sans", "DejaVu Sans", "Libertinus Serif")
#let mono-fonts = ("JetBrains Mono", "IBM Plex Mono", "DejaVu Sans Mono")

#set text(
  font: sans-fonts,
  size: 9.8pt,
  fill: rgb("#1f2937"),
)

#set par(
  leading: 0.68em,
  spacing: 1.35em,
)

#set list(indent: 6pt, body-indent: 6pt, spacing: 1.05em)
#set enum(indent: 6pt, body-indent: 6pt, spacing: 1.05em)
#show list: set block(above: 0.9em, below: 1.35em)
#show enum: set block(above: 0.9em, below: 1.35em)

// Headings (tighter line-height so wrapped titles stay compact)
#show heading: set par(leading: 0.50em)

#show heading.where(level: 1): it => block(
  width: 100%,
  above: 18pt,
  below: 14pt,
  stroke: (bottom: 2pt + rgb("#1f2937")),
  inset: (bottom: 8pt),
  text(size: 16pt, weight: "bold", fill: rgb("#111827"), it.body),
)

#show heading.where(level: 2): it => block(
  width: 100%,
  above: 20pt,
  below: 10pt,
  stroke: (bottom: 0.8pt + rgb("#d1d5db")),
  inset: (bottom: 4pt),
  text(size: 12.5pt, weight: "bold", fill: rgb("#111827"), it.body),
)

#show heading.where(level: 3): it => block(
  width: 100%,
  above: 15pt,
  below: 9pt,
  text(size: 10.5pt, weight: "bold", fill: rgb("#1f2937"), it.body),
)

#show heading.where(level: 4): it => block(
  width: 100%,
  above: 12pt,
  below: 8pt,
  text(size: 9.8pt, weight: "bold", fill: rgb("#374151"), it.body),
)

#show heading.where(level: 5): it => block(
  width: 100%,
  above: 10pt,
  below: 6pt,
  text(size: 9.2pt, weight: "bold", fill: rgb("#4b5563"), it.body),
)

#show heading.where(level: 6): it => block(
  width: 100%,
  above: 9pt,
  below: 5pt,
  text(size: 8.8pt, weight: "bold", fill: rgb("#6b7280"), it.body),
)

// Inline code inside headings (matches heading scale, no gray chip)
#let hcode(s) = text(font: mono-fonts, size: 0.92em, ligatures: false, s)

// Inline code in body text (highlight preserves uniform line spacing and wraps cleanly)
#let icode(s) = highlight(
  fill: rgb("#eaecef"),
  radius: 2.5pt,
  extent: 1.5pt,
  top-edge: 0.92em,
  bottom-edge: -0.25em,
  text(font: mono-fonts, size: 0.88em, fill: rgb("#111827"), ligatures: false, s),
)

// Code blocks (verbatim raw text — never parsed as Typst markup)
#set raw(tab-size: 4)
#show raw.where(block: true): set text(
  font: mono-fonts,
  size: 8.2pt,
  fill: rgb("#111827"),
  ligatures: false,
)
#show raw.where(block: true): set par(leading: 0.65em)

#let codeblock(body) = block(
  width: 100%,
  fill: rgb("#f8fafc"),
  stroke: (left: 3pt + rgb("#334155"), rest: 0.75pt + rgb("#cbd5e1")),
  radius: 4pt,
  inset: (x: 11pt, y: 9pt),
  above: 10pt,
  below: 13pt,
  raw(body, block: true),
)

// Blockquotes
#let mdquote(body) = block(
  width: 100%,
  fill: rgb("#f9fafb"),
  stroke: (left: 3pt + rgb("#9ca3af")),
  inset: (left: 10pt, right: 8pt, y: 7pt),
  above: 10pt,
  below: 12pt,
  text(fill: rgb("#374151"), body),
)

// Horizontal rules
#let mdrule() = block(
  above: 14pt,
  below: 14pt,
  line(length: 100%, stroke: 0.75pt + rgb("#e5e7eb")),
)

// Tables
#set table(
  inset: (x: 8pt, y: 6pt),
  stroke: 0.75pt + rgb("#cbd5e1"),
  fill: (_, y) => if y == 0 { rgb("#f1f5f9") } else { none },
)
#show table.cell.where(y: 0): set text(weight: "semibold", fill: rgb("#0f172a"))
#show table: set text(size: 9pt)
#show table: set par(leading: 0.58em, spacing: 0.9em)

// Links
#show link: set text(fill: rgb("#1d4ed8"))