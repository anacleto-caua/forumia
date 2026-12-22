<script lang="ts">
  import { api, type Summary } from "../lib/api";
  import { app, openThread, refresh, fail } from "../lib/state.svelte";
  import PostRow from "./PostRow.svelte";

  let drafts = $state<Summary[]>([]);
  let unverified = $state<Summary[]>([]);
  let loaded = $state(false);
  let sel = $state(0);
  let seq = 0;

  const all = $derived([...drafts, ...unverified]);
  const current = $derived(all[sel] as Summary | undefined);

  $effect(() => {
    void app.tick;
    void load();
  });

  async function load() {
    const my = ++seq;
    try {
      const [d, u] = await Promise.all([
        api.search("is:draft sort:new", 2, 500),
        api.search("author:agent -is:verified -is:draft sort:new", 2, 300),
      ]);
      if (my !== seq) return;
      drafts = d.hits;
      unverified = u.hits;
      loaded = true;
      if (sel >= drafts.length + unverified.length) sel = Math.max(0, drafts.length + unverified.length - 1);
    } catch (e) {
      fail(e);
    }
  }

  $effect(() => {
    void sel;
    document.querySelector(".review .sel")?.scrollIntoView({ block: "nearest" });
  });

  async function act(fn: () => Promise<void>) {
    try {
      await fn();
      await refresh();
    } catch (e) {
      fail(e);
    }
  }

  const approve = (s: Summary) => act(() => api.update(s.forum, s.id, { type: "approve" }));
  const verify = (s: Summary) => act(() => api.update(s.forum, s.id, { type: "verify" }));
  function discard(s: Summary) {
    if (!confirm(`Discard draft "${s.title}"? This deletes it.`)) return;
    return act(() => api.discard(s.forum, s.id));
  }

  function onKey(e: KeyboardEvent) {
    if (app.view !== "review") return;
    const el = e.target as HTMLElement;
    if (["TEXTAREA", "INPUT", "SELECT"].includes(el.tagName) || el.isContentEditable) return;
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const s = current;
    switch (e.key) {
      case "j":
      case "ArrowDown":
        e.preventDefault();
        sel = Math.min(all.length - 1, sel + 1);
        break;
      case "k":
      case "ArrowUp":
        e.preventDefault();
        sel = Math.max(0, sel - 1);
        break;
      case "a":
        if (s?.draft) void approve(s);
        break;
      case "v":
        if (s && !s.draft) void verify(s);
        break;
      case "d":
        if (s?.draft) void discard(s);
        break;
      case "Enter":
        if (s && el.tagName !== "BUTTON") {
          e.preventDefault();
          void openThread(s.forum, s.id);
        }
        break;
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="review">
  {#if loaded && all.length === 0}
    <div class="empty">
      <p>Nothing to review.</p>
      <p class="muted">No drafts and no unverified agent posts.</p>
    </div>
  {/if}

  {#if drafts.length}
    <h2>Drafts <span class="muted">{drafts.length}</span></h2>
    {#each drafts as s, i (s.forum + s.id)}
      <div class="item">
        <div class="grow"><PostRow {s} selected={i === sel} onclick={() => (sel = i)} /></div>
        <div class="acts">
          <button class="primary" onclick={() => approve(s)}>Approve</button>
          <button onclick={() => discard(s)}>Discard</button>
          <button class="ghost" onclick={() => openThread(s.forum, s.id)}>Open</button>
        </div>
      </div>
    {/each}
  {/if}

  {#if unverified.length}
    <h2>Agent posts not verified yet <span class="muted">{unverified.length}</span></h2>
    {#each unverified as s, j (s.forum + s.id)}
      <div class="item">
        <div class="grow"><PostRow {s} selected={drafts.length + j === sel} onclick={() => (sel = drafts.length + j)} /></div>
        <div class="acts">
          <button class="primary" onclick={() => verify(s)}>Verify</button>
          <button class="ghost" onclick={() => openThread(s.forum, s.id)}>Open</button>
        </div>
      </div>
    {/each}
  {/if}
</div>

<style>
  .review {
    padding: 6px 0 30px;
  }
  h2 {
    font-size: 13px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--fg-dim);
    margin: 18px 16px 6px;
  }
  .item {
    display: flex;
    align-items: center;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .acts {
    display: flex;
    gap: 6px;
    padding-right: 16px;
    flex-shrink: 0;
  }
  .empty {
    padding: 60px 40px;
    text-align: center;
    color: var(--fg-dim);
  }
</style>
