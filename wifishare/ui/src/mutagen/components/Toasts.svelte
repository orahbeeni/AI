<script lang="ts">
  import { app, dismissToast } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";
</script>

<div class="toasts" aria-live="polite">
  {#each app.toasts as t (t.id)}
    <div class="toast {t.kind}">
      <Icon name={t.kind === "ok" ? "check" : t.kind === "error" ? "error" : "info"} />
      <span class="text">{t.text}</span>
      {#if t.action}
        <button class="link" onclick={() => { t.action?.run(); dismissToast(t.id); }}>{t.action.label}</button>
      {/if}
      <button class="close" onclick={() => dismissToast(t.id)} aria-label="Dismiss"><Icon name="x" size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts { position: fixed; right: 18px; bottom: 18px; display: flex; flex-direction: column; gap: 8px; z-index: 80; max-width: 440px; }
  .toast {
    display: flex; gap: 10px; align-items: flex-start; padding: 10px 12px; border-radius: 10px; background: var(--panel);
    border: 1px solid var(--line); box-shadow: var(--shadow-lg); font-size: 13px; animation: slide 0.18s ease-out;
  }
  .toast :global(.icon) { margin-top: 1px; }
  .ok :global(.icon:first-child) { color: var(--ok); }
  .error { border-color: color-mix(in srgb, var(--err) 40%, var(--line)); }
  .error :global(.icon:first-child) { color: var(--err); }
  .info :global(.icon:first-child) { color: var(--accent); }
  .text { flex: 1; white-space: pre-wrap; word-break: break-word; }
  .close { color: var(--muted); padding: 0; background: none; border: 0; }
  .link { background: none; border: 0; color: var(--accent); font-weight: 600; padding: 0; }
  @keyframes slide { from { transform: translateY(8px); opacity: 0; } }
</style>
