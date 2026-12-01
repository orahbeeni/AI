<script lang="ts">
  // Notes in Markdown with live preview: the cursor's line shows Markdown, the others show it formatted.
  // Undo stays with the app (Ctrl+Z undoes notes like any other change), so the editor keeps no history of its own.
  import { onDestroy, onMount } from "svelte";
  import { EditorState } from "@codemirror/state";
  import { EditorView, keymap, placeholder as cmPlaceholder, drawSelection } from "@codemirror/view";
  import { defaultKeymap } from "@codemirror/commands";
  import { markdown, markdownLanguage, markdownKeymap } from "@codemirror/lang-markdown";
  import { livePreview, previewTheme } from "./livePreview";
  import { jiraNotes } from "./jiraNotes";
  import { openUrl } from "./state.svelte";

  let { value, onchange, placeholder = "" }: { value: string; onchange: (v: string) => void; placeholder?: string } = $props();

  let host: HTMLDivElement;
  let view: EditorView | undefined;

  onMount(() => {
    view = new EditorView({
      parent: host,
      state: EditorState.create({
        doc: value,
        extensions: [
          markdown({ base: markdownLanguage }),
          livePreview(openUrl),
          previewTheme,
          EditorView.lineWrapping,
          drawSelection(),
          cmPlaceholder(placeholder),
          jiraNotes,
          keymap.of([...markdownKeymap, ...defaultKeymap]),
          EditorView.contentAttributes.of({ spellcheck: "true", "aria-label": "Notes" }),
          EditorView.updateListener.of((u) => {
            if (u.docChanged) onchange(u.state.doc.toString());
          }),
        ],
      }),
    });
  });

  onDestroy(() => view?.destroy());

  // the note changed from outside (another item opened, undo, another window): show it
  $effect(() => {
    const v = value;
    if (view && view.state.doc.toString() !== v) {
      const head = Math.min(view.state.selection.main.head, v.length);
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: v }, selection: { anchor: head } });
    }
  });
</script>

<div class="notes-editor" bind:this={host}></div>

<style>
  .notes-editor {
    flex: 1 1 auto;
    min-height: 140px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--chip) 70%, var(--bg));
    display: flex;
    overflow: auto;
    cursor: text;
  }
  .notes-editor :global(.cm-editor) {
    flex: 1;
    min-width: 0;
    outline: none;
    background: transparent;
    color: var(--text);
    font: inherit;
    line-height: 1.5;
  }
  .notes-editor :global(.cm-scroller) {
    font-family: inherit;
    line-height: 1.5;
  }
  .notes-editor :global(.cm-content) {
    padding: 10px 0;
    caret-color: var(--text);
  }
  .notes-editor :global(.cm-line) {
    padding: 0 12px;
  }
  .notes-editor :global(.cm-cursor) {
    border-left-color: var(--text);
  }
  .notes-editor :global(.cm-selectionBackground),
  .notes-editor :global(.cm-focused .cm-selectionBackground) {
    background: color-mix(in srgb, var(--accent) 28%, transparent) !important;
  }
  .notes-editor :global(.cm-placeholder) {
    color: var(--text3);
  }
</style>
