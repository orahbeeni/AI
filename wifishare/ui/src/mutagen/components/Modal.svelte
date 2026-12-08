<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  let { title, width = 560, onclose, children, footer, sub }: {
    title: string;
    width?: number;
    onclose: () => void;
    children: Snippet;
    footer?: Snippet;
    sub?: Snippet;
  } = $props();

  function key(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      onclose();
    }
  }
</script>

<svelte:window onkeydown={key} />

<div class="backdrop" role="presentation" onmousedown={(e) => e.target === e.currentTarget && onclose()}>
  <div class="modal" style="width:min({width}px, calc(100vw - 40px))" role="dialog" aria-modal="true" aria-label={title}>
    <header>
      <div>
        <h2>{title}</h2>
        {#if sub}<div class="sub">{@render sub()}</div>{/if}
      </div>
      <button class="icon-btn" onclick={onclose} aria-label="Close"><Icon name="x" /></button>
    </header>
    <div class="content">{@render children()}</div>
    {#if footer}<footer>{@render footer()}</footer>{/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed; inset: 0; background: rgb(10 12 20 / 0.45); display: grid; place-items: center; z-index: 60;
    animation: fade 0.12s ease-out; backdrop-filter: blur(2px);
  }
  .modal {
    background: var(--panel); border: 1px solid var(--line); border-radius: 14px; box-shadow: var(--shadow-lg);
    max-height: calc(100vh - 48px); display: flex; flex-direction: column; animation: pop 0.14s ease-out;
  }
  header { display: flex; justify-content: space-between; align-items: flex-start; padding: 16px 18px 10px; gap: 12px; }
  h2 { margin: 0; font-size: 16px; font-weight: 650; }
  .sub { color: var(--muted); font-size: 12.5px; margin-top: 3px; }
  .content { padding: 4px 18px 16px; overflow: auto; }
  footer { display: flex; justify-content: flex-end; gap: 8px; padding: 12px 18px; border-top: 1px solid var(--line); align-items: center; }
  @keyframes fade { from { opacity: 0; } }
  @keyframes pop { from { transform: scale(0.98); opacity: 0; } }
</style>
