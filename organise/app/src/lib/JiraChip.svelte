<script lang="ts">
  // "JIRA" link for an item whose text starts with a ticket number (prefixes, URL and label are in Settings › Jira).
  import { app, jiraTicket, openUrl } from "./state.svelte";

  let { text, small = false }: { text: string; small?: boolean } = $props();
  const t = $derived(jiraTicket(text, app.doc.settings.jira));
</script>

{#if t}
  <button
    class="jira"
    class:small
    tabindex="-1"
    title="Open {t.key} in Jira"
    onpointerdown={(e) => e.stopPropagation()}
    onclick={(e) => {
      e.stopPropagation();
      openUrl(t.url);
    }}
  >
    {t.label}
  </button>
{/if}

<style>
  .jira {
    --j: #2f6fdf;
    display: inline-flex;
    align-items: center;
    height: 22px;
    padding: 0 8px;
    border-radius: 6px;
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: 0.03em;
    flex: none;
    color: var(--j);
    background: color-mix(in srgb, var(--j) 14%, transparent);
    cursor: pointer;
  }
  .jira:hover {
    background: color-mix(in srgb, var(--j) 26%, transparent);
  }
  .jira.small {
    height: 19px;
    padding: 0 6px;
    font-size: 10.5px;
  }
</style>
