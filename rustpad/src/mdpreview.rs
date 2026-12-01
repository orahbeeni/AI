//! Markdown preview: renders a document's Markdown to HTML for the embedded web view.

use std::path::Path;

use pulldown_cmark::{CowStr, Event, Options, Parser, Tag};


/// Local images larger than this are left as plain links instead of being inlined.
const MAX_INLINE_IMAGE: u64 = 10 * 1024 * 1024;

/// The rendered body (no `<html>` wrapper). Relative image paths are resolved against `base`
/// and inlined as data URIs, since the page has no file origin to load them from.
pub fn render_body(md: &str, base: Option<&Path>) -> String {
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_FOOTNOTES | Options::ENABLE_HEADING_ATTRIBUTES;
    let events = Parser::new_ext(md, opts).map(|ev| match ev {
        Event::Start(Tag::Image { link_type, dest_url, title, id }) => {
            let dest_url = base.and_then(|b| inline_image(b, &dest_url)).map(CowStr::from).unwrap_or(dest_url);
            Event::Start(Tag::Image { link_type, dest_url, title, id })
        }
        other => other,
    });
    let mut out = String::with_capacity(md.len() * 3 / 2);
    pulldown_cmark::html::push_html(&mut out, events);
    out
}

/// How the preview page is shown.
pub struct View<'a> {
    /// "light" or "dark".
    pub scheme: &'a str,
    /// Text zoom, 1.0 = 15px body text.
    pub zoom: f32,
    /// Maximum content width in px; 0 = full width.
    pub width: u32,
}

/// Width slider range; its top end means full width.
const WIDTH_MIN: u32 = 400;
const WIDTH_FULL: u32 = 2000;

/// A complete page with the body in `#md`. The corner controls (zoom, width, light/dark) act in
/// place and report each choice back through `window.ipc` as `zoom:<f>`, `width:<px, 0 = full>`
/// or `theme:<scheme>`.
pub fn render_page(md: &str, base: Option<&Path>, view: &View) -> String {
    let width = if view.width == 0 { WIDTH_FULL } else { view.width.clamp(WIDTH_MIN, WIDTH_FULL) };
    format!(
        r#"<!doctype html><html data-theme="{scheme}"><head><meta charset="utf-8"><style>{CSS}</style></head><body>
<div id="bar">
<button id="zo" title="Smaller text (Cmd -)">A&minus;</button><span id="zl" title="Reset zoom (Cmd 0)"></span><button id="zi" title="Larger text (Cmd +)">A+</button>
<span class="sep"></span>
<span class="wi" title="Maximum width">&#8596;</span><input id="ws" type="range" min="{WIDTH_MIN}" max="{WIDTH_FULL}" step="20" value="{width}" title="Maximum width"><span id="wl"></span>
<span class="sep"></span>
<button id="tt" title="Switch light / dark"><span class="sun">&#9728;</span><span class="moon">&#9790;</span></button>
</div>
<div id="md">{body}</div>
<script>
(function() {{
  var root = document.documentElement, md = document.getElementById('md');
  var zoom = {zoom};
  function send(m) {{ if (window.ipc) window.ipc.postMessage(m); }}
  function applyZoom() {{
    root.style.setProperty('--z', zoom);
    document.getElementById('zl').textContent = Math.round(zoom * 100) + '%';
  }}
  function setZoom(z, anchor) {{
    z = Math.min(3, Math.max(0.5, Math.round(z * 100) / 100));
    if (z === zoom) return;
    // keep the text under the pointer (or the top of the view) in place
    var ay = anchor === undefined ? 0 : anchor, docY = window.scrollY + ay, ratio = z / zoom;
    zoom = z; applyZoom();
    window.scrollTo(window.scrollX, docY * ratio - ay);
    send('zoom:' + zoom);
  }}
  function applyWidth(w) {{
    var full = w >= {WIDTH_FULL};
    md.style.maxWidth = full ? 'none' : w + 'px';
    document.getElementById('wl').textContent = full ? 'Full' : w + 'px';
  }}
  var ws = document.getElementById('ws');
  ws.addEventListener('input', function() {{ applyWidth(+ws.value); }});
  ws.addEventListener('change', function() {{ send('width:' + (+ws.value >= {WIDTH_FULL} ? 0 : ws.value)); }});
  document.getElementById('zi').onclick = function() {{ setZoom(zoom + 0.1); }};
  document.getElementById('zo').onclick = function() {{ setZoom(zoom - 0.1); }};
  document.getElementById('zl').onclick = function() {{ setZoom(1); }};
  document.getElementById('tt').onclick = function() {{
    var t = root.dataset.theme === 'dark' ? 'light' : 'dark';
    root.dataset.theme = t; send('theme:' + t);
  }};
  // Cmd/Ctrl + wheel zooms; a trackpad pinch arrives as a ctrl+wheel too
  window.addEventListener('wheel', function(e) {{
    if (!e.metaKey && !e.ctrlKey) return;
    e.preventDefault();
    setZoom(zoom * Math.exp(-e.deltaY * (e.ctrlKey && !e.metaKey ? 0.01 : 0.002)), e.clientY);
  }}, {{ passive: false }});
  // WebKit reports a trackpad pinch as gesture events
  var g0 = 1;
  window.addEventListener('gesturestart', function(e) {{ e.preventDefault(); g0 = zoom; }});
  window.addEventListener('gesturechange', function(e) {{ e.preventDefault(); setZoom(g0 * e.scale, e.clientY); }});
  window.addEventListener('keydown', function(e) {{
    if (!e.metaKey && !e.ctrlKey) return;
    if (e.key === '=' || e.key === '+') {{ setZoom(zoom + 0.1); e.preventDefault(); }}
    else if (e.key === '-') {{ setZoom(zoom - 0.1); e.preventDefault(); }}
    else if (e.key === '0') {{ setZoom(1); e.preventDefault(); }}
    // the native Copy / Select All key equivalents need an app Edit menu the editor doesn't have
    else if (e.key === 'c' || e.key === 'C') {{
      var t = window.getSelection().toString();
      if (t) {{ send('copy:' + t); e.preventDefault(); }}
    }}
    else if (e.key === 'a' || e.key === 'A') {{
      var r = document.createRange(); r.selectNodeContents(md);
      var s = window.getSelection(); s.removeAllRanges(); s.addRange(r); e.preventDefault();
    }}
  }});
  applyZoom(); applyWidth(+ws.value);
}})();
</script></body></html>"#,
        scheme = view.scheme,
        zoom = view.zoom.clamp(0.5, 3.0),
        body = render_body(md, base),
    )
}

