use pulldown_cmark::{html, BlockQuoteKind, CowStr, Event, Options, Parser, Tag, TagEnd};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

static SLIDE_SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^---[ \t]*$").unwrap());

/// Matches an opening heading tag `<h1>`–`<h6>` (optionally preceded by leading
/// whitespace) at the very start of a rendered slide, so we can locate the
/// slide's first heading and inject mdBook-style id + anchor. We match only the
/// opening tag (the Rust `regex` crate has no backreferences) and then find the
/// corresponding `</hN>` programmatically. Anchored to the start because a
/// slide's first child is its title heading when present; a slide that opens
/// with prose won't match and correctly gets no anchor.
static FIRST_HEADING_OPEN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A\s*<h([1-6])>").unwrap());

/// Reproduces mdBook's `id_from_content` (mdbook-html 0.5.4, utils.rs).
///
/// `trim()` + `to_lowercase()`, then per char: keep `is_alphanumeric()`,
/// `'_'`, or `'-'`; map whitespace to `'-'`; drop everything else. No collapse
/// of consecutive hyphens; Unicode letters/digits are preserved. Rust's
/// `char::is_alphanumeric()` is Unicode-aware, matching mdBook exactly.
fn id_from_content(content: &str) -> String {
    content
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|ch| {
            if ch.is_alphanumeric() || ch == '_' || ch == '-' {
                Some(ch)
            } else if ch.is_whitespace() {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

/// Reproduces mdBook's `unique_id` (mdbook-html 0.5.4, utils.rs): if `id` is
/// already in `used`, append `-1`, `-2`, … until unused (recording each winner).
fn unique_id(id: &str, used: &mut HashSet<String>) -> String {
    if used.insert(id.to_string()) {
        return id.to_string();
    }
    let mut counter: u32 = 1;
    loop {
        let candidate = format!("{id}-{counter}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        counter += 1;
    }
}

/// The first heading found in a slide's markdown: its level (1–6) and the
/// concatenated plain-text content of its inline children (`Text`/`Code`
/// events), matching mdBook's `text_in_node`. Enough to build a slug; the
/// rendered HTML keeps rich children intact for the anchor label.
struct FirstHeading {
    level: u8,
    text: String,
}

/// Enable tables, strikethrough, task lists and GFM blockquote tags (mdBook
/// admonitions). ENABLE_GFM only gates `[!NOTE]`-style blockquote-tag parsing;
/// it adds no other syntax.
const MARKDOWN_OPTS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_TASKLISTS)
    .union(Options::ENABLE_GFM);

/// mdBook renders GFM alert blockquotes (`> [!NOTE]` …) as admonitions:
/// `<blockquote class="blockquote-tag blockquote-tag-NOTE">` with a synthetic
/// `blockquote-tag-title` paragraph holding an octicon and the kind name
/// (mdbook-html 0.5.x, html/tree.rs + html/admonitions.rs). Slide markdown is
/// rendered HERE, not by mdBook's renderer — by the time mdBook sees a deck it
/// is one raw-HTML block and its admonition pass never runs — so we reproduce
/// that markup verbatim. The class names hook into mdBook's own `general.css`
/// (`blockquote-tag-*` border colors via the theme's `--blockquote-*-color`
/// variables), so admonitions are styled identically to regular chapters,
/// including dark themes. Icons are from GitHub, MIT License,
/// see https://github.com/primer/octicons (same source mdBook uses).
const ICON_NOTE: &str = r#"<path d="M0 8a8 8 0 1 1 16 0A8 8 0 0 1 0 8Zm8-6.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13ZM6.5 7.75A.75.75 0 0 1 7.25 7h1a.75.75 0 0 1 .75.75v2.75h.25a.75.75 0 0 1 0 1.5h-2a.75.75 0 0 1 0-1.5h.25v-2h-.25a.75.75 0 0 1-.75-.75ZM8 6a1 1 0 1 1 0-2 1 1 0 0 1 0 2Z"></path>"#;

const ICON_TIP: &str = r#"<path d="M8 1.5c-2.363 0-4 1.69-4 3.75 0 .984.424 1.625.984 2.304l.214.253c.223.264.47.556.673.848.284.411.537.896.621 1.49a.75.75 0 0 1-1.484.211c-.04-.282-.163-.547-.37-.847a8.456 8.456 0 0 0-.542-.68c-.084-.1-.173-.205-.268-.32C3.201 7.75 2.5 6.766 2.5 5.25 2.5 2.31 4.863 0 8 0s5.5 2.31 5.5 5.25c0 1.516-.701 2.5-1.328 3.259-.095.115-.184.22-.268.319-.207.245-.383.453-.541.681-.208.3-.33.565-.37.847a.751.751 0 0 1-1.485-.212c.084-.593.337-1.078.621-1.489.203-.292.45-.584.673-.848.075-.088.147-.173.213-.253.561-.679.985-1.32.985-2.304 0-2.06-1.637-3.75-4-3.75ZM5.75 12h4.5a.75.75 0 0 1 0 1.5h-4.5a.75.75 0 0 1 0-1.5ZM6 15.25a.75.75 0 0 1 .75-.75h2.5a.75.75 0 0 1 0 1.5h-2.5a.75.75 0 0 1-.75-.75Z"></path>"#;

const ICON_IMPORTANT: &str = r#"<path d="M0 1.75C0 .784.784 0 1.75 0h12.5C15.216 0 16 .784 16 1.75v9.5A1.75 1.75 0 0 1 14.25 13H8.06l-2.573 2.573A1.458 1.458 0 0 1 3 14.543V13H1.75A1.75 1.75 0 0 1 0 11.25Zm1.75-.25a.25.25 0 0 0-.25.25v9.5c0 .138.112.25.25.25h2a.75.75 0 0 1 .75.75v2.19l2.72-2.72a.749.749 0 0 1 .53-.22h6.5a.25.25 0 0 0 .25-.25v-9.5a.25.25 0 0 0-.25-.25Zm7 2.25v2.5a.75.75 0 0 1-1.5 0v-2.5a.75.75 0 0 1 1.5 0ZM9 9a1 1 0 1 1-2 0 1 1 0 0 1 2 0Z"></path>"#;

const ICON_WARNING: &str = r#"<path d="M6.457 1.047c.659-1.234 2.427-1.234 3.086 0l6.082 11.378A1.75 1.75 0 0 1 14.082 15H1.918a1.75 1.75 0 0 1-1.543-2.575Zm1.763.707a.25.25 0 0 0-.44 0L1.698 13.132a.25.25 0 0 0 .22.368h12.164a.25.25 0 0 0 .22-.368Zm.53 3.996v2.5a.75.75 0 0 1-1.5 0v-2.5a.75.75 0 0 1 1.5 0ZM9 11a1 1 0 1 1-2 0 1 1 0 0 1 2 0Z"></path>"#;

const ICON_CAUTION: &str = r#"<path d="M4.47.22A.749.749 0 0 1 5 0h6c.199 0 .389.079.53.22l4.25 4.25c.141.14.22.331.22.53v6a.749.749 0 0 1-.22.53l-4.25 4.25A.749.749 0 0 1 11 16H5a.749.749 0 0 1-.53-.22L.22 11.53A.749.749 0 0 1 0 11V5c0-.199.079-.389.22-.53Zm.84 1.28L1.5 5.31v5.38l3.81 3.81h5.38l3.81-3.81V5.31L10.69 1.5ZM8 4a.75.75 0 0 1 .75.75v3.5a.75.75 0 0 1-1.5 0v-3.5A.75.75 0 0 1 8 4Zm0 8a1 1 0 1 1 0-2 1 1 0 0 1 0 2Z"></path>"#;

/// `(class suffix, icon svg, title text)` for an alert kind — mirrors
/// mdbook-html's `admonitions::select_tag`.
fn select_alert_tag(kind: BlockQuoteKind) -> (&'static str, &'static str, &'static str) {
    match kind {
        BlockQuoteKind::Note => ("note", ICON_NOTE, "Note"),
        BlockQuoteKind::Tip => ("tip", ICON_TIP, "Tip"),
        BlockQuoteKind::Important => ("important", ICON_IMPORTANT, "Important"),
        BlockQuoteKind::Warning => ("warning", ICON_WARNING, "Warning"),
        BlockQuoteKind::Caution => ("caution", ICON_CAUTION, "Caution"),
    }
}

/// Render a GFM alert's inner events as mdBook's admonition markup (single
/// string: no blank lines, so the type-6 block invariant holds).
fn render_alert(kind: BlockQuoteKind, inner: Vec<Event>) -> String {
    let (class_kind, icon, title) = select_alert_tag(kind);
    let mut inner_html = String::new();
    html::push_html(&mut inner_html, inner.into_iter());
    format!(
        "<blockquote class=\"blockquote-tag blockquote-tag-{class_kind}\"><p class=\"blockquote-tag-title\"><svg viewbox=\"0 0 16 16\" width=\"18\" height=\"18\">{icon}</svg>{title}</p>{inner_html}</blockquote>"
    )
}

/// Split markdown content into individual slides on `---` separators.
fn split_slides(markdown: &str) -> Vec<String> {
    SLIDE_SEP
        .split(markdown)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Strip speaker notes (everything after a line starting with `Note:` or `Notes:`).
fn strip_notes(slide: &str) -> &str {
    for prefix in ["\nNote:", "\nNotes:"] {
        if let Some(pos) = slide.find(prefix) {
            return slide[..pos].trim_end();
        }
    }
    slide
}

/// Render markdown to HTML using pulldown-cmark. (Used only by tests; the deck
/// renderer goes through `render_markdown_with_heading` to also capture the
/// slide's first heading for TOC anchoring.)
#[cfg(test)]
fn render_markdown(markdown: &str) -> String {
    render_markdown_with_heading(markdown).0
}

/// Render slide markdown to HTML in a single pulldown-cmark pass, and also
/// capture the slide's FIRST heading (level + plain-text inner content) so the
/// caller can inject an mdBook-style anchor for the right-hand "On This Page"
/// TOC. Headings buried inside a raw HTML block (CommonMark type-6) are not
/// emitted as `Tag::Heading` by pulldown-cmark, so they are correctly ignored —
/// the slide's first *markdown* heading wins.
fn render_markdown_with_heading(markdown: &str) -> (String, Option<FirstHeading>) {
    let parser = Parser::new_ext(markdown, MARKDOWN_OPTS);

    // Single pass: collect events for rendering while capturing the first
    // heading's level + plain-text content, and routing GFM alert blockquotes
    // into their own buffers. We keep the events around so we can hand them to
    // push_html after the loop (push_html consumes the iterator).
    let mut events: Vec<Event> = Vec::new();
    let mut first_heading: Option<FirstHeading> = None;
    let mut buf: Option<String> = None; // buffering only while inside the target heading
    let mut open_level: Option<u8> = None;
    // Stack of open GFM alerts: (kind, buffered inner events, count of plain
    // blockquotes opened inside the alert). A nested alert pushes its own
    // entry; a plain blockquote inside an alert just bumps the depth so its
    // End is buffered instead of ending the alert. The alert ends when its
    // own tagged End arrives at depth 0.
    let mut alerts: Vec<(BlockQuoteKind, Vec<Event>, usize)> = Vec::new();

    for event in parser {
        match event {
            // GFM alert: route everything up to its end into a buffer.
            Event::Start(Tag::BlockQuote(Some(kind))) => {
                alerts.push((kind, Vec::new(), 0));
                continue;
            }
            // A plain blockquote opened inside an alert: track its depth so
            // its End is buffered (nested alerts take care of themselves via
            // their own stack entry).
            Event::Start(Tag::BlockQuote(None)) if !alerts.is_empty() => {
                let top = alerts.last_mut().expect("checked non-empty above");
                top.2 += 1;
                top.1.push(event);
                continue;
            }
            Event::End(TagEnd::BlockQuote(_)) if !alerts.is_empty() => {
                let top = alerts.last_mut().expect("checked non-empty above");
                if top.2 > 0 {
                    // Closes a plain blockquote inside the alert.
                    top.2 -= 1;
                    top.1.push(event);
                    continue;
                }
                // Closes the alert itself: render it as mdBook admonition
                // markup. A nested alert completes inside its parent's buffer.
                let (kind, inner, _) = alerts.pop().expect("checked non-empty above");
                let rendered = Event::Html(CowStr::from(render_alert(kind, inner)));
                match alerts.last_mut() {
                    Some((_, outer, _)) => outer.push(rendered),
                    None => events.push(rendered),
                }
                continue;
            }
            _ if !alerts.is_empty() => {
                alerts
                    .last_mut()
                    .expect("checked non-empty above")
                    .1
                    .push(event);
                continue;
            }
            Event::Start(Tag::Heading { level, .. })
                if first_heading.is_none() && buf.is_none() =>
            {
                open_level = Some(level_to_u8(level));
                buf = Some(String::new());
            }
            Event::Text(ref s) | Event::Code(ref s) if open_level.is_some() => {
                if let Some(b) = buf.as_mut() {
                    b.push_str(s.as_ref());
                }
            }
            Event::End(TagEnd::Heading(level)) if open_level.is_some() => {
                let level_u = level_to_u8(level);
                if open_level == Some(level_u) {
                    if let Some(text) = buf.take() {
                        first_heading = Some(FirstHeading {
                            level: level_u,
                            text,
                        });
                    }
                    open_level = None;
                }
            }
            _ => {}
        }
        events.push(event);
    }

    // Defensive drain: pulldown-cmark always emits balanced End events, so
    // the stack is empty here in practice. If input ever broke that
    // assumption, rendering the leftovers beats silently dropping slide
    // content.
    while let Some((kind, inner, _)) = alerts.pop() {
        let rendered = Event::Html(CowStr::from(render_alert(kind, inner)));
        match alerts.last_mut() {
            Some((_, outer, _)) => outer.push(rendered),
            None => events.push(rendered),
        }
    }

    let mut html_output = String::new();
    html::push_html(&mut html_output, events.into_iter());

    (html_output, first_heading)
}

fn level_to_u8(level: pulldown_cmark::HeadingLevel) -> u8 {
    use pulldown_cmark::HeadingLevel::*;
    match level {
        H1 => 1,
        H2 => 2,
        H3 => 3,
        H4 => 4,
        H5 => 5,
        H6 => 6,
    }
}

/// If `html` opens with an `<hN>…</hN>` heading, inject mdBook's final heading
/// shape — `<hN id="slug"><a class="header" href="#slug">…inner…</a></hN>` — so
/// mdBook's `toc.js` (which selects h2–h6 having a non-empty id whose first
/// child is an `<a>`) lists it in the right-hand "On This Page" panel. Inner
/// rich children (e.g. `<code>`) are preserved verbatim inside the anchor,
/// matching mdBook's `add_header_links`. Returns the input unchanged when there
/// is no leading heading. Run BEFORE `prevent_blank_lines` so the regex sees
/// normal HTML; the added markup is single-line, so the type-6-block no-blank-
/// line invariant still holds.
fn anchorize_first_heading(html: &str, slug: &str) -> String {
    // Locate the leading `<hN>` open tag; the Rust `regex` crate has no
    // backreferences, so we capture only the level and find `</hN>` by hand.
    let Some(caps) = FIRST_HEADING_OPEN_RE.captures(html) else {
        return html.to_string();
    };
    let level = caps[1].to_string(); // "1".."6"
    let open_match = caps.get(0).unwrap();
    let open_end = open_match.end();

    let close = format!("</h{level}>");
    let Some(rel) = html[open_end..].find(&close) else {
        return html.to_string();
    };
    let inner = &html[open_end..open_end + rel];
    let full_end = open_end + rel + close.len();

    let mut out = String::with_capacity(html.len() + slug.len() * 2 + 40);
    out.push_str(&html[..open_match.start()]);
    // <hN id="SLUG"><a class="header" href="#SLUG">INNER</a></hN>
    out.push_str("<h");
    out.push_str(&level);
    out.push_str(" id=\"");
    out.push_str(slug);
    out.push_str("\"><a class=\"header\" href=\"#");
    out.push_str(slug);
    out.push_str("\">");
    out.push_str(inner);
    out.push_str("</a></h");
    out.push_str(&level);
    out.push('>');
    out.push_str(&html[full_end..]);
    out
}

/// Replace blank lines with HTML comments to prevent CommonMark
/// from terminating the type-6 HTML block started by the outer `<div>`.
fn prevent_blank_lines(html: &str) -> String {
    html.lines()
        .map(|line| {
            if line.trim().is_empty() {
                "<!-- -->"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Escape a plain-text string for safe interpolation into HTML, and collapse
/// any newlines to spaces so the result stays on one line (the outer
/// `.slides-container` is a CommonMark type-6 block where a blank line would
/// terminate it early). Used for the chapter-name label pill.
fn escape_html_inline(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' | '\r' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Generate the full HTML for a presentation chapter. `chapter_name` is the
/// mdBook chapter/module title, rendered as a bottom-left label so the viewer
/// stays oriented even with the sidebar collapsed.
pub fn render_presentation(markdown: &str, chapter_name: &str) -> String {
    // Render each slide once; for slides whose first heading is h2–h6, capture
    // that heading so we can inject the mdBook anchor that makes it appear in
    // the right-hand "On This Page" TOC. Slug ids are deduplicated across the
    // whole deck so identical titles (e.g. two "Demo" slides) get distinct,
    // mdBook-compatible anchors (demo, demo-1, …).
    let mut used_ids: HashSet<String> = HashSet::new();
    let slides: Vec<String> = split_slides(markdown)
        .iter()
        .map(|s| {
            let content = strip_notes(s);
            let (mut html, heading) = render_markdown_with_heading(content);
            if let Some(h) = heading {
                if h.level >= 2 {
                    let slug = id_from_content(&h.text);
                    let slug = unique_id(&slug, &mut used_ids);
                    html = anchorize_first_heading(&html, &slug);
                }
            }
            html
        })
        .collect();

    let total = slides.len();
    let mut out = String::new();

    // Slides container — starts a type 6 HTML block (no blank lines allowed)
    out.push_str("<div class=\"slides-container\">\n");
    for (i, slide_html) in slides.iter().enumerate() {
        let class = if i == 0 { "slide active" } else { "slide" };
        out.push_str(&format!("<div class=\"{class}\">\n"));
        out.push_str(&prevent_blank_lines(slide_html));
        out.push_str("</div>\n");
    }
    // Navigation zones: full-height left/right click targets that show an arrow
    // glyph as the visual cue. Single-line each (no blank lines in the type-6
    // block). Wired to goPrev/goNext by the embedded JS.
    out.push_str(
        "<button class=\"slides-zone prev\" aria-label=\"Previous slide\">\u{2039}</button>\n",
    );
    out.push_str(
        "<button class=\"slides-zone next\" aria-label=\"Next slide\">\u{203a}</button>\n",
    );
    out.push_str(&format!(
        "<div class=\"slides-chapter\"><span>{}</span></div>\n",
        escape_html_inline(chapter_name)
    ));
    out.push_str(&format!(
        "<div class=\"slides-nav\"><span class=\"slides-progress\">1 / {total}</span></div>\n"
    ));
    out.push_str("</div>\n");

    // Blank line ends the type 6 block; <script> starts a type 1 block
    // (blank lines inside type 1 are fine)
    out.push_str(&format!("\n<script>\n{SLIDESHOW_JS}\n</script>"));

    out
}

const SLIDESHOW_JS: &str = r#"document.addEventListener('DOMContentLoaded', function() {
  var container = document.querySelector('.slides-container');
  var slides = container.querySelectorAll('.slide');
  var progress = container.querySelector('.slides-progress');
  var current = 0;

  // Save chapter nav URLs (absolute via .href) then remove the elements
  var nextUrl = null, prevUrl = null;
  var ne = document.querySelector('.nav-chapters.next');
  var pe = document.querySelector('.nav-chapters.previous');
  if (ne) nextUrl = ne.href;
  if (pe) prevUrl = pe.href;
  document.querySelectorAll('.nav-chapters').forEach(function(el) { el.remove(); });

  // Expand content area
  var m = document.querySelector('#content main') || document.querySelector('main');
  if (m) { m.style.padding = '0'; m.style.maxWidth = 'none'; }

  function reducedMotion() {
    return window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  }

  // A slide taller than the screen scrolls; .has-more lets CSS fade its bottom
  // edge as a "keep scrolling" cue while content remains below the fold.
  function updateMore(slide) {
    if (!slide) return;
    var more = slide.scrollTop + slide.clientHeight < slide.scrollHeight - 4;
    slide.classList.toggle('has-more', more);
  }

  // Deck position as a custom property (0-100%), for themes that want a
  // progress line: `width: var(--slide-progress)`.
  function updateProgress() {
    document.documentElement.style.setProperty(
      '--slide-progress', ((current + 1) / slides.length * 100) + '%');
  }

  // mdBook's toc.js highlights the last heading above the top of the viewport.
  // Hidden slides are display:none, so every heading of the deck reports a
  // position of 0 and toc.js always lands on the deck's last heading. Highlight
  // the active slide's first heading instead. toc.js re-runs on its own
  // schedule (load, scroll, resize, after building the sidebar), so re-correct
  // whenever the sidebar changes; only a mismatch writes, so no loop.
  function syncSidebarHeader() {
    var heading = slides[current] ? slides[current].querySelector('h1[id], h2[id], h3[id]') : null;
    var href = heading ? '#' + heading.id : null;
    document.querySelectorAll('.header-in-summary').forEach(function(a) {
      var want = href !== null && a.getAttribute('href') === href;
      if (a.classList.contains('current-header') !== want) {
        a.classList.toggle('current-header', want);
      }
    });
  }

  function watchSidebar() {
    var sidebar = document.getElementById('mdbook-sidebar') || document.querySelector('.sidebar');
    if (!sidebar || !window.MutationObserver) return;
    new MutationObserver(function() { syncSidebarHeader(); }).observe(sidebar, {
      subtree: true, childList: true, attributes: true, attributeFilter: ['class'],
    });
  }

  // Pending smooth-scroll target for the active slide: while one is still
  // settling (600ms), the next step is measured from where it is headed so
  // quick repeated presses add up instead of cancelling each other.
  var lastScroll = { target: null, at: 0 };

  function show(n) {
    slides[current].classList.remove('active');
    // Re-entering a slide starts at its top, so keyboard position does not
    // depend on the path taken to get there.
    slides[current].scrollTop = 0;
    // The pending scroll target belonged to the slide being left.
    lastScroll.target = null;
    current = n;
    slides[current].classList.add('active');
    progress.textContent = (current + 1) + ' / ' + slides.length;
    // Mirror the active slide into the URL so decks are deep-linkable.
    // replaceState avoids history spam and the scroll jump a bare hash set
    // would cause (there is no element with id="slide-N").
    history.replaceState(null, '', '#slide-' + (current + 1));
    updateProgress();
    updateMore(slides[current]);
    syncSidebarHeader();
  }

  // Choose the starting slide: an explicit #slide-N in the URL wins (deep
  // link / reload); a heading-slug like #features (e.g. clicked in mdBook's
  // right-hand "On This Page" TOC) reveals the slide containing that heading;
  // otherwise, if navigating backward from the next chapter, start at the last
  // slide.
  var referrer = document.referrer.replace(/#.*/, '');
  var hashMatch = /^#slide-(\d+)$/.exec(location.hash);
  if (hashMatch) {
    var idx = Math.min(Math.max(parseInt(hashMatch[1], 10), 1), slides.length) - 1;
    if (idx !== 0) show(idx);
  } else if (location.hash) {
    // A TOC deep link: locate the heading by id and reveal the slide it lives in.
    var heading = document.getElementById(location.hash.slice(1));
    if (heading) {
      var slideEl = heading.closest('.slide');
      if (slideEl) {
        var idx = Array.prototype.indexOf.call(slides, slideEl);
        if (idx >= 0 && idx !== current) show(idx);
      }
    }
  } else if (nextUrl && referrer === nextUrl.replace(/#.*/, '')) {
    show(slides.length - 1);
  }

  // Clicking a right-hand "On This Page" TOC entry changes the URL hash to the
  // heading's slug mid-session; reveal the slide containing that heading. The
  // existing #slide-N form (set by show() via replaceState, which fires no
  // hashchange) is handled first.
  window.addEventListener('hashchange', function() {
    var hash = location.hash;
    var m = /^#slide-(\d+)$/.exec(hash);
    if (m) {
      var idx = Math.min(Math.max(parseInt(m[1], 10), 1), slides.length) - 1;
      if (idx !== current) show(idx);
      return;
    }
    if (hash) {
      var heading = document.getElementById(hash.slice(1));
      if (heading) {
        var slideEl = heading.closest('.slide');
        if (slideEl) {
          var idx = Array.prototype.indexOf.call(slides, slideEl);
          if (idx >= 0 && idx !== current) show(idx);
        }
      }
    }
  });

  // Shared navigation: advance/retreat within the deck, else fall through to the
  // saved prev/next chapter URLs at the boundaries. Returns true when it moved
  // within the deck (so the caller can preventDefault the key/scroll).
  function goNext() {
    if (current < slides.length - 1) { show(current + 1); return true; }
    if (nextUrl) window.location.href = nextUrl;
    return false;
  }
  function goPrev() {
    if (current > 0) { show(current - 1); return true; }
    if (prevUrl) window.location.href = prevUrl;
    return false;
  }

  var prevBtn = container.querySelector('.slides-zone.prev');
  var nextBtn = container.querySelector('.slides-zone.next');
  if (prevBtn) prevBtn.addEventListener('click', function() { goPrev(); });
  if (nextBtn) nextBtn.addEventListener('click', function() { goNext(); });

  // Guard: while typing in a field or running a modifier shortcut, never
  // scroll a slide or change slides.
  function isEditable(el) {
    if (!el) return false;
    var tag = el.tagName;
    return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable;
  }

  // Scroll-first vertical navigation. A slide taller than the screen is read
  // with ArrowDown/ArrowUp (a few lines) and Space/Shift+Space/PageDown/PageUp
  // (most of a screen, like paging); the slide changes only at its top/bottom
  // edge. ArrowLeft/ArrowRight always change slides, and so do N/P —
  // presenter clickers commonly send those instead of arrows (issue #7).
  function scrollStep(slide, delta) {
    var maxTop = slide.scrollHeight - slide.clientHeight;
    var now = Date.now();
    var from = lastScroll.target != null && now - lastScroll.at < 600
      ? lastScroll.target : slide.scrollTop;
    lastScroll.target = Math.max(0, Math.min(maxTop, from + delta));
    lastScroll.at = now;
    slide.scrollTo({ top: lastScroll.target, behavior: reducedMotion() ? 'auto' : 'smooth' });
  }

  document.addEventListener('keydown', function(e) {
    var k = e.key;
    // Presentation clickers: most send PageUp/PageDown, some send N/P
    // (issue #7). PageDown/PageUp mirror Space/Shift+Space (scroll-first, so
    // a tall slide stays readable from a clicker); N/P mirror
    // ArrowRight/ArrowLeft (always change slides). Shift+N/Shift+P also work.
    var clickerNext = k === 'n' || k === 'N';
    var clickerPrev = k === 'p' || k === 'P';
    if (k !== 'ArrowRight' && k !== 'ArrowLeft' &&
        k !== 'ArrowDown' && k !== 'ArrowUp' && k !== ' ' &&
        k !== 'PageDown' && k !== 'PageUp' &&
        !clickerNext && !clickerPrev) return;
    if (isEditable(e.target) || e.ctrlKey || e.altKey || e.metaKey) {
      e.stopPropagation();
      return;
    }
    if (k === 'ArrowRight' || clickerNext) { if (goNext()) e.preventDefault(); return; }
    if (k === 'ArrowLeft' || clickerPrev) { if (goPrev()) e.preventDefault(); return; }
    var slide = slides[current];
    if (!slide) return;
    var maxTop = slide.scrollHeight - slide.clientHeight;
    var now = Date.now();
    var from = lastScroll.target != null && now - lastScroll.at < 600
      ? lastScroll.target : slide.scrollTop;
    var paging = k === ' ' || k === 'PageDown' || k === 'PageUp';
    var down = k === 'ArrowDown' || k === 'PageDown' || (k === ' ' && !e.shiftKey);
    var canScroll = down ? from < maxTop - 2 : from > 2;
    if (canScroll) {
      scrollStep(slide, (down ? 1 : -1) * (paging ? slide.clientHeight * 0.85 : 120));
      e.preventDefault();
      e.stopPropagation();
    } else if (down) {
      if (goNext()) e.preventDefault();
    } else if (goPrev()) {
      e.preventDefault();
    }
  });

  // Keep the bottom-fade cue current while the active slide scrolls.
  slides.forEach(function(s) {
    s.addEventListener('scroll', function() { updateMore(s); }, { passive: true });
  });
  window.addEventListener('resize', function() { updateMore(slides[current]); });
  watchSidebar();
  updateProgress();
  updateMore(slides[current]);
  syncSidebarHeader();
});"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_slides() {
        let md = "# Slide 1\n\n---\n\n# Slide 2\n\n---\n\n# Slide 3";
        let slides = split_slides(md);
        assert_eq!(slides.len(), 3);
        assert_eq!(slides[0], "# Slide 1");
        assert_eq!(slides[1], "# Slide 2");
        assert_eq!(slides[2], "# Slide 3");
    }

    #[test]
    fn test_split_slides_no_separator() {
        let md = "# Only One Slide\n\nContent here.";
        let slides = split_slides(md);
        assert_eq!(slides.len(), 1);
    }

    #[test]
    fn test_strip_notes() {
        assert_eq!(strip_notes("Content\n\nNote:\nSpeaker notes"), "Content");
        assert_eq!(strip_notes("Content\n\nNotes:\nSpeaker notes"), "Content");
        assert_eq!(strip_notes("No notes here"), "No notes here");
    }

    #[test]
    fn test_render_markdown() {
        let html = render_markdown("# Hello\n\nWorld");
        assert!(html.contains("<h1>Hello</h1>"));
        assert!(html.contains("<p>World</p>"));
    }

    #[test]
    fn test_prevent_blank_lines() {
        let input = "line1\n\nline3";
        let result = prevent_blank_lines(input);
        assert_eq!(result, "line1\n<!-- -->\nline3");
    }

    #[test]
    fn test_render_presentation_structure() {
        let html = render_presentation("# Slide 1\n\n---\n\n# Slide 2", "Intro Deck");
        assert!(html.starts_with("<div"));
        assert!(html.contains("class=\"slide active\""));
        assert!(html.contains("class=\"slide\""));
        assert!(html.contains("1 / 2"));
        // Nav zones and the chapter-name label are emitted.
        assert!(html.contains("class=\"slides-zone prev\""));
        assert!(html.contains("class=\"slides-zone next\""));
        assert!(html.contains("<div class=\"slides-chapter\"><span>Intro Deck</span></div>"));
        assert!(html.contains("<h1>Slide 1</h1>"));
        assert!(html.contains("<h1>Slide 2</h1>"));
        // The embedded navigation script deep-links the active slide.
        assert!(html.contains("#slide-"));
        assert!(html.contains("replaceState"));
    }

    #[test]
    fn test_slideshow_js_deeplink() {
        // Write side: the active slide is mirrored into the URL.
        assert!(SLIDESHOW_JS.contains("replaceState"));
        assert!(SLIDESHOW_JS.contains("'#slide-' + (current + 1)"));
        // Read side: an explicit #slide-N in the URL sets the starting slide.
        assert!(SLIDESHOW_JS.contains("location.hash"));
        assert!(SLIDESHOW_JS.contains("#slide-(\\d+)"));
    }

    #[test]
    fn test_slideshow_js_scrollable_slides() {
        // Vertical keys scroll a tall slide before changing slides.
        assert!(SLIDESHOW_JS.contains("scrollTo"));
        assert!(SLIDESHOW_JS.contains("has-more"));
        // Shift+Space goes back, mirroring Space going forward.
        assert!(SLIDESHOW_JS.contains("shiftKey"));
        // Typing in a field never changes slides.
        assert!(SLIDESHOW_JS.contains("isContentEditable"));
        // The sidebar's header highlight follows the visible slide.
        assert!(SLIDESHOW_JS.contains("current-header"));
        // Deck position is exposed for themes.
        assert!(SLIDESHOW_JS.contains("--slide-progress"));
    }

    #[test]
    fn test_render_presentation_no_blank_lines_in_div_block() {
        let html = render_presentation(
            "# Slide 1\n\nParagraph\n\n---\n\n# Slide 2\n\n```\ncode\n\nmore\n```",
            "Test Chapter",
        );
        // The div block (before the script) must have no blank lines
        let div_block = html.split("\n\n<script>").next().unwrap();
        for (i, line) in div_block.lines().enumerate() {
            assert!(
                !line.trim().is_empty(),
                "Blank line at line {}: {:?}",
                i + 1,
                line
            );
        }
    }

    #[test]
    fn test_speaker_notes_stripped() {
        let html =
            render_presentation("Content\n\nNote:\nSecret notes\n\n---\n\n# Slide 2", "Test");
        assert!(!html.contains("Secret notes"));
        assert!(html.contains("Content"));
    }

    // ---- mdBook admonitions (GFM alerts: `> [!NOTE]` etc.) ----

    #[test]
    fn test_render_presentation_alert_note() {
        // mdBook admonitions are GFM alerts: a blockquote whose first line is
        // [!NOTE]/[!TIP]/[!IMPORTANT]/[!WARNING]/[!CAUTION]. mdBook's renderer
        // never sees slide markdown (the deck is raw HTML by then), so the deck
        // renderer must emit mdBook's admonition markup itself.
        let html = render_presentation("## Care\n\n> [!NOTE]\n> Watch out.\n", "Test");
        assert!(
            html.contains("blockquote-tag blockquote-tag-note"),
            "{html}"
        );
        assert!(html.contains("blockquote-tag-title"));
        assert!(html.contains("Watch out."));
        // The raw marker must not leak as literal text.
        assert!(!html.contains("[!NOTE]"));
    }

    #[test]
    fn test_alert_markup_matches_mdbook_shape() {
        // mdbook-html 0.5.x shape: blockquote.blockquote-tag.blockquote-tag-KIND
        // with a synthetic title paragraph holding an svg octicon + kind name.
        let (html, _) = render_markdown_with_heading("> [!WARNING]\n> body text");
        assert!(html.contains(
            r#"<blockquote class="blockquote-tag blockquote-tag-warning"><p class="blockquote-tag-title"><svg viewbox="0 0 16 16" width="18" height="18"><path"#),
            "{html}"
        );
        assert!(html.contains("</svg>Warning</p>"), "{html}");
        assert!(html.contains("body text"));
        assert!(html.trim_end().ends_with("</blockquote>"), "{html}");
    }

    #[test]
    fn test_alert_all_kinds() {
        // Every GFM kind maps to mdBook's class suffix and title text.
        for (marker, class, title) in [
            ("[!NOTE]", "note", "Note"),
            ("[!TIP]", "tip", "Tip"),
            ("[!IMPORTANT]", "important", "Important"),
            ("[!WARNING]", "warning", "Warning"),
            ("[!CAUTION]", "caution", "Caution"),
        ] {
            let html = render_markdown_with_heading(&format!("> {marker}\n> x")).0;
            assert!(
                html.contains(&format!("blockquote-tag blockquote-tag-{class}")),
                "{marker} -> {html}"
            );
            assert!(
                html.contains(&format!("</svg>{title}</p>")),
                "{marker} -> {html}"
            );
            assert!(!html.contains(marker), "marker leaked: {marker} -> {html}");
        }
    }

    #[test]
    fn test_plain_blockquote_unaffected() {
        // A blockquote without a tag stays a plain blockquote (no alert classes).
        let html = render_markdown_with_heading("> plain quote\n\n> [!NOTE]\n> alert").0;
        assert!(html.contains("<blockquote>\n<p>plain quote</p>"), "{html}");
        // Exactly two blockquotes; only the tagged one carries alert classes.
        assert_eq!(html.matches("<blockquote").count(), 2);
        assert_eq!(html.matches("blockquote-tag-note").count(), 1);
        assert_eq!(html.matches("blockquote-tag-title").count(), 1);
    }

    #[test]
    fn test_plain_blockquote_inside_alert() {
        // A plain blockquote nested in an alert renders inside it.
        let html = render_markdown_with_heading("> [!TIP]\n> outer\n>\n> > inner quote").0;
        let alert_start = html.find("blockquote-tag-tip").expect("alert present");
        assert!(
            html[alert_start..].contains("<blockquote>\n<p>inner quote</p>"),
            "{html}"
        );
        assert_eq!(html.matches("<blockquote").count(), 2);
        assert_eq!(html.matches("</blockquote>").count(), 2);
    }

    #[test]
    fn test_alert_inside_alert() {
        // Nested alerts: each kind gets its own tag blockquote, properly closed.
        let html =
            render_markdown_with_heading("> [!NOTE]\n> outer\n>\n> > [!CAUTION]\n> > inner").0;
        assert!(html.contains("blockquote-tag-note"));
        assert!(html.contains("blockquote-tag-caution"));
        assert_eq!(html.matches("blockquote-tag blockquote-tag-").count(), 2);
        assert_eq!(html.matches("<blockquote").count(), 2);
        assert_eq!(html.matches("</blockquote>").count(), 2);
        // The inner alert sits inside the outer one.
        let outer = html.find("blockquote-tag-note").unwrap();
        let inner = html.find("blockquote-tag-caution").unwrap();
        assert!(outer < inner);
    }

    #[test]
    fn test_alert_content_after_nested_plain_quote() {
        // Content following a nested plain blockquote must stay inside the
        // callout (pins the plain-quote depth tracking in the alert router).
        let html = render_markdown_with_heading("> [!TIP]\n> a\n>\n> > q\n>\n> b").0;
        let open = html
            .find("blockquote-tag blockquote-tag-tip")
            .expect("alert present");
        let close = html.rfind("</blockquote>").unwrap();
        let inner = &html[open..close];
        assert!(inner.contains("<p>a</p>"), "{html}");
        assert!(inner.contains("<blockquote>\n<p>q</p>"), "{html}");
        assert!(
            inner.contains("<p>b</p>"),
            "trailing alert content left the callout: {html}"
        );
        // Nothing renders after the callout closes.
        assert!(!html[close..].contains("<p>"), "{html}");
    }

    #[test]
    fn test_two_plain_quotes_inside_alert() {
        // Two plain blockquotes in sequence inside one alert: both stay
        // nested and the alert closes exactly once, after both.
        let html = render_markdown_with_heading("> [!NOTE]\n> a\n>\n> > q1\n>\n> > q2").0;
        assert_eq!(html.matches("<blockquote").count(), 3, "{html}");
        assert_eq!(html.matches("</blockquote>").count(), 3, "{html}");
        let open = html.find("blockquote-tag blockquote-tag-note").unwrap();
        let close = html.rfind("</blockquote>").unwrap();
        assert!(html[open..close].contains("<p>q1</p>"));
        assert!(html[open..close].contains("<p>q2</p>"));
    }

    #[test]
    fn test_alert_block_has_no_blank_lines() {
        // Multi-paragraph alert content must not break the type-6 div invariant.
        let md = "## T\n\n> [!NOTE]\n> first\n>\n> second\n>\n> ```\n> code\n\nmore\n> ```";
        let html = render_presentation(md, "Test");
        let div_block = html.split("\n\n<script>").next().unwrap();
        for (i, line) in div_block.lines().enumerate() {
            assert!(
                !line.trim().is_empty(),
                "Blank line at line {}: {:?}",
                i + 1,
                line
            );
        }
    }

    #[test]
    fn test_alert_does_not_swallow_first_heading() {
        // A slide that opens with an alert still gets its later heading
        // captured (for the TOC slug) and rendered.
        let (html, h) = render_markdown_with_heading("> [!NOTE]\n> heads up\n\n## Features\n");
        assert!(html.contains("blockquote-tag-note"));
        let h = h.expect("heading captured after alert");
        assert_eq!(h.level, 2);
        assert_eq!(h.text, "Features");
        assert!(html.contains("<h2>Features</h2>"));
        // End to end the deck stays intact; note the TOC anchor is only
        // injected on a LEADING heading (unchanged designed behavior, also
        // true for a slide that opens with prose), so a slide that opens with
        // an admonition gets no "On This Page" entry.
        let deck = render_presentation("> [!NOTE]\n> heads up\n\n## Features\n", "Test");
        assert!(deck.contains("blockquote-tag-note"));
        assert!(deck.contains("<h2>Features</h2>"));
        assert!(!deck.contains(r#"class="header""#));
    }

    // ---- slug + anchor (per-slide "On This Page" TOC) ----

    #[test]
    fn test_id_from_content_basic() {
        assert_eq!(id_from_content("Hello World"), "hello-world");
    }

    #[test]
    fn test_id_from_content_mdbook_vectors() {
        // Exact vectors from mdbook-html 0.5.4/src/utils.rs it_normalizes_ids.
        assert_eq!(
            id_from_content("`--passes`: add more rustdoc passes"),
            "--passes-add-more-rustdoc-passes"
        );
        assert_eq!(
            id_from_content("Method-call 🐙 expressions \u{1f47c}"),
            "method-call--expressions-"
        );
        assert_eq!(id_from_content("_-_12345"), "_-_12345");
        assert_eq!(id_from_content("12345"), "12345");
        assert_eq!(id_from_content("中文"), "中文");
        assert_eq!(id_from_content("にほんご"), "にほんご");
        assert_eq!(id_from_content("한국어"), "한국어");
        assert_eq!(id_from_content(""), "");
        assert_eq!(id_from_content("中文標題 CJK title"), "中文標題-cjk-title");
        assert_eq!(id_from_content("Über"), "über");
    }

    #[test]
    fn test_id_from_content_consecutive_hyphens_no_collapse() {
        // Two spaces -> two hyphens (mdBook does not collapse them).
        assert_eq!(id_from_content("A  B"), "a--b");
    }

    #[test]
    fn test_id_from_content_trailing_trim_then_drop() {
        // trim() runs first, so trailing whitespace is removed before any char
        // is mapped to '-'. A trailing space thus yields no trailing hyphen.
        assert_eq!(id_from_content("A "), "a");
        // But a trailing non-alphanumeric, non-whitespace char (e.g. an emoji)
        // survives trim, and the preceding space maps to '-', giving a trailing '-'.
        assert_eq!(id_from_content("A \u{1f47c}"), "a-");
    }

    #[test]
    fn test_unique_id_first_use() {
        let mut used = HashSet::new();
        assert_eq!(unique_id("features", &mut used), "features");
        assert_eq!(used.len(), 1);
    }

    #[test]
    fn test_unique_id_dedup() {
        let mut used = HashSet::new();
        assert_eq!(unique_id("features", &mut used), "features");
        assert_eq!(unique_id("features", &mut used), "features-1");
        assert_eq!(unique_id("features", &mut used), "features-2");
    }

    #[test]
    fn test_render_markdown_with_heading_h2() {
        let (html, h) = render_markdown_with_heading("## Features\n\nbullets");
        assert!(html.contains("<h2>Features</h2>"));
        let h = h.expect("heading captured");
        assert_eq!(h.level, 2);
        assert_eq!(h.text, "Features");
    }

    #[test]
    fn test_render_markdown_with_heading_inline_code() {
        // Inline code in a heading: slug text is flattened, rich child preserved in HTML.
        let (html, h) = render_markdown_with_heading("## Code `x` Example");
        assert!(html.contains("<h2>Code <code>x</code> Example</h2>"));
        let h = h.expect("heading captured");
        assert_eq!(h.level, 2);
        assert_eq!(h.text, "Code x Example");
    }

    #[test]
    fn test_render_markdown_with_heading_no_heading() {
        let (_html, h) = render_markdown_with_heading("Just prose\n");
        assert!(h.is_none());
    }

    #[test]
    fn test_render_markdown_with_heading_levels() {
        // Exercise heading-level capture across h3–h6 (drives the level_to_u8 arms).
        for (md, want) in [
            ("### Three", 3u8),
            ("#### Four", 4),
            ("##### Five", 5),
            ("###### Six", 6),
        ] {
            let (_html, h) = render_markdown_with_heading(md);
            assert_eq!(h.expect("heading captured").level, want, "input {md:?}");
        }
    }

    #[test]
    fn test_render_markdown_with_heading_picks_first() {
        // Only the FIRST heading is captured for the slug; later headings still render.
        let (html, h) = render_markdown_with_heading("## A\n\n### B\n");
        assert!(html.contains("<h2>A</h2>"));
        assert!(html.contains("<h3>B</h3>"));
        let h = h.expect("heading captured");
        assert_eq!(h.level, 2);
        assert_eq!(h.text, "A");
    }

    #[test]
    fn test_anchorize_first_heading_basic() {
        let out = anchorize_first_heading("<h2>Features</h2>", "features");
        assert_eq!(
            out,
            r##"<h2 id="features"><a class="header" href="#features">Features</a></h2>"##
        );
    }

    #[test]
    fn test_anchorize_first_heading_preserves_inner() {
        let out = anchorize_first_heading("<h2>Code <code>x</code> Example</h2>", "code-x-example");
        assert_eq!(
            out,
            r##"<h2 id="code-x-example"><a class="header" href="#code-x-example">Code <code>x</code> Example</a></h2>"##
        );
    }

    #[test]
    fn test_anchorize_first_heading_no_heading() {
        // No leading heading -> unchanged.
        let out = anchorize_first_heading("<p>no heading</p>", "x");
        assert_eq!(out, "<p>no heading</p>");
    }

    #[test]
    fn test_anchorize_first_heading_preserves_trailing_content() {
        // Heading not at the very start/end: surrounding HTML survives.
        let out = anchorize_first_heading("<h2>Hi</h2>\n<p>body</p>", "hi");
        assert!(out.starts_with(r##"<h2 id="hi"><a class="header" href="#hi">Hi</a></h2>"##));
        assert!(out.ends_with("\n<p>body</p>"));
    }

    #[test]
    fn test_render_presentation_anchors_first_heading() {
        let html = render_presentation("## Welcome\n\n---\n\n## Features", "Test");
        assert!(html
            .contains(r##"<h2 id="welcome"><a class="header" href="#welcome">Welcome</a></h2>"##));
        assert!(html.contains(
            r##"<h2 id="features"><a class="header" href="#features">Features</a></h2>"##
        ));
    }

    #[test]
    fn test_render_presentation_no_anchor_for_headingless_slide() {
        let html = render_presentation("## First\n\n---\n\nJust prose, no heading", "Test");
        assert!(html.contains(r#"<h2 id="first">"#));
        // The prose slide has no heading, so it must contribute no anchored <hN id=...>.
        assert!(html.contains("<p>Just prose, no heading</p>"));
        // Only one anchored heading in the whole deck.
        assert_eq!(html.matches("class=\"header\"").count(), 1);
    }

    #[test]
    fn test_render_presentation_dedups_identical_heading_text() {
        let html = render_presentation("## Features\n\n---\n\n## Features", "Test");
        assert!(html.contains(r#"<h2 id="features">"#));
        assert!(html.contains(r#"<h2 id="features-1">"#));
    }

    #[test]
    fn test_render_presentation_subheadings_not_anchored() {
        // Only the first heading per slide is anchored; the sub-heading stays bare
        // so it does not leak into the right-hand TOC.
        let html = render_presentation("## Top\n\n### Sub\n", "Test");
        assert!(html.contains(r##"<h2 id="top"><a class="header" href="#top">Top</a></h2>"##));
        assert!(html.contains("<h3>Sub</h3>"));
        assert!(!html.contains(r#"<h3 id="#));
    }

    #[test]
    fn test_render_presentation_h1_not_anchored() {
        // toc.js only selects h2-h6, so h1 slides stay bare (no dead anchor).
        let html = render_presentation("# Solo H1\n", "Test");
        assert!(html.contains("<h1>Solo H1</h1>"));
        assert!(!html.contains("class=\"header\""));
    }

    #[test]
    fn test_render_presentation_anchored_block_has_no_blank_lines() {
        // The no-blank-lines invariant must survive the anchor injection.
        let html = render_presentation(
            "## Welcome\n\nIntro\n\n---\n\n## Features\n\n```\ncode\n```",
            "Test",
        );
        let div_block = html.split("\n\n<script>").next().unwrap();
        assert!(div_block.contains(r#"<h2 id="welcome">"#));
        for (i, line) in div_block.lines().enumerate() {
            assert!(
                !line.trim().is_empty(),
                "Blank line at line {}: {:?}",
                i + 1,
                line
            );
        }
    }

    #[test]
    fn test_escape_html_inline() {
        assert_eq!(
            escape_html_inline(r#"A & B <c> "d""#),
            "A &amp; B &lt;c&gt; &quot;d&quot;"
        );
        // Newlines collapse to spaces so the type-6 block invariant holds.
        assert_eq!(escape_html_inline("one\ntwo\r\nthree"), "one two  three");
    }

    #[test]
    fn test_render_presentation_escapes_chapter_name() {
        let html = render_presentation("# Slide", "A & <B>");
        assert!(html.contains("<div class=\"slides-chapter\"><span>A &amp; &lt;B&gt;</span></div>"));
        // The raw metacharacters never leak into the label.
        assert!(!html.contains("<span>A & <B></span>"));
    }

    #[test]
    fn test_render_presentation_chapter_name_no_blank_lines() {
        // A chapter name containing a newline must not break the type-6 div block.
        let html = render_presentation("# Slide", "Multi\nLine");
        let div_block = html.split("\n\n<script>").next().unwrap();
        for (i, line) in div_block.lines().enumerate() {
            assert!(
                !line.trim().is_empty(),
                "Blank line at line {}: {:?}",
                i + 1,
                line
            );
        }
        assert!(html.contains("<span>Multi Line</span>"));
    }

    #[test]
    fn test_slideshow_js_clicker_keys() {
        // Presentation clickers send PageUp/PageDown (most) or N/P (some) —
        // issue #7. Both aliases must be handled, case-insensitively for
        // n/p (Shift variants), behind the editable/modifier guard.
        assert!(SLIDESHOW_JS.contains("'PageDown'"));
        assert!(SLIDESHOW_JS.contains("'PageUp'"));
        assert!(SLIDESHOW_JS.contains("'n'") && SLIDESHOW_JS.contains("'N'"));
        assert!(SLIDESHOW_JS.contains("'p'") && SLIDESHOW_JS.contains("'P'"));
        // The aliases must be wired into the always-change-slide branches.
        assert!(SLIDESHOW_JS.contains("k === 'ArrowRight' || clickerNext"));
        assert!(SLIDESHOW_JS.contains("k === 'ArrowLeft' || clickerPrev"));
        // PageDown/PageUp ride the Space path (scroll-first), not the
        // always-change-slide path.
        assert!(SLIDESHOW_JS.contains("k === 'PageDown' || (k === ' ' && !e.shiftKey)"));
        assert!(SLIDESHOW_JS.contains("paging = k === ' ' || k === 'PageDown'"));
        // The guard still excludes modifier combos (e.g. Ctrl+P must print).
        assert!(SLIDESHOW_JS.contains("e.ctrlKey || e.altKey || e.metaKey"));
    }

    #[test]
    fn test_slideshow_js_click_navigation() {
        // Shared helpers back both keyboard and click navigation.
        assert!(SLIDESHOW_JS.contains("function goNext()"));
        assert!(SLIDESHOW_JS.contains("function goPrev()"));
        // Click listeners are wired to the nav zones.
        assert!(SLIDESHOW_JS.contains(".slides-zone.prev"));
        assert!(SLIDESHOW_JS.contains(".slides-zone.next"));
        assert!(SLIDESHOW_JS.contains("addEventListener('click'"));
        // Boundary fall-through to chapter URLs is preserved in the helpers.
        assert!(SLIDESHOW_JS.contains("window.location.href = nextUrl"));
        assert!(SLIDESHOW_JS.contains("window.location.href = prevUrl"));
    }

    #[test]
    fn test_slideshow_js_toc_deep_link() {
        // On load: heading-slug deep link resolves to the slide containing it.
        assert!(SLIDESHOW_JS.contains("getElementById(location.hash.slice(1))"));
        assert!(SLIDESHOW_JS.contains("heading.closest('.slide')"));
        assert!(SLIDESHOW_JS.contains("Array.prototype.indexOf.call(slides"));
        // Mid-session TOC click: a hashchange listener reveals the slide.
        assert!(SLIDESHOW_JS.contains("addEventListener('hashchange'"));
    }
}
