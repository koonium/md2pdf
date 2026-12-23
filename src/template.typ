#set page(width: 210mm, height: auto, margin: (x: 16mm, y: 18mm))

#let sans-fonts = ("Inter", "Inter 18pt", "Liberation Sans", "DejaVu Sans", "Libertinus Serif")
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
#let hcode(s) = text(font: mono-fonts, size: 0.92em, ligatures: false, features: (calt: 0), s)

// Inline code in body text (highlight preserves uniform line spacing and wraps cleanly)
#let icode(s) = highlight(
  fill: rgb("#eaecef"),
  radius: 2.5pt,
  extent: 1.5pt,
  top-edge: 0.92em,
  bottom-edge: -0.25em,
  text(
    font: mono-fonts,
    size: 0.88em,
    fill: rgb("#111827"),
    ligatures: false,
    features: (calt: 0),
    s,
  ),
)

// Code blocks (verbatim raw text with optional native Typst syntax highlighting)
#set raw(tab-size: 4)
#show raw.where(block: true): set text(
  font: mono-fonts,
  size: 8.2pt,
  fill: rgb("#111827"),
  ligatures: false,
  features: (calt: 0),
)
#show raw.where(block: true): set par(leading: 0.65em)

#let codeblock(body, lang: none) = block(
  width: 100%,
  fill: rgb("#f8fafc"),
  stroke: (left: 3pt + rgb("#334155"), rest: 0.75pt + rgb("#cbd5e1")),
  radius: 4pt,
  inset: (x: 11pt, y: 9pt),
  above: 10pt,
  below: 13pt,
  raw(body, block: true, lang: lang),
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

// GitHub-style callouts / alerts
#let mdcallout(kind, body) = {
  let styles = (
    note: (title: "Note", accent: rgb("#2563eb"), bg: rgb("#eff6ff"), border: rgb("#bfdbfe")),
    tip: (title: "Tip", accent: rgb("#16a34a"), bg: rgb("#f0fdf4"), border: rgb("#bbf7d0")),
    important: (title: "Important", accent: rgb("#7c3aed"), bg: rgb("#f5f3ff"), border: rgb("#ddd6fe")),
    warning: (title: "Warning", accent: rgb("#d97706"), bg: rgb("#fffbeb"), border: rgb("#fde68a")),
    caution: (title: "Caution", accent: rgb("#dc2626"), bg: rgb("#fef2f2"), border: rgb("#fecaca")),
  )
  let s = styles.at(kind, default: styles.note)
  block(
    width: 100%,
    fill: s.bg,
    stroke: (left: 3pt + s.accent, rest: 0.6pt + s.border),
    radius: (right: 3.5pt),
    inset: (left: 11pt, right: 10pt, y: 8pt),
    above: 10pt,
    below: 12pt,
    [
      #block(above: 0pt, below: 5pt, text(weight: "bold", size: 9.2pt, fill: s.accent, s.title))
      #text(fill: rgb("#1f2937"), body)
    ],
  )
}

// Vector task-list checkboxes (crisp in any font, no double bullets)
#let taskbox(checked) = {
  if checked {
    box(
      width: 9pt,
      height: 9pt,
      radius: 2pt,
      fill: rgb("#2563eb"),
      stroke: 0.8pt + rgb("#2563eb"),
      place(
        top + left,
        curve(
          stroke: (paint: white, thickness: 1.35pt, cap: "round", join: "round"),
          curve.move((2.0pt, 4.8pt)),
          curve.line((3.8pt, 6.6pt)),
          curve.line((7.1pt, 2.6pt)),
        ),
      ),
    )
  } else {
    box(
      width: 9pt,
      height: 9pt,
      radius: 2pt,
      fill: white,
      stroke: 0.9pt + rgb("#94a3b8"),
    )
  }
}

#let taskitem(checked, body) = grid(
  columns: (auto, 1fr),
  column-gutter: 6pt,
  align: (top, top),
  box(inset: (top: 1.6pt), taskbox(checked)),
  body,
)

#let taskplain(body) = grid(
  columns: (auto, 1fr),
  column-gutter: 6pt,
  align: (top, top),
  box(width: 9pt, align(center, text(fill: rgb("#4b5563"), "•"))),
  body,
)

// Horizontal rules
#let mdrule() = block(
  above: 14pt,
  below: 14pt,
  line(length: 100%, stroke: 0.75pt + rgb("#e5e7eb")),
)

// Footnotes section
#let mdfootnotes-sep() = block(
  above: 20pt,
  below: 9pt,
  line(length: 100%, stroke: 0.75pt + rgb("#d1d5db")),
)

#let mdfootnote(num, body) = block(
  width: 100%,
  above: 6pt,
  below: 6pt,
  {
    set par(leading: 0.58em, spacing: 0.7em)
    text(
      size: 8.6pt,
      fill: rgb("#4b5563"),
      grid(
        columns: (auto, 1fr),
        column-gutter: 6pt,
        align: (top, top),
        text(weight: "semibold", fill: rgb("#374151"), str(num) + "."),
        body,
      ),
    )
  },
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