/// Script that switches the page's colour scheme.
pub fn theme_script(scheme: &str) -> String {
    format!("document.documentElement.dataset.theme='{scheme}';")
}

const CSS: &str = r#"
:root, [data-theme=light] {
  color-scheme: light;
  --bg: #fbfbfd; --fg: #24292f; --muted: #5d6673; --rule: #d9dee5; --soft: #f1f3f7;
  --h1: #3b5bdb; --h2: #0c8599; --h3: #7048e8; --h4: #c2255c;
  --link: #1971c2; --code: #b02a6b; --quote: #4dabf7; --quote-bg: #f1f7fe; --th: #eef2fc; --mark: #3b5bdb;
}
[data-theme=dark] {
  color-scheme: dark;
  --bg: #17191e; --fg: #d6dae1; --muted: #9098a5; --rule: #2e333c; --soft: #21252d;
  --h1: #91a7ff; --h2: #3bc9db; --h3: #b197fc; --h4: #f783ac;
  --link: #74c0fc; --code: #f59fc6; --quote: #4dabf7; --quote-bg: rgba(77,171,247,.07); --th: #1f2533; --mark: #91a7ff;
}
html, body { background: var(--bg); color: var(--fg); margin: 0; transition: background .15s, color .15s; }
body { font: calc(15px * var(--z, 1))/1.65 -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif; }
#md { max-width: 860px; margin: 0 auto; padding: 52px 36px 72px; overflow-wrap: break-word; }
h1, h2, h3, h4, h5, h6 { margin: 1.5em 0 .6em; line-height: 1.25; font-weight: 650; }
#md > :first-child { margin-top: 0; }
h1 { color: var(--h1); font-size: 2em; padding-bottom: .3em; border-bottom: 2px solid; border-image: linear-gradient(90deg, var(--h1), transparent 80%) 1; }
h2 { color: var(--h2); font-size: 1.5em; padding-bottom: .25em; border-bottom: 1px solid; border-image: linear-gradient(90deg, var(--h2), transparent 70%) 1; }
h3 { color: var(--h3); font-size: 1.25em; }
h4 { color: var(--h4); font-size: 1.05em; }
h5, h6 { color: var(--muted); font-size: .95em; }
a { color: var(--link); text-decoration: none; border-bottom: 1px solid transparent; }
a:hover { border-bottom-color: var(--link); }
strong { font-weight: 650; }
li::marker { color: var(--mark); }
code, pre { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: .87em; }
pre code { font-size: 1em; }
code { color: var(--code); background: var(--soft); padding: .15em .4em; border-radius: 4px; }
pre { background: var(--soft); border: 1px solid var(--rule); padding: 12px 16px; border-radius: 8px; overflow-x: auto; line-height: 1.5; }
pre code { color: var(--fg); background: none; padding: 0; }
blockquote { margin: 0 0 1em; padding: .4em 1em; border-left: 4px solid var(--quote); background: var(--quote-bg); border-radius: 0 6px 6px 0; color: var(--muted); }
blockquote > :first-child { margin-top: 0; } blockquote > :last-child { margin-bottom: 0; }
table { border-collapse: collapse; margin: 1em 0; display: block; overflow-x: auto; }
th, td { border: 1px solid var(--rule); padding: 6px 13px; }
th { background: var(--th); font-weight: 650; }
tr:nth-child(even) td { background: var(--soft); }
img { max-width: 100%; border-radius: 4px; }
hr { border: 0; height: 2px; margin: 2em 0; background: linear-gradient(90deg, transparent, var(--rule), transparent); }
input[type=checkbox] { accent-color: var(--h1); margin-right: .45em; }
#bar { position: fixed; top: 10px; right: 14px; z-index: 10; display: flex; align-items: center; gap: 4px; padding: 3px 6px;
  font: 12px -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; color: var(--muted);
  background: var(--soft); border: 1px solid var(--rule); border-radius: 16px; opacity: .45; transition: opacity .15s; }
