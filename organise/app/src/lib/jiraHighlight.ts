// Colours the Jira ticket number at the start of an item's editable text, without touching the text itself:
// a CSS Custom Highlight (one per colour) over the first characters of the row's text node.

const byColor = new Map<string, Highlight>();
let sheet: HTMLStyleElement | null = null;

function highlightFor(color: string): Highlight | null {
  if (typeof CSS === "undefined" || !("highlights" in CSS) || typeof Highlight === "undefined") return null;
  let h = byColor.get(color);
  if (!h) {
    h = new Highlight();
    const name = `jira-${byColor.size}`;
    byColor.set(color, h);
    CSS.highlights.set(name, h);
    sheet ??= document.head.appendChild(document.createElement("style"));
    sheet.append(`::highlight(${name}) { color: ${color}; }\n`);
  }
  return h;
}

/** Colours characters [start, end) of `el`'s text; returns a function that removes the colour. */
export function markTicket(el: HTMLElement, start: number, end: number, color: string): () => void {
  const text = el.firstChild;
  const h = highlightFor(color);
  if (!h || !(text instanceof Text) || text.data.length < end) return () => {};
  const r = new Range();
  r.setStart(text, start);
  r.setEnd(text, end);
  h.add(r);
  return () => h.delete(r);
}
