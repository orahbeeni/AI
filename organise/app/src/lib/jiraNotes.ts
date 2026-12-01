// Jira ticket numbers in notes (CodeMirror): underlined like links; Cmd+Enter (Ctrl+Enter on Windows/Linux) with the
// cursor on one, or Cmd/Ctrl+click on one, opens it.

import type { Range } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, ViewPlugin, type ViewUpdate, keymap } from "@codemirror/view";
import { app, jiraAt, jiraTickets, openUrl } from "./state.svelte";

function build(view: EditorView): DecorationSet {
  const jira = app.doc.settings.jira;
  const out: Range<Decoration>[] = [];
  for (const { from, to } of view.visibleRanges) {
    let pos = from;
    while (pos <= to) {
      const line = view.state.doc.lineAt(pos);
      for (const t of jiraTickets(line.text, jira))
        out.push(Decoration.mark({ class: "cm-jira", attributes: { "data-url": t.url, title: `${t.key}: Cmd/Ctrl+Enter or Cmd/Ctrl+click opens it` } }).range(line.from + t.start, line.from + t.end));
      pos = line.to + 1;
    }
  }
  return Decoration.set(out, true);
}

const marks = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = build(view);
    }
    update(u: ViewUpdate) {
      if (u.docChanged || u.viewportChanged) this.decorations = build(u.view);
    }
  },
  {
    decorations: (v) => v.decorations,
    eventHandlers: {
      mousedown(e: MouseEvent) {
        if (!(e.metaKey || e.ctrlKey)) return false;
        const url = (e.target as HTMLElement).closest<HTMLElement>(".cm-jira")?.dataset.url;
        if (!url) return false;
        e.preventDefault();
        openUrl(url);
        return true;
      },
    },
  },
);

function openAtCursor(view: EditorView): boolean {
  const head = view.state.selection.main.head;
  const line = view.state.doc.lineAt(head);
  const t = jiraAt(line.text, head - line.from, app.doc.settings.jira);
  if (!t) return false; // not on a ticket: Mod-Enter does what it normally does
  openUrl(t.url);
  return true;
}

export const jiraNotes = [
  marks,
  keymap.of([{ key: "Mod-Enter", run: openAtCursor }]),
  EditorView.theme({
    ".cm-jira": {
      textDecoration: "underline",
      textDecorationColor: "color-mix(in srgb, currentColor 55%, transparent)",
      textUnderlineOffset: "3px",
    },
  }),
];
