<script lang="ts">
  import { flip } from "svelte/animate";
  import { slide } from "svelte/transition";
  import { api, type Summary } from "../lib/api";
  import { app, openThread, loadThread, refresh, fail } from "../lib/state.svelte";
  import PostRow from "./PostRow.svelte";
  import Thread from "./Thread.svelte";

  let drafts = $state<Summary[]>([]);
  let unverified = $state<Summary[]>([]);
  let loaded = $state(false);
  let sel = $state(0);
  let seq = 0;
  /** Posts acted on whose write hasn't landed yet: kept out of reloads. */
  const pending = new Set<string>();

  const key = (s: Summary) => `${s.forum}:${s.id}`;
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
      drafts = d.hits.filter((s) => !pending.has(key(s)));
      unverified = u.hits.filter((s) => !pending.has(key(s)));
      loaded = true;
      clamp();
    } catch (e) {
      fail(e);
    }
  }

  function clamp() {
    const n = drafts.length + unverified.length;
    if (sel >= n) sel = Math.max(0, n - 1);
  }

  // The selected post is previewed on the right.
  let shown = "";
  $effect(() => {
    const s = current;
    if (!s || key(s) === shown) return;
    shown = key(s);
    void loadThread(s.forum, s.id);
  });

  $effect(() => {
    void sel;
    document.querySelector(".review .list .sel")?.scrollIntoView({ block: "nearest" });
  });

  /** Take the post out of the list at once, then write; the next post moves
   *  into the selection. On failure the reload brings it back. */
  async function act(s: Summary, write: () => Promise<void>) {
    const k = key(s);
    if (pending.has(k)) return;
    pending.add(k);
    drafts = drafts.filter((x) => key(x) !== k);
    unverified = unverified.filter((x) => key(x) !== k);
    clamp();
    try {
      await write();
    } catch (e) {
      fail(e);
    } finally {
      pending.delete(k);
      await refresh();
    }
  }

  const approve = (s: Summary) => act(s, () => api.update(s.forum, s.id, { type: "approve" }));
  const verify = (s: Summary) => act(s, () => api.update(s.forum, s.id, { type: "verify" }));
  function discard(s: Summary) {
    if (!confirm(`Discard draft "${s.title}"? This deletes it.`)) return;
    return act(s, () => api.discard(s.forum, s.id));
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
  <div class="list">
    {#if loaded && all.length === 0}
      <div class="empty">
        <p>Nothing to review.</p>
        <p class="muted">No drafts and no unverified agent posts.</p>
      </div>
    {/if}

    {#if drafts.length}
      <h2>Drafts <span class="muted">{drafts.length}</span> <span class="keys"><kbd>a</kbd> approve <kbd>d</kbd> discard</span></h2>
      {#each drafts as s, i (key(s))}
        <div class="item" animate:flip={{ duration: 160 }} out:slide={{ duration: 160 }}>
          <div class="grow"><PostRow {s} selected={i === sel} onclick={() => (sel = i)} /></div>
          <div class="acts">
            <button class="primary" onclick={() => approve(s)}>Approve</button>
            <button class="ghost" onclick={() => discard(s)}>Discard</button>
          </div>
        </div>
      {/each}
    {/if}

    {#if unverified.length}
      <h2>Not verified yet <span class="muted">{unverified.length}</span> <span class="keys"><kbd>v</kbd> verify</span></h2>
      {#each unverified as s, j (key(s))}
        <div class="item" animate:flip={{ duration: 160 }} out:slide={{ duration: 160 }}>
          <div class="grow"><PostRow {s} selected={drafts.length + j === sel} onclick={() => (sel = drafts.length + j)} /></div>
          <div class="acts">
            <button class="primary" onclick={() => verify(s)}>Verify</button>
          </div>
        </div>
      {/each}
    {/if}
  </div>

  <div class="preview">
    {#if current && app.thread && app.threadKey?.id === current.id}
      <Thread />
    {:else if loaded && all.length}
      <div class="empty muted">Pick a post on the left.</div>
    {/if}
  </div>
</div>

<style>
  .review {
    display: grid;
    grid-template-columns: minmax(340px, 42%) minmax(0, 1fr);
    height: 100%;
    min-height: 0;
  }
  .list {
    overflow-y: auto;
    padding: 6px 0 30px;
    border-right: 1px solid var(--line);
  }
  .preview {
    overflow-y: auto;
    min-width: 0;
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
    gap: 4px;
    padding-right: 12px;
    flex-shrink: 0;
  }
  .empty {
    padding: 60px 40px;
    text-align: center;
    color: var(--fg-dim);
  }
</style>
