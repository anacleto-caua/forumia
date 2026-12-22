<script lang="ts">
  import { api, labelClass, type Summary } from "../lib/api";
  import { app, openEntry } from "../lib/state.svelte";

  let q = $state("");
  let hits = $state<Summary[]>([]);
  let sel = $state(0);

  $effect(() => {
    const p = q;
    if (!p.trim()) {
      api.search("is:root sort:active", 0, 15).then((r) => (hits = r.hits));
      return;
    }
    api.quickOpen(p, 15).then((h) => {
      if (p === q) {
        hits = h;
        sel = 0;
      }
    });
  });

  function choose(h: Summary | undefined) {
    if (!h) return;
    app.quickOpen = false;
    void openEntry(h.forum, h.id);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "ArrowDown") (e.preventDefault(), (sel = Math.min(sel + 1, hits.length - 1)));
    else if (e.key === "ArrowUp") (e.preventDefault(), (sel = Math.max(sel - 1, 0)));
    else if (e.key === "Enter") choose(hits[sel]);
  }

  function focus(el: HTMLInputElement) {
    el.focus();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onclick={() => (app.quickOpen = false)}>
  <div class="box" onclick={(e) => e.stopPropagation()}>
    <input {@attach focus} bind:value={q} placeholder="Jump to an entry by title or id…" onkeydown={onKey} spellcheck="false" />
    <ul>
      {#each hits as h, i (h.forum + h.id)}
        <li>
          <button class={["ghost", { on: i === sel }]} onmouseenter={() => (sel = i)} onclick={() => choose(h)}>
            <span class="kind {labelClass(h.label)}">{h.label}</span>
            <span class="t">{h.headline}</span>
            {#if h.status}<span class="status {h.status}">{h.status}</span>{/if}
            <span class="mono muted">{h.id}</span>
          </button>
        </li>
      {/each}
    </ul>
  </div>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    background: #0008;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 12vh;
    z-index: 40;
  }
  .box {
    width: min(640px, 92vw);
    background: var(--bg-dark);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 20px 60px #000a;
    overflow: hidden;
  }
  input {
    width: 100%;
    border: none;
    border-bottom: 1px solid var(--line);
    border-radius: 0;
    padding: 14px 16px;
    font-size: 15px;
    background: none;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 6px;
    max-height: 50vh;
    overflow: auto;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    text-align: left;
    padding: 7px 10px;
  }
  li button.on {
    background: var(--highlight);
  }
  .t {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
