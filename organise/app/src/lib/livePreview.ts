// Obsidian-style live preview for Markdown in CodeMirror: the lines the cursor is on show the Markdown as typed;
// every other line hides the marks (#, **, `, [](…), > …) and shows the result (headings, bold, links,
// bullets, checkboxes, rules).

import { syntaxTree } from "@codemirror/language";
import type { Range } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, ViewPlugin, type ViewUpdate, WidgetType } from "@codemirror/view";

class Bullet extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const s = document.createElement("span");
    s.className = "cm-md-bullet";
    s.textContent = "•";
    return s;
  }
}

class Check extends WidgetType {
  constructor(
    readonly done: boolean,
    readonly pos: number,
  ) {
    super();
  }
  eq(o: Check) {
    return o.done === this.done && o.pos === this.pos;
  }
  toDOM() {
    const s = document.createElement("span");
    s.className = "cm-md-check" + (this.done ? " on" : "");
    s.dataset.pos = String(this.pos);
    s.setAttribute("aria-label", this.done ? "Done" : "Not done");
    return s;
  }
  ignoreEvent() {
    return false;
  }
}

class Rule extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const s = document.createElement("span");
    s.className = "cm-md-hr";
    return s;
  }
}

const hide = Decoration.replace({});
const bullet = Decoration.replace({ widget: new Bullet() });
const rule = Decoration.replace({ widget: new Rule() });
const mark = (cls: string, attrs?: Record<string, string>) => Decoration.mark({ class: cls, attributes: attrs });
const line = (cls: string) => Decoration.line({ class: cls });

/** line numbers the cursor or a selection touches (none while the editor isn't focused: all of it is previewed) */
function activeLines(view: EditorView): Set<number> {
  const out = new Set<number>();
  if (!view.hasFocus) return out;
  for (const r of view.state.selection.ranges) {
    const a = view.state.doc.lineAt(r.from).number;
    const b = view.state.doc.lineAt(r.to).number;
    for (let n = a; n <= b; n++) out.add(n);
  }
  return out;
}

function build(view: EditorView): DecorationSet {
  const st = view.state;
  const active = activeLines(view);
  const on = (pos: number) => active.has(st.doc.lineAt(pos).number);
  const out: Range<Decoration>[] = [];

  for (const { from, to } of view.visibleRanges) {
    syntaxTree(st).iterate({
      from,
      to,
      enter: (n) => {
        const name = n.name;
        const h = /^(ATXHeading|SetextHeading)(\d)$/.exec(name);
        if (h) {
          out.push(line(`cm-md-h cm-md-h${h[2]}`).range(st.doc.lineAt(n.from).from));
          return;
        }
        switch (name) {
          case "HeaderMark": {
            if (on(n.from)) return;
            const end = st.sliceDoc(n.to, n.to + 1) === " " ? n.to + 1 : n.to;
            if (end > n.from) out.push(hide.range(n.from, end));
            return;
          }
          case "StrongEmphasis":
            out.push(mark("cm-md-strong").range(n.from, n.to));
            return;
          case "Emphasis":
            out.push(mark("cm-md-em").range(n.from, n.to));
            return;
          case "Strikethrough":
            out.push(mark("cm-md-strike").range(n.from, n.to));
            return;
          case "InlineCode":
            out.push(mark("cm-md-code").range(n.from, n.to));
            return;
          case "EmphasisMark":
          case "StrikethroughMark":
            if (!on(n.from)) out.push(hide.range(n.from, n.to));
            return;
          case "CodeMark":
            if (n.node.parent?.name === "InlineCode" && !on(n.from)) out.push(hide.range(n.from, n.to));
            return;
          case "Link": {
            const url = n.node.getChild("URL");
            const marks = n.node.getChildren("LinkMark");
            const href = url ? st.sliceDoc(url.from, url.to) : "";
            if (on(n.from) || marks.length < 2) {
              if (href) out.push(mark("cm-md-link-src").range(n.from, n.to));
              return;
            }
            // [text](url): show only "text", styled as a link that opens url
            const textFrom = marks[0].to;
            const textTo = marks[1].from;
            out.push(hide.range(n.from, textFrom));
            if (textTo > textFrom) out.push(mark("cm-md-link", { "data-url": href }).range(textFrom, textTo));
            out.push(hide.range(textTo, n.to));
            return false;
          }
          case "URL":
            // a bare address (or <address>) outside [text](url)
            if (n.node.parent?.name !== "Link") out.push(mark("cm-md-link", { "data-url": st.sliceDoc(n.from, n.to) }).range(n.from, n.to));
            return;
          case "ListMark": {
            const t = st.sliceDoc(n.from, n.to);
            const task = n.node.parent?.getChild("Task");
            if (on(n.from) || !/^[-*+]$/.test(t)) return;
            // "- [ ]" shows just the checkbox; "- " shows a bullet
            if (task) out.push(hide.range(n.from, Math.min(n.to + 1, task.from)));
            else out.push(bullet.range(n.from, n.to));
            return;
          }
          case "TaskMarker": {
            const done = /x/i.test(st.sliceDoc(n.from, n.to));
            if (done) out.push(line("cm-md-done").range(st.doc.lineAt(n.from).from));
            if (!on(n.from)) out.push(Decoration.replace({ widget: new Check(done, n.from) }).range(n.from, n.to));
            return;
          }
          case "QuoteMark":
            out.push(line("cm-md-quote").range(st.doc.lineAt(n.from).from));
            if (!on(n.from)) out.push(hide.range(n.from, st.sliceDoc(n.to, n.to + 1) === " " ? n.to + 1 : n.to));
            return;
          case "HorizontalRule":
            if (!on(n.from)) out.push(rule.range(n.from, n.to));
            return;
          case "FencedCode": {
            const a = st.doc.lineAt(n.from).number;
            const b = st.doc.lineAt(n.to).number;
            for (let k = a; k <= b; k++) out.push(line("cm-md-codeblock").range(st.doc.line(k).from));
            return false;
          }
        }
      },
    });
  }
  return Decoration.set(out, true);
}

