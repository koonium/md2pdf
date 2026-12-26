#set page(width: 210mm, height: auto, margin: (x: 18mm, y: 18mm))

#let sans-fonts = (
  "IBM Plex Sans",
  "Liberation Sans",
  "DejaVu Sans",
  "Segoe UI",
  "Yu Gothic UI",
  "Hiragino Sans",
  "Noto Sans CJK JP",
  "Microsoft YaHei",
  "Noto Sans Arabic",
  "Segoe UI Emoji",
  "Apple Color Emoji",
  "Noto Color Emoji",
  "Libertinus Serif",
)
#let mono-fonts = (
  "IBM Plex Mono",
  "DejaVu Sans Mono",
  "Segoe UI Emoji",
  "Apple Color Emoji",
  "Noto Color Emoji",
)

#set text(
  font: sans-fonts,
  size: 9.8pt,
  fill: rgb("#1f2937"),
)

#set par(
  leading: 0.68em,
  spacing: 1.35em,
)

// Lists and ordered enums
// Unordered markers use Typst's default progression (•, ‣, –)
#let mdlist-markers = ([•], [‣], [–])

#let mdlist(level, nested: false, tight: true, ..items) = {
  let body = list(
    tight: tight,
    marker: mdlist-markers.at(calc.rem(level, mdlist-markers.len())),
    indent: if nested { 0pt } else { 4pt },
    body-indent: 6.5pt,
    spacing: if tight { 0.72em } else { 1.05em },
    ..items.pos(),
  )
  block(
    above: if nested { 0.55em } else { 0.85em },
    below: if nested { 0.35em } else { 1.15em },
    body,
  )
}

#let mdenum(level, start: 1, nested: false, tight: true, ..items) = {
  let fmt = if start == 0 or calc.rem(level, 3) == 0 {
    "1."
  } else if calc.rem(level, 3) == 1 {
    "a."
  } else {
    "i."
  }
  let body = enum(
    tight: tight,
    start: start,
    indent: if nested { 0pt } else { 4pt },
    body-indent: 6.5pt,
    spacing: if tight { 0.72em } else { 1.05em },
    number-align: end + top,
    numbering: n => text(
      fill: rgb("#475569"),
      features: (tnum: 1),
      if n == 0 { "0." } else { numbering(fmt, n) },
    ),
    ..items.pos(),
  )
  block(
    above: if nested { 0.55em } else { 0.85em },
    below: if nested { 0.35em } else { 1.15em },
    body,
  )
}

// Fallback styling if any bare list/enum is emitted directly
#set list(
  indent: 4pt,
  body-indent: 6.5pt,
  spacing: 0.72em,
  marker: mdlist-markers,
)
#set enum(
  indent: 4pt,
  body-indent: 6.5pt,
  spacing: 0.72em,
  number-align: end + top,
  numbering: n => text(fill: rgb("#475569"), features: (tnum: 1), numbering("1.", n)),
)

// Math typography (New Computer Modern Math is bundled in typst-assets)
#show math.equation: set text(font: ("New Computer Modern Math", "Libertinus Math"))
#show math.equation.where(block: true): set block(above: 10pt, below: 12pt)

// Headings — Major Second (1.125, 9:8) print scale anchored on 9.8pt IBM Plex Sans body:
// H1 15.7pt (r^4) -> H2 12.4pt (r^2) -> H3 11.0pt (r^1)
// -> H4 9.8pt (r^0) -> H5 9.2pt (r^-0.5) -> H6 8.7pt (r^-1)
#show heading: set par(leading: 0.48em)

#show heading.where(level: 1): it => block(
  width: 100%,
  above: 18pt,
  below: 12pt,
  stroke: (bottom: 1.25pt + rgb("#1e293b")),
  inset: (bottom: 6pt),
  {
    set par(leading: 0.44em)
    text(size: 15.7pt, weight: "bold", tracking: -0.018em, fill: rgb("#0f172a"), it.body)
  },
)

#show heading.where(level: 2): it => block(
  width: 100%,
  above: 19pt,
  below: 9pt,
  stroke: (bottom: 0.6pt + rgb("#cbd5e1")),
  inset: (bottom: 4pt),
  text(size: 12.4pt, weight: "bold", tracking: -0.012em, fill: rgb("#0f172a"), it.body),
)

#show heading.where(level: 3): it => block(
  width: 100%,
  above: 15pt,
  below: 6.5pt,
  text(size: 11.0pt, weight: "semibold", tracking: -0.006em, fill: rgb("#111827"), it.body),
)

#show heading.where(level: 4): it => block(
  width: 100%,
  above: 13pt,
  below: 5.5pt,
  text(size: 9.8pt, weight: "semibold", fill: rgb("#1e293b"), it.body),
)

#show heading.where(level: 5): it => block(
  width: 100%,
  above: 11pt,
  below: 5pt,
  text(size: 9.2pt, weight: "semibold", tracking: 0.01em, fill: rgb("#475569"), it.body),
)

