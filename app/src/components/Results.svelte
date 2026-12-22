<script lang="ts">
  import { app, openThread, toggleTerm, relTime } from "../lib/state.svelte";
  import PostRow from "./PostRow.svelte";

  const r = $derived(app.results);

  $effect(() => {
    // Keep the selected row in view when moving with j/k.
    void app.sel;
    document.querySelector(".results .sel")?.scrollIntoView({ block: "nearest" });
  });
</script>

<div class="results">
  {#if r}
    {#if r.hits.length === 0}
      <div class="empty">
        <p>Nothing matches.</p>
        {#if r.hidden_stale || r.hidden_superseded}
          <p class="muted">But {r.hidden_stale} stale and {r.hidden_superseded} superseded posts do.</p>
        {/if}
      </div>
    {/if}
    {#each r.hits as h, i (h.forum + h.id)}
      <PostRow s={h} selected={i === app.sel} onclick={() => { app.sel = i; void openThread(h.forum, h.id); }} />
    {/each}
    {#if (r.hidden_stale && r.depth < 1) || (r.hidden_superseded && r.depth < 2)}
      <div class="hidden">
        {#if r.hidden_stale && r.depth < 1}
          <button class="ghost" onclick={() => (app.depth = 1)}>+{r.hidden_stale} stale</button>
        {/if}
        {#if r.hidden_superseded && r.depth < 2}
          <button class="ghost" onclick={() => (app.depth = 2)}>+{r.hidden_superseded} superseded</button>
        {/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  .results {
    padding: 6px 0 20px;
  }
  .empty {
    padding: 40px;
    text-align: center;
    color: var(--fg-dim);
  }
  .hidden {
    display: flex;
    gap: 8px;
    padding: 10px 16px;
    font: 12px var(--mono);
  }
  .hidden button {
    color: var(--orange);
  }
</style>
