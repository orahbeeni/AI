// Jira ticket numbers inside editable text (items, list titles), without touching the text itself:
// CSS Custom Highlights over the row's text node. Every ticket number is underlined like a link; one at the very
// start also takes the category's colour. Cmd+Enter (Ctrl+Enter on Windows/Linux) or Cmd/Ctrl+click on one opens it.

import { app, jiraAt, jiraTicket, jiraTickets, openUrl } from "./state.svelte";
import { caretOffset } from "./caret";

const supported = () => typeof CSS !== "undefined" && "highlights" in CSS && typeof Highlight !== "undefined";
let sheet: HTMLStyleElement | null = null;
function rule(css: string) {
  sheet ??= document.head.appendChild(document.createElement("style"));
  sheet.append(css + "\n");
}

const byColor = new Map<string, Highlight>();
function colorHighlight(color: string): Highlight | null {
  if (!supported()) return null;
  let h = byColor.get(color);
  if (!h) {
    h = new Highlight();
    const name = `jira-${byColor.size}`;
    byColor.set(color, h);
    CSS.highlights.set(name, h);
    rule(`::highlight(${name}) { color: ${color}; }`);
  }
  return h;
}

let linkH: Highlight | null = null;
function linkHighlight(): Highlight | null {
  if (!supported()) return null;
  if (!linkH) {
    linkH = new Highlight();
    CSS.highlights.set("jira-link", linkH);
    rule(`::highlight(jira-link) { text-decoration: underline; text-decoration-color: color-mix(in srgb, currentColor 55%, transparent); text-underline-offset: 3px; }`);
  }
  return linkH;
}

function range(el: HTMLElement, start: number, end: number): Range | null {
  const text = el.firstChild;
  if (!(text instanceof Text) || text.data.length < end) return null;
  const r = new Range();
  r.setStart(text, start);
  r.setEnd(text, end);
  return r;
}

/** Marks the ticket numbers in `el` (whose text is `text`); returns a function that takes the marks off. */
export function markTickets(el: HTMLElement, text: string, color: string | undefined): () => void {
  if (!supported() || el.textContent !== text) return () => {};
  const jira = app.doc.settings.jira;
  const added: [Highlight, Range][] = [];
  const add = (h: Highlight | null, r: Range | null) => {
    if (h && r) {
      h.add(r);
      added.push([h, r]);
    }
  };
  for (const t of jiraTickets(text, jira)) add(linkHighlight(), range(el, t.start, t.end));
  const lead = jiraTicket(text, jira);
  if (lead && color) add(colorHighlight(color), range(el, lead.start, lead.end));
  return () => added.forEach(([h, r]) => h.delete(r));
}

/** Cmd/Ctrl+Enter or Cmd/Ctrl+click with the caret on a ticket number: opens it and returns true. */
export function openTicketAtCaret(el: HTMLElement, text: string): boolean {
  const t = jiraAt(text, caretOffset(el), app.doc.settings.jira);
  if (!t) return false;
  openUrl(t.url);
  return true;
}