#bar:hover { opacity: 1; }
#bar button { border: 0; background: none; color: var(--muted); font: inherit; font-size: 13px; cursor: pointer; padding: 2px 6px; border-radius: 10px; }
#bar button:hover { background: var(--rule); color: var(--fg); }
#zl { min-width: 36px; text-align: center; cursor: pointer; font-variant-numeric: tabular-nums; }
#wl { min-width: 44px; font-variant-numeric: tabular-nums; }
#ws { width: 90px; accent-color: var(--h1); }
#bar .sep { width: 1px; height: 14px; background: var(--rule); margin: 0 3px; }
#bar .wi { font-size: 13px; }
#md { max-width: 860px; }
[data-theme=light] #tt .sun, [data-theme=dark] #tt .moon { display: none; }
"#;

/// Script that swaps in a new body, keeping the scroll position.
pub fn update_script(md: &str, base: Option<&Path>) -> String {
    let body = serde_json::to_string(&render_body(md, base)).unwrap_or_default();
    format!("(function(){{var y=window.scrollY;document.getElementById('md').innerHTML={body};window.scrollTo(0,y);}})();")
}

fn inline_image(base: &Path, url: &str) -> Option<String> {
    if url.contains("://") || url.starts_with("data:") || url.starts_with('#') {
        return None;
    }
    let path = base.join(url.split(['?', '#']).next()?);
    let mime = match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        _ => return None,
    };
    if std::fs::metadata(&path).ok()?.len() > MAX_INLINE_IMAGE {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    Some(format!("data:{mime};base64,{}", base64(&bytes)))
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_gfm() {
        let h = render_body("# Hi\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n\n~~x~~", None);
        assert!(h.contains("<h1>Hi</h1>"));
        assert!(h.contains("<table>"));
        assert!(h.contains("checkbox"));
        assert!(h.contains("<del>x</del>"));
    }

    #[test]
    fn base64_matches_reference() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}