function toggleTask(view: EditorView, pos: number) {
  const cur = view.state.sliceDoc(pos, pos + 3);
  view.dispatch({ changes: { from: pos, to: pos + 3, insert: /x/i.test(cur) ? "[ ]" : "[x]" } });
}

export function livePreview(openUrl: (url: string) => void) {
  return ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;
      constructor(view: EditorView) {
        this.decorations = build(view);
      }
      update(u: ViewUpdate) {
        if (u.docChanged || u.selectionSet || u.viewportChanged || u.focusChanged || syntaxTree(u.startState) !== syntaxTree(u.state))
          this.decorations = build(u.view);
      }
    },
    {
      decorations: (v) => v.decorations,
      eventHandlers: {
        mousedown(e: MouseEvent, view: EditorView) {
          const t = e.target as HTMLElement;
          const check = t.closest<HTMLElement>(".cm-md-check");
          if (check) {
            e.preventDefault();
            toggleTask(view, Number(check.dataset.pos));
            return true;
          }
          const link = t.closest<HTMLElement>(".cm-md-link");
          const url = link?.dataset.url;
          if (url) {
            e.preventDefault();
            openUrl(/^[a-z][a-z0-9+.-]*:/i.test(url) ? url : `https://${url}`);
            return true;
          }
          return false;
        },
      },
    },
  );
}

export const previewTheme = EditorView.theme({
  ".cm-md-h": { fontWeight: "700", lineHeight: "1.35" },
  ".cm-md-h1": { fontSize: "1.45em" },
  ".cm-md-h2": { fontSize: "1.28em" },
  ".cm-md-h3": { fontSize: "1.14em" },
  ".cm-md-h4, .cm-md-h5, .cm-md-h6": { fontSize: "1em" },
  ".cm-md-strong": { fontWeight: "700" },
  ".cm-md-em": { fontStyle: "italic" },
  ".cm-md-strike": { textDecoration: "line-through", color: "var(--text2)" },
  ".cm-md-code": {
    fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
    fontSize: "0.9em",
    background: "var(--chip)",
    borderRadius: "4px",
    padding: "1px 3px",
  },
  ".cm-md-codeblock": {
    fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
    fontSize: "0.9em",
    background: "var(--chip)",
  },
  ".cm-md-link": { color: "var(--accent)", textDecoration: "underline", textUnderlineOffset: "2px", cursor: "pointer" },
  ".cm-md-link-src": { color: "var(--accent)" },
  ".cm-md-bullet": { color: "var(--text2)", display: "inline-block", width: "0.9em" },
  ".cm-md-check": {
    display: "inline-block",
    width: "13px",
    height: "13px",
    margin: "0 2px -2px 0",
    border: "1.5px solid var(--line-strong)",
    borderRadius: "4px",
    cursor: "pointer",
    boxSizing: "border-box",
  },
  ".cm-md-check.on": {
    background: "var(--accent)",
    borderColor: "var(--accent)",
    backgroundImage:
      "url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12'%3E%3Cpath d='M2.5 6.2l2.3 2.3 4.7-5' fill='none' stroke='white' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E\")",
  },
  ".cm-md-done": { color: "var(--text3)" },
  ".cm-md-quote": {
    background: "linear-gradient(var(--line-strong), var(--line-strong)) 12px 0 / 3px 100% no-repeat",
    paddingLeft: "24px !important",
    color: "var(--text2)",
  },
  ".cm-md-hr": { display: "inline-block", width: "100%", borderTop: "1px solid var(--line-strong)", verticalAlign: "middle" },
});