#show heading.where(level: 6): it => block(
  width: 100%,
  above: 10pt,
  below: 4.5pt,
  text(size: 8.7pt, weight: "semibold", tracking: 0.015em, fill: rgb("#64748b"), it.body),
)

// Inline code inside headings (resets display tracking, matches IBM Plex Sans x-height)
#let hcode(s) = text(
  font: mono-fonts,
  size: 0.92em,
  tracking: 0em,
  ligatures: false,
  features: (calt: 0),
  s,
)

// Inline code in body text (short tokens stay atomic so flags like `-y` never split; long spans wrap cleanly)
#let icode(s) = {
  let chip = highlight(
    fill: rgb("#f1f5f9"),
    radius: 2.5pt,
    extent: 1.5pt,
    top-edge: 0.88em,
    bottom-edge: -0.24em,
    text(
      font: mono-fonts,
      size: 0.90em,
      fill: rgb("#0f172a"),
      ligatures: false,
      features: (calt: 0),
      s,
    ),
  )
  if s.clusters().len() <= 18 and not s.contains(" ") { box(chip) } else { chip }
}

// Inline keyboard keycap (<kbd>)
#let mdkbd(body) = box(
  fill: rgb("#f8fafc"),
  stroke: (bottom: 1.2pt + rgb("#cbd5e1"), rest: 0.6pt + rgb("#cbd5e1")),
  radius: 2.5pt,
  inset: (x: 3.5pt, y: 1.2pt),
  outset: (y: 0.4pt),
  text(font: mono-fonts, size: 0.82em, weight: "semibold", fill: rgb("#1e293b"), body),
)

// Code blocks (verbatim raw text with native syntax highlighting and hanging wrap indentation)
#set raw(tab-size: 4)
#show raw.where(block: true): set text(
  font: mono-fonts,
  size: 8.2pt,
  fill: rgb("#111827"),
  ligatures: false,
  features: (calt: 0),
)
#show raw.where(block: true): set par(leading: 0.62em, spacing: 0pt)
#show raw.where(block: true): it => context {
  set par(leading: 0.62em, spacing: 0pt)
  let sp-w = measure(text(font: mono-fonts, size: 8.2pt, " ")).width
  let total = it.lines.len()
  for (i, line) in it.lines.enumerate() {
    let expanded = line.text.replace("\t", "    ")
    let trimmed = expanded.trim(at: start)
    let lead = expanded.len() - trimmed.len()
    let below-gap = if i + 1 < total { 0.62em } else { 0pt }
    if lead > 0 and trimmed.len() > 0 {
      let indent-w = calc.min(lead * sp-w, 140pt)
      block(
        width: 100%,
        above: 0pt,
        below: below-gap,
        par(hanging-indent: indent-w, line.body),
      )
    } else if trimmed.len() == 0 {
      block(
        width: 100%,
        above: 0pt,
        below: below-gap,
        hide(text(font: mono-fonts, size: 8.2pt, "x")),
      )
    } else {
      block(width: 100%, above: 0pt, below: below-gap, line.body)
    }
  }
}

#let codeblock(body, lang: none, label: none) = block(
  width: 100%,
  radius: 4pt,
  clip: true,
  stroke: 0.75pt + rgb("#e2e8f0"),
  above: 10pt,
  below: 13pt,
  {
    if label != none {
      block(
        width: 100%,
        fill: rgb("#f1f5f9"),
        stroke: (bottom: 0.65pt + rgb("#e2e8f0")),
        inset: (left: 9pt, right: 11pt, y: 5pt),
        above: 0pt,
        below: 0pt,
        align(
          left,
          text(
            font: mono-fonts,
            size: 6.9pt,
            weight: "semibold",
            tracking: 0.06em,
            fill: rgb("#64748b"),
            label,
          ),
        ),
      )
    }
    block(
      width: 100%,
      fill: rgb("#f8fafc"),
      inset: (left: 10pt, right: 11pt, y: 8.5pt),
      above: 0pt,
      below: 0pt,
      block(
        width: 100%,
        stroke: (left: (paint: rgb("#334155"), thickness: 2.2pt, cap: "round")),
        inset: (left: 9pt, y: 1pt),
        above: 0pt,
        below: 0pt,
        raw(body, block: true, lang: lang),
      ),
    )
  },
)

// Blockquotes (no background fill; clean continuous slate sidebar & calm muted prose)
#let mdquote(body) = block(
  width: 100%,
  stroke: (left: 2.5pt + rgb("#94a3b8")),
  inset: (left: 11pt, right: 4pt, y: 2pt),
  above: 9pt,
  below: 11pt,
  {
    set block(above: 6pt, below: 6pt)
    text(fill: rgb("#4b5563"), body)
  },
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

