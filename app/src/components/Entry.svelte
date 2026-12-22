<script lang="ts">
  import { api, labelClass, type EntryOut, type Status } from "../lib/api";
  import { app, openEntry, refresh, fail, toast, go, relTime } from "../lib/state.svelte";
  import PostCard from "./PostCard.svelte";
  import Editor from "./Editor.svelte";

  const page = $derived(app.entry);
  const root = $derived(page?.entry);
  let text = $state("");
  let sending = $state(false);
  /** A nested comment being answered; the entry itself when null. */
  let target = $state<EntryOut | null>(null);
  let shown = "";

  const onYou = $derived(!!root && root.waiting && ["user", "human"].includes((root.to ?? "").toLowerCase()));

  $effect(() => {
    // New entry on screen: scroll to the comment asked for, or focus the box.
    const p = page;
    if (!p) return;
    const key = `${p.entry.forum}:${p.entry.id}:${p.focus}`;
    if (key === shown) return;
    shown = key;
    target = null;
    requestAnimationFrame(() => {
      if (app.focusComment) {
        app.focusComment = false;
        document.getElementById("comment-box")?.focus();
      } else if (p.focus !== p.entry.id) {
        document.getElementById(`post-${p.focus}`)?.scrollIntoView({ block: "center" });
      }
    });
  });

  async function setStatus(s: Status) {
    if (!root) return;
    try {
      await api.update(root.forum, root.id, { type: "status", status: s });
      await refresh();
    } catch (e) {
      fail(e);
    }
  }

  async function send() {
    if (!root || !text.trim()) return;
    sending = true;
    try {
      const r = await api.comment(root.forum, (target ?? root).id, text);
      r.warnings.forEach((w) => toast(w, true));
      text = "";
      target = null;
      await refresh();
    } catch (e) {
      fail(e);
    } finally {
      sending = false;
    }
  }

  function supersede() {
    if (!root) return;
    app.compose = { tags: root.tags, supersedes: root.id, title: root.title ?? "", to: root.to ?? undefined };
    go("compose");
  }

  function replyTo(p: EntryOut) {
    target = p.id === root?.id ? null : p;
    document.getElementById("comment-box")?.focus();
  }

  function onKey(e: KeyboardEvent) {
    if (app.view !== "entry" || !root) return;
    const el = e.target as HTMLElement;
    if (el.tagName === "TEXTAREA" || el.tagName === "INPUT" || el.tagName === "SELECT" || e.ctrlKey || e.metaKey || e.altKey) return;
    if (/^[1-4]$/.test(e.key) && root.statuses[+e.key - 1]) void setStatus(root.statuses[+e.key - 1]);
    else if (e.key === "c") {
      e.preventDefault();
      document.getElementById("comment-box")?.focus();
    } else if (e.key === "s") supersede();
  }
</script>

<svelte:window onkeydown={onKey} />

{#if page && root}
  <article class="entry">
    <header>
      <div class="line1">
        <span class="kind {labelClass(root.label)}">{root.label}</span>
        <span class="mono muted">{root.forum}:{root.id}</span>
        {#if onYou}<span class="flag waiting">waiting on you</span>{:else if root.waiting}<span class="flag waiting">waiting on {root.to}</span>{/if}
        {#if root.level === 2}<span class="flag superseded">superseded</span>{/if}
      </div>
      <h1>{root.title ?? root.headline}</h1>
      <div class="line2">
        {#if root.statuses.length}
          <div class="statuses">
            {#each root.statuses as s, i}
              <button class={[`st status ${s}`, { on: root.status === s }]} title="key {i + 1}" onclick={() => setStatus(s)}>{s}</button>
            {/each}
          </div>
        {/if}
        <span class="muted">active {relTime(root.last_active)}</span>
        <span class="grow"></span>
        <button onclick={supersede} title="Write an entry that replaces this one (s)">Supersede</button>
      </div>
      {#if root.gone || root.level === 1}
        <div class="banner stale">
          {root.gone ? "Code this cites is gone." : "Code this cites has changed since it was written."} Check it before relying on it.
        </div>
      {/if}
      {#if root.superseded_by.length}
        <div class="banner">
          Superseded by
          {#each root.superseded_by as s}
            <button class="chip post" onclick={() => openEntry(s.forum, s.id)}>{s.headline}</button>
          {/each}
        </div>
      {/if}
    </header>

    <PostCard p={root} isRoot focus={page.focus} onreply={replyTo} />

    <section class="reply">
      {#if target}
        <div class="muted small">
          Replying to <span class="mono">{target.id}</span> ({target.author})
          <button class="ghost" onclick={() => (target = null)}>×</button>
        </div>
      {/if}
      <Editor
        id="comment-box"
        forum={root.forum}
        bind:value={text}
        placeholder={onYou ? "Answer… (Ctrl+Enter sends; [[ links an entry, file or commit)" : "Comment… (Ctrl+Enter sends; [[ links an entry, file or commit)"}
        onsubmit={send}
        rows={4}
      />
      <div class="reply-row">
        <span class="muted small"><kbd>c</kbd> comment · <kbd>Ctrl+Enter</kbd> send</span>
        <span class="grow"></span>
        <button class="primary" disabled={sending || !text.trim()} onclick={send}>{onYou ? "Answer" : "Comment"}</button>
      </div>
    </section>
  </article>
{:else}
  <div class="muted pad">Loading…</div>
{/if}

<style>
  .entry {
    max-width: 920px;
    margin: 0 auto;
    padding: 18px 24px 60px;
  }
  header {
    margin-bottom: 14px;
  }
  .line1,
  .line2 {
    display: flex;
    gap: 10px;
    align-items: center;
    flex-wrap: wrap;
  }
  h1 {
    font-size: 21px;
    font-weight: 600;
    margin: 8px 0 10px;
    line-height: 1.3;
  }
  .statuses {
    display: flex;
    gap: 3px;
  }
  .st {
    border: 1px solid transparent;
    opacity: 0.55;
    cursor: pointer;
  }
  .st.on {
    opacity: 1;
    border-color: currentColor;
  }
  .st:hover {
    opacity: 1;
  }
  .grow {
    flex: 1;
  }
  .banner {
    margin-top: 12px;
    padding: 8px 12px;
    background: #565f8930;
    border-radius: var(--radius);
    color: var(--fg-dim);
  }
  .banner.stale {
    background: #ff9e6418;
    color: var(--orange);
  }
  .reply {
    margin-top: 18px;
  }
  .reply-row {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 8px;
  }
  .small {
    font-size: 12px;
  }
  .pad {
    padding: 30px;
  }
</style>
