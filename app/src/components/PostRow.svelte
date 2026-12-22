<script lang="ts">
  import { labelClass, type Summary } from "../lib/api";
  import { app, toggleTerm, relTime } from "../lib/state.svelte";

  let { s, selected = false, onclick }: { s: Summary; selected?: boolean; onclick: () => void } = $props();
  const many = $derived(app.forums.length > 1);
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div class={["row", { sel: selected, old: s.level === 2 }]} role="button" tabindex="-1" {onclick}>
  <span class="kind {labelClass(s.label)}" title={s.label}>{s.label}</span>
  <div class="main">
    <div class="title">
      {#if s.is_comment}<span class="in muted">↳ on {s.root_headline}:</span>{/if}
      <span class="t">{s.headline}</span>
    </div>
    <div class="meta">
      <span class="mono muted">{many ? `${s.forum}:` : ""}{s.id}</span>
      {#if s.status}<span class="status {s.status}">{s.status}</span>{/if}
      {#if s.level === 2}<span class="flag superseded">superseded</span>{:else if s.gone}<span class="flag gone">gone</span>{:else if s.level === 1}<span class="flag stale">stale</span>{/if}
      {#if s.waiting}<span class="flag waiting" title="waiting on {s.to}">waiting on {s.to}</span>{/if}
      {#each s.tags.filter((t) => t !== s.label) as t}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <span class="tag" role="button" tabindex="-1" onclick={(e) => (e.stopPropagation(), toggleTerm(`tag:${t}`))}>#{t}</span>
      {/each}
    </div>
  </div>
  <div class="side">
    <span class={["who", { agent: s.agent }]} title={s.author}>{s.agent ? "◆ " : ""}{s.author}</span>
    <span class="muted mono" title={s.created}>{relTime(s.created)}</span>
    {#if s.comments}<span class="muted mono" title="comments">↩ {s.comments}</span>{/if}
    {#if s.commits}<span class="muted mono" title="commits">⎇ {s.commits}</span>{/if}
  </div>
</div>

<style>
  .row {
    display: grid;
    grid-template-columns: 78px minmax(0, 1fr) auto;
    gap: 12px;
    align-items: start;
    padding: 8px 16px;
    border-left: 2px solid transparent;
    cursor: pointer;
  }
  .row:hover {
    background: var(--bg-dark);
  }
  .row.sel {
    background: var(--highlight);
    border-left-color: var(--blue);
  }
  .row.old {
    opacity: 0.55;
  }
  .kind {
    justify-self: start;
    margin-top: 2px;
    max-width: 78px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .title {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .t {
    color: var(--fg);
  }
  .in {
    font-size: 12.5px;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    margin-top: 2px;
  }
  .side {
    display: flex;
    gap: 10px;
    align-items: center;
    font-size: 12px;
    white-space: nowrap;
    margin-top: 2px;
  }
  .who {
    color: var(--fg-dim);
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .who.agent {
    color: var(--cyan);
  }
</style>
