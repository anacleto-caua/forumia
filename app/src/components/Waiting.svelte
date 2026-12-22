<script lang="ts">
  import { api, type Summary } from "../lib/api";
  import { app, openEntry, fail } from "../lib/state.svelte";
  import PostRow from "./PostRow.svelte";

  let list = $state<Summary[]>([]);
  let loaded = $state(false);
  let sel = $state(0);
  let seq = 0;

  $effect(() => {
    // Reload on every live change: a comment sent from anywhere drops its entry from here.
    void app.tick;
    void load();
  });

  async function load() {
    const my = ++seq;
    try {
      const r = await api.waiting("user");
      if (my !== seq) return;
      list = r;
      loaded = true;
      if (sel >= list.length) sel = Math.max(0, list.length - 1);
    } catch (e) {
      fail(e);
    }
  }

  $effect(() => {
    void sel;
    document.querySelector(".waiting .sel")?.scrollIntoView({ block: "nearest" });
  });

  const open = (s: Summary) => void openEntry(s.forum, s.id, true);

  function onKey(e: KeyboardEvent) {
    if (app.view !== "waiting") return;
    const el = e.target as HTMLElement;
    if (["TEXTAREA", "INPUT", "SELECT"].includes(el.tagName) || el.isContentEditable) return;
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    switch (e.key) {
      case "j":
      case "ArrowDown":
        e.preventDefault();
        sel = Math.min(list.length - 1, sel + 1);
        break;
      case "k":
      case "ArrowUp":
        e.preventDefault();
        sel = Math.max(0, sel - 1);
        break;
      case "Enter":
        if (list[sel] && el.tagName !== "BUTTON") {
          e.preventDefault();
          open(list[sel]);
        }
        break;
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="waiting">
  {#if loaded && list.length === 0}
    <div class="empty">
      <p>Nothing is waiting on you.</p>
      <p class="muted">Entries addressed to you show up here until you comment on them.</p>
    </div>
  {:else if list.length}
    <h2>Waiting on you <span class="muted">{list.length}</span> <span class="keys"><kbd>Enter</kbd> answer</span></h2>
    {#each list as s, i (s.forum + s.id)}
      <PostRow {s} selected={i === sel} onclick={() => ((sel = i), open(s))} />
    {/each}
  {/if}
</div>

<style>
  .waiting {
    padding: 6px 0 30px;
  }
  h2 {
    display: flex;
    align-items: baseline;
    gap: 6px;
    font-size: 13px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--fg-dim);
    margin: 18px 16px 6px;
  }
  .keys {
    margin-left: auto;
    font-size: 11px;
    font-weight: 400;
    text-transform: none;
    letter-spacing: 0;
    color: var(--muted);
  }
  .empty {
    padding: 60px 40px;
    text-align: center;
    color: var(--fg-dim);
  }
</style>
