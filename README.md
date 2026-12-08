# mdbook-slides

[![crates.io](https://img.shields.io/crates/v/mdbook-slides.svg)](https://crates.io/crates/mdbook-slides)
[![license](https://img.shields.io/crates/l/mdbook-slides.svg)](LICENSE)
![mdBook](https://img.shields.io/badge/mdBook-0.5.x-blue)

An [mdbook](https://rust-lang.github.io/mdBook/) preprocessor that turns markdown files into slide presentations — no JavaScript frameworks, no CDN, no dependencies beyond mdbook itself.

- One markdown file = one sidebar entry = a full-page slideshow
- Arrow keys or edge clicks navigate slides, then seamlessly continue to the next chapter
- Slides print as landscape pages; regular chapters stay portrait
- Zero client-side dependencies — everything is self-contained

## Features at a Glance

**Authoring**

- Decks are plain markdown: `slides: true` frontmatter, `---` separators — nothing new to learn ([Authoring](#authoring))
- Rich markdown inside slides: tables, **strikethrough**, **task lists**, fenced code with mdBook's syntax highlighting
- **mdBook admonitions** (`> [!NOTE]` etc.) render with mdBook's native styling — icons, colors, dark themes ([Markdown inside slides](#markdown-inside-slides))
- Speaker notes (`Note:` / `Notes:`) live in the file but are stripped from output
- Heading-only slides **auto-center** as section-divider / title slides
- Opt-in **two-column layout** with weighted splits (`cols-1-2`, `cols-2-1`) and vertical centering (`cols-middle`)

**Viewing & navigation**

- Keyboard-first: arrows change slides; `Down`/`Space` and `Up`/`Shift+Space` scroll tall slides and only change slides at the edges ([Navigation](#navigation))
- **Presentation clickers work**: PageUp/PageDown (most remotes) and N/P (some remotes) are handled ([Navigation](#navigation))
- Click or tap the left/right edge; boundary navigation crosses into the next/previous chapter
- **Progress counter** (`N / M`) and **chapter-name pill** — theme-agnostic, legible on every mdBook theme including the dark ones, hidden in print
- **Deep-linkable**: `#slide-N` for a specific slide, heading slugs for the slide containing a heading
- Direction-aware: arriving from the next chapter starts at the **last** slide

**mdBook integration**

- Slide titles appear in mdBook's right-hand **"On This Page"** panel, and its highlight follows the visible slide ([Table of Contents](#table-of-contents))
- Heading ids match mdBook's native slugs, so `[link](slides.md#features)` deep-links from anywhere in the book
- The deck **follows the reader's chosen mdBook theme** (Light, Rust, Coal, Navy, Ayu, or your custom theme) — dark themes included
- Declarative renderer support: only the `html` renderer is touched; other renderers (epub, linkcheck, …) are left alone
- Plays nicely with other preprocessors — print rules tolerate injected `<script>` widgets

**Theming, responsiveness & accessibility**

- Every layout metric is a `--slide-*` CSS custom property; deck position is exposed as `--slide-progress` ([Theming Hooks](#theming-hooks))
- Mobile-ready: dynamic viewport (`100dvh`) that respects a collapsing phone URL bar, columns stack, wide tables scroll sideways
- Accessible: real `<button>` navigation zones with aria labels, `prefers-reduced-motion` respected, keys never hijacked while typing

**Print & PDF**

- Landscape slide pages mixed with portrait chapter pages in the same PDF; tall slides split instead of being clipped ([Print / PDF](#print--pdf))
- The redundant chapter-title page before a deck is hidden; consecutive decks each start on a fresh page
- Long URLs, paths, and command lines wrap; background colors preserved

## Quick Start

### Install

```sh
cargo install mdbook-slides
```

Or build from source:

```sh
cargo install --path .
```

### Add to your book

Run the install command in your book's root directory:

```sh
mdbook-slides install .
```

This will:
- Add `[preprocessor.slides]` to your `book.toml`
- Write slideshow and print CSS files to `src/css/`
- Register the CSS in `[output.html].additional-css`

The command is **idempotent** — run it again any time; it never duplicates entries. It respects a custom source directory (`[build] src = "…"`) and edits `book.toml` in place, preserving your comments and formatting.

### Create a presentation

Add a markdown file with `slides: true` in the YAML frontmatter. Separate slides with `---`:

````markdown
---
slides: true

---
## Welcome

Hello, world!

---

## Key Points

- First point
- Second point
- Third point

---

## Code Example

```rust
fn main() {
    println!("Hello from a slide!");
}
```

Note:
These are speaker notes — hidden from output.

---

## Thank You!

Questions?
````

> **mdBook 0.5 frontmatter caveat.** mdBook 0.5 round-trips chapter markdown
> through pulldown-cmark before preprocessors run. If the closing `---` of the
> frontmatter directly follows the last key, CommonMark's setext rule reads
> `slides: true` + `---` as a heading and consumes the closing marker, so the
> deck silently renders as ordinary prose. **Put a blank line before the closing
> `---`:**
>
> ```markdown
> ---
> slides: true
>
> ---
> ## First slide
> ```
>
> If a deck renders as a normal page, this is almost always the cause —
> mdbook-slides prints a warning naming the chapter when it detects it.

Reference it from `SUMMARY.md` like any other chapter:

```markdown
- [Introduction](intro.md)
- [My Presentation](slides.md)
- [Next Chapter](chapter.md)
```

Build as usual:

```sh
mdbook build
```

## Authoring

### Frontmatter

A chapter becomes a deck when its YAML frontmatter contains `slides: true`. Unknown
frontmatter keys are ignored, so you can keep other tooling's metadata in the same
block. Only chapters with this flag are touched — every other chapter passes through
unchanged.

### Slide separators

Split slides with a `---` line. Empty slides (double separators, leading or trailing
separators) are dropped, so you can format the file loosely.

### Markdown inside slides

Slides render the full mdBook markdown dialect via pulldown-cmark:

- Headings, paragraphs, ordered/unordered/nested lists
- **Tables**, **strikethrough** (`~~like this~~`), **task lists** (`- [x] done`)
- **mdBook admonitions** — `> [!NOTE]`, `> [!TIP]`, `> [!IMPORTANT]`, `> [!WARNING]`, `> [!CAUTION]` — render exactly as they do in regular chapters: mdBook's octicon title, colored bar, and theme-aware colors (see the [admonition docs](https://rust-lang.github.io/mdBook/format/markdown.html#admonitions))
- Fenced code blocks with syntax highlighting via mdbook's built-in highlighter
- Images, links, blockquotes

A few layout behaviors worth knowing:

- Content is centered horizontally in a column of up to 80% of the slide width; code
  blocks, lists, and admonition body text left-align inside it.
- Images and SVGs are capped at 60% of the viewport height (`--slide-media-max-h`) so
  they can never push a diagram off the slide.
- Wide tables on narrow screens scroll sideways inside the slide instead of squeezing
  every cell to a few characters, and long URLs/identifiers in cells wrap.

### Speaker notes

Everything after a line starting with `Note:` or `Notes:` within a slide is stripped
from the rendered deck — keep your talking points in the same file. Notes never
appear on screen or in print.

### Section dividers

A slide whose only content is a heading is treated as a **section divider**: the
heading is centered in the middle of the slide (vertically and horizontally) instead
of pinned to the top — like a real title slide. Same behavior on screen and in print.

````markdown
---

## Part Two: Architecture

---
````

### Two-Column Layout

For side-by-side content, wrap two `<div>`s in a `<div class="cols">`:

````markdown
<div class="cols">
<div>

**Left column**

- bullets, text, code

</div>
<div>

**Right column**

![diagram](diagram.svg)

</div>
</div>
````

Leave a blank line around the inner content so CommonMark still parses it as
markdown (a raw `<div>` block runs until the next blank line). The default is an
even split; use `class="cols cols-1-2"` or `class="cols cols-2-1"` to weight one
side, and add `cols-middle` to centre the columns vertically (e.g. steps beside a
screenshot). Columns stack to a single column on narrow screens and are re-asserted
side-by-side when printing.

## Navigation

| Key | Action |
|-----|--------|
| Right / N | Next slide |
| Left / P | Previous slide |
| Down / Space / PageDown | Scroll the slide; next slide once its bottom edge is reached |
| Up / Shift+Space / PageUp | Scroll the slide; previous slide once its top edge is reached |
| Right on last slide | Navigate to next chapter |
| Left on first slide | Navigate to previous chapter |

**Presentation clickers work.** Most remotes send PageUp/PageDown and some
send N/P — all four are handled ([issue #7](https://github.com/anantshri/mdbook-slides/issues/7)),
so a tall slide stays scrollable from the clicker (PageDown/PageUp ride the
scroll-first path) and N/P change slides directly. These keys are ignored
while typing in a text field or combined with Ctrl/Alt/Meta (Ctrl+P still
prints).

A slide taller than the screen **scrolls first**: the vertical keys move
through its content (Space/PageDown move most of a screen, like paging; the
arrows move a few lines) and only change slides at the slide's top/bottom edge
(ArrowLeft/ArrowRight/N/P always change slides). Keys are ignored while typing in a
text field or combined with Ctrl/Alt/Meta, and a slide you re-enter starts at
its top. While content remains below the fold, the slide's bottom edge fades as
a keep-scrolling cue.

You can also **click (or tap) the left/right edge** of a slide to go back or
forward — each side shows a faint arrow cue (`‹` / `›`) that brightens on hover,
and edge clicks cross chapter boundaries just like the arrow keys.

Two on-slide pills keep you oriented (both hidden in print/PDF):

- Bottom-right: the **progress counter** (`2 / 12`)
- Bottom-left: the **chapter name**, so you stay oriented even with mdBook's
  sidebar collapsed (long names are ellipsized)

Navigation is direction-aware: arriving from the next chapter starts at the **last** slide, so you can seamlessly walk backward through the deck.

The active slide is reflected in the URL as `#slide-N` (1-based), so a deck is **deep-linkable** — copy the URL to share a specific slide, and reloading (or opening a `#slide-N` link) lands on that slide instead of the first. Out-of-range numbers are clamped, and URL updates don't spam the browser history.

### Table of Contents

Each slide's first heading is listed in mdBook's right-hand **"On This Page"**
panel, just like the subheadings of a normal chapter. Clicking an entry jumps
straight to the slide containing that heading (the URL becomes
`slides.html#heading-slug`, and the slide is revealed even though non-active
slides are hidden). The panel's highlight **follows the visible slide** as you
navigate — arrows, deep links, and TOC clicks all keep it current.

A few details:

- Use `##` (h2) or deeper for slide titles you want in the TOC — mdBook's panel
  lists `h2`–`h6` only, so a slide whose title is a single `#` (h1) won't get an
  entry. The title must also be the slide's **first element** (an admonition or
  blockquote placed before the title means the slide gets no entry).
- Only each slide's **first** heading becomes a TOC entry; additional headings on
  the same slide stay on the slide but don't clutter the panel.
- A slide with no heading simply gets no entry.
- Identical titles are de-duplicated mdBook-style (`welcome`, `welcome-1`, …).

This works because the preprocessor emits each slide's first heading in mdBook's
final anchored shape (`<h2 id="slug"><a class="header" href="#slug">…</a></h2>`),
which mdBook's TOC builder recognizes. Heading ids match mdBook's own
`id_from_content` slug, so you can also deep-link from elsewhere in the book
(`[see Features](slides.md#features)`).

## Themes, Responsiveness & Accessibility

### Follows the reader's theme

Decks are styled with mdBook's own `--bg` / `--fg` variables, so a deck rendered
from one markdown file automatically matches whichever mdBook theme the reader
picked — Light, Rust, Coal, Navy, Ayu, or a custom theme. The progress counter
and chapter pill sit on a theme-agnostic translucent backing, so they stay
legible on the dark themes.

### Responsive

- The deck sizes itself to the **dynamic viewport** (`100dvh`) and subtracts
  mdBook's menu bar, so it fills the screen correctly on phones with collapsing
  URL bars.
- Below 820px, slide padding tightens, the two-column layout stacks to one
  column, and the edge click zones shrink so they don't crowd content.
- Wide tables scroll sideways inside the slide instead of overflowing (see
  [Markdown inside slides](#markdown-inside-slides)).

### Accessibility

- The edge click zones are real `<button>` elements with `aria-label="Previous
  slide"` / `aria-label="Next slide"` — reachable with Tab, operable with Enter,
  with a visible focus ring.
- `prefers-reduced-motion: reduce` is honored: slide scrolling becomes instant
  instead of animated.
- Keyboard handling never fights the reader: keys are ignored while typing in an
  input, textarea, select, or contenteditable element, and while Ctrl/Alt/Meta is
  held, so browser and screen-reader shortcuts keep working.

## Theming Hooks

Themes can restyle decks without touching the shipped CSS.

**Layout metrics** — override the custom properties at any scope (e.g. your
theme's CSS):

| Custom property | Default | Controls |
|-----------------|---------|----------|
| `--slide-padding` | `6.4rem 9.6rem` | Slide padding |
| `--slide-padding-narrow` | `4rem 2.4rem` | Slide padding below 820px |
| `--slide-gap` | `1.6rem` | Vertical gap between blocks (restored as margins in print) |
| `--slide-body-size` | `2.4rem` | Slide body font size |
| `--slide-h1-size` | `4rem` | `h1` size |
| `--slide-h2-size` | `3rem` | `h2` size |
| `--slide-h3-size` | `2.4rem` | `h3` size |
| `--slide-content-max-width` | `80%` | Width of the content column |
| `--slide-media-max-h` | `60vh` | Max height of images/SVGs |
| `--slide-cols-gap` | `3rem` | Two-column gutter |

Sizing assumes mdBook's default root font size (`62.5%`); a theme with a
different root should override the size variables rather than editing the
shipped CSS.

**Runtime hooks:**

- The deck's position is exposed as `--slide-progress` (0–100%) on `<html>`,
  e.g. for a progress line in a fixed footer: `width: var(--slide-progress)`.
- A slide with content below the fold carries `.has-more` (removed at the
  end), so CSS can add its own keep-scrolling cue.

**Structural classes** for deeper restyling: `.slides-container`, `.slide`,
`.slide.active`, the `.cols` variants, the `.slides-zone.prev/.next` buttons,
and the `.slides-nav` (counter) / `.slides-chapter` (chapter pill).

## Print / PDF

The included print CSS ensures presentations render properly when printed or exported to PDF:

- Each slide becomes its own **landscape** page
- Regular chapters remain **portrait**
- A slide taller than the page splits across pages instead of being clipped
- Consecutive slide chapters each start on a fresh page
- The redundant chapter-title page mdBook renders before a deck is hidden (the deck's first slide already carries the title)
- Long URLs, paths, and command lines wrap rather than running off the edge; code blocks wrap too (no horizontal clipping on paper)
- Images and diagrams are capped to the page box
- Speaker notes hidden
- Navigation controls, counter, and chapter pill hidden
- Background colors preserved

Just use your browser's print function or mdbook's print page (`/print.html`).

> **Firefox note.** Slides are designed for **landscape** pages. Chrome and
> Edge honor the CSS and print the deck landscape automatically. **Firefox does
> not reliably honor CSS-driven orientation** — especially the portrait →
> landscape → portrait switch this book uses — so in Firefox you must
> **manually select Landscape** in the print dialog (and even then a book that
> mixes slide decks with regular chapters may not switch orientation
> per-section). For clean PDF export, prefer **Chrome or Edge**. The print CSS
> degrades gracefully, so if Firefox falls back to portrait the content still
> wraps and stays within the page rather than being clipped.

## CLI Reference

```sh
mdbook-slides                    # preprocessor protocol (invoked by mdbook)
mdbook-slides install [DIR]      # set up a book (default DIR: .)
mdbook-slides supports html      # renderer check (invoked by mdbook)
```

`install` performs three things, all idempotently:

1. Adds `[preprocessor.slides]` with `command = "mdbook-slides"` to `book.toml`
2. Writes `src/css/slides.css` and `src/css/slides-print.css` (into your
   configured `[build] src` directory if you changed it)
3. Registers both files in `[output.html].additional-css`

It fails with a clear error if `book.toml` is missing or unparseable, and it
never rewrites unrelated parts of your config.

## How It Works

The Rust preprocessor:

1. Detects `slides: true` in YAML frontmatter
2. Splits the markdown on `---` separators into individual slides
3. Renders each slide's markdown to HTML (via pulldown-cmark)
4. Wraps slides in a minimal slideshow container with ~30 lines of vanilla JS

No external runtime, no CDN, no framework. The slideshow is pure HTML/CSS/JS embedded in the page.

A few integration guarantees:

- **HTML renderer only.** The preprocessor declares support for the `html`
  renderer, so mdbook skips it entirely for other renderers (epub, linkcheck,
  …) — they never see slide markup.
- **Chapter isolation.** Chapters are processed independently; a deck that
  fails to render logs an error naming the chapter, and the rest of the book
  still builds.
- **Version check.** A mismatch between the mdbook and preprocessor versions
  is logged as a warning at build time.

## Requirements

- mdBook **0.5.x** (the 0.1 release series of this plugin targets mdBook 0.4)
- A current browser for viewing; Chrome or Edge recommended for PDF export
  (see the [Firefox note](#print--pdf))

## Project Structure

```
Cargo.toml                  # Binary: mdbook-slides
src/
  main.rs                   # CLI: stdin/stdout protocol, `supports`, `install` subcommands
  lib.rs                    # Preprocessor trait impl, chapter iteration
  frontmatter.rs            # YAML frontmatter parser (detect slides: true)
  html_template.rs          # Slide splitting, markdown rendering, HTML generation
  install.rs                # `install` subcommand: write assets, update book.toml
assets/
  slides.css                # Slideshow layout and styling
  slides-print.css          # Print/PDF: landscape slides, portrait chapters
tests/
  integration.rs            # End-to-end with Book structs
test-book/                  # Manual test book
```

## Development

```sh
cargo build                 # Compile
cargo test                  # Run all tests
```

To manually test with the included test book:

```sh
cd test-book && mdbook serve    # Live preview at localhost:3000
```

## AI-Assisted Development

This project was developed with the assistance of AI tools, primarily **Claude Code**. The AI assisted with architecture decisions, implementation, debugging, and iterative refinement across multiple sessions. All AI-generated code was reviewed and validated through human inspection and testing to ensure correctness and quality.

## License

GPL-3.0 — see [LICENSE](LICENSE) for details.