// Vector task-list checkboxes (crisp in any font, optically centered on IBM Plex cap-height 0.698em)
#let taskbox(checked) = {
  if checked {
    box(
      width: 0.76em,
      height: 0.76em,
      radius: 0.17em,
      fill: rgb("#2563eb"),
      stroke: 0.85pt + rgb("#2563eb"),
      place(
        top + left,
        curve(
          stroke: (paint: white, thickness: 1.25pt, cap: "round", join: "round"),
          curve.move((0.17em, 0.41em)),
          curve.line((0.33em, 0.57em)),
          curve.line((0.60em, 0.22em)),
        ),
      ),
    )
  } else {
    box(
      width: 0.76em,
      height: 0.76em,
      radius: 0.17em,
      fill: white,
      stroke: 0.85pt + rgb("#94a3b8"),
    )
  }
}

#let taskitem(checked, body) = grid(
  columns: (0.76em, 1fr),
  column-gutter: 6.5pt,
  align: (left + top, left + top),
  move(dy: -0.25pt, taskbox(checked)),
  body,
)

#let taskplain(body) = grid(
  columns: (0.76em, 1fr),
  column-gutter: 6.5pt,
  align: (center + top, left + top),
  [•],
  body,
)

#let mdtasklist(nested: false, tight: true, ..items) = {
  let body = list(
    tight: tight,
    marker: none,
    indent: if nested { 0pt } else { 4pt },
    body-indent: 0pt,
    spacing: if tight { 0.72em } else { 1.05em },
    ..items.pos(),
  )
  block(
    above: if nested { 0.55em } else { 0.85em },
    below: if nested { 0.35em } else { 1.15em },
    body,
  )
}

// Horizontal rules
#let mdrule() = block(
  above: 15pt,
  below: 15pt,
  line(length: 100%, stroke: 0.75pt + rgb("#e2e8f0")),
)

#let link-color = rgb("#1d4ed8")

// Inline footnote reference — raised superscript in shared accent color
// Uses IBM Plex Sans native OpenType `sups` glyphs with 66% / -0.30em fallback for custom fonts
#let mdfnref(target, num) = {
  sym.wj
  box(
    h(0.04em)
      + link(
        target,
        text(
          fill: link-color,
          style: "normal",
          tracking: 0em,
          super(typographic: true, size: 0.66em, baseline: -0.30em, str(num)),
        ),
      ),
  )
}

// Footnotes section — anchored on Major Second r^-1.5 (8.2pt, 83.7% of 9.8pt body)
// Uses IBM Plex Sans native OpenType `sups` glyphs (with 66% / -0.30em fallback) in the exact
// same accent color as inline references, while native #enum locks markers to line 1's exact
// baseline even with inline code/math and multi-paragraph items, with proportional rhythm:
// wrapped lines (0.55em) < intra-footnote paragraphs (0.75em) < separate footnotes (1.05em)
#let mdfootnotes(..items) = block(
  width: 100%,
  above: 18pt,
  below: 0pt,
  {
    block(above: 0pt, below: 9pt, line(length: 35%, stroke: 0.65pt + rgb("#cbd5e1")))
    set text(size: 8.2pt, fill: rgb("#4b5563"))
    set par(leading: 0.55em, spacing: 0.75em)
    enum(
      tight: false,
      indent: 0pt,
      body-indent: 0.35em,
      spacing: 1.05em,
      number-align: end + top,
      numbering: n => text(
        fill: link-color,
        style: "normal",
        overhang: false,
        super(typographic: true, size: 0.66em, baseline: -0.30em, str(n)),
      ),
      ..items.pos(),
    )
  },
)

// Tables — tabular figures, zebra striping, refined borders, adaptive density for wide tables
#set table(
  inset: (x: 8pt, y: 6pt),
  stroke: (_, y) => (
    top: 0.6pt + rgb("#e2e8f0"),
    bottom: if y == 0 { 1pt + rgb("#cbd5e1") } else { 0.6pt + rgb("#e2e8f0") },
    left: 0.6pt + rgb("#e2e8f0"),
    right: 0.6pt + rgb("#e2e8f0"),
  ),
  fill: (_, y) => if y == 0 {
    rgb("#f1f5f9")
  } else if calc.even(y) {
    rgb("#f8fafc")
  } else {
    none
  },
)
#show table.cell.where(y: 0): set text(weight: "semibold", fill: rgb("#0f172a"))
#show table: set text(size: 9pt, features: (tnum: 1))
#show table: set par(leading: 0.58em, spacing: 0.9em)

#let mdtable(cols, body) = {
  let font-size = if cols >= 10 { 7.5pt } else if cols >= 7 { 8.2pt } else { 9pt }
  let cell-inset = if cols >= 10 {
    (x: 4pt, y: 4.5pt)
  } else if cols >= 7 {
    (x: 5.5pt, y: 5pt)
  } else {
    (x: 8pt, y: 6pt)
  }
  block(above: 10pt, below: 13pt, {
    show table: set text(size: font-size, features: (tnum: 1))
    set table(inset: cell-inset)
    body
  })
}

// Links
#show link: set text(fill: link-color)
