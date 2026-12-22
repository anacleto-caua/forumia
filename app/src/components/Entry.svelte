<script lang="ts">
  import { api, STATUSES, type Status } from "../lib/api";
  import { app, openThread, toggleTerm, refresh, fail, toast, go, relTime } from "../lib/state.svelte";
  import PostCard from "./PostCard.svelte";
  import Editor from "./Editor.svelte";

  const t = $derived(app.thread);
  const root = $derived(t?.root);
  let reply = $state("");
  let answer = $state(false);
  let sending = $state(false);

  $effect(() => {
    // Scroll the post that was asked for into view.
    const id = t?.focus;
    if (id && id !== t?.root.id) requestAnimationFrame(() => document.getElementById(`post-${id}`)?.scrollIntoView({ block: "center" }));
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
    if (!root || !reply.trim()) return;
    sending = true;
    try {
      const r = await api.reply(root.forum, root.id, reply, answer && root.kind === "question");
      r.warnings.forEach((w) => toast(w, true));
      reply = "";
      answer = false;
      await refresh();
    } catch (e) {
      fail(e);
    } finally {
      sending = false;
    }
  }

  function supersede() {
    if (!root) return;
    app.compose = { kind: root.kind, supersedes: `${root.id}`, title: root.title };
    go("compose");
  }

  function onKey(e: KeyboardEvent) {
    const el = e.target as HTMLElement;
    if (el.tagName === "TEXTAREA" || el.tagName === "INPUT" || e.ctrlKey || e.metaKey || e.altKey) return;
    if (!root) return;
    const statuses = STATUSES[root.kind] ?? [];
    if (/^[1-4]$/.test(e.key) && statuses[+e.key - 1]) void setStatus(statuses[+e.key - 1]);
    else if (e.key === "r") {
      e.preventDefault();
      document.getElementById("reply-box")?.focus();
    } else if (e.key === "s") supersede();
    else if (e.key === "v" && app.view === "thread" && root.author_kind === "agent" && !root.draft && !root.verified) void verifyRoot();
  }

  async function verifyRoot() {
    if (!root) return;
    try {
      await api.update(root.forum, root.id, { type: "verify" });
      await refresh();
    } catch (e) {
      fail(e);
    }
  }
</script>

<svelte:window onkeydown={onKey} />

{#if t && root}
  <article class="thread">
    <header>
      <div class="line1">
        <span class="kind {root.kind}">{root.kind}</span>
        <span class="mono muted">{root.forum}:{root.id}</span>
        {#if root.level === 2}<span class="flag superseded">superseded</span>{/if}
        {#if root.draft}<span class="flag draft">draft</span>{/if}
      </div>
      <h1>{root.title}</h1>
      <div class="line2">
        {#if STATUSES[root.kind]}
          <div class="statuses">
            {#each STATUSES[root.kind] as s, i}
              <button class={[`st status ${s}`, { on: root.status === s }]} title="key {i + 1}" onclick={() => setStatus(s)}>{s}</button>
            {/each}
          </div>
        {/if}
        {#each root.tags as tg}
          <button class="tag ghost" onclick={() => toggleTerm(`tag:${tg}`)}>#{tg}</button>
        {/each}
        <span class="muted">· active {relTime(root.last_active)}</span>
        <span class="grow"></span>
        <button onclick={supersede} title="Write a post that replaces this one (s)">Supersede</button>
      </div>
      {#if root.superseded_by.length}
        <div class="banner">
          Superseded by
          {#each root.superseded_by as s}
            <button class="chip post" onclick={() => openThread(s.forum, s.id)}>{s.title}</button>
          {/each}
        </div>
      {/if}
    </header>

    <PostCard p={root} isRoot accepted={root.accepted} rootKind={root.kind} />
    {#each t.replies as p (p.id)}
      <PostCard {p} accepted={root.accepted} rootKind={root.kind} focused={p.id === t.focus} />
    {/each}

    <section class="reply">
      <Editor id="reply-box" forum={root.forum} bind:value={reply} placeholder="Reply… (Ctrl+Enter sends; [[ links a post, file or commit)" onsubmit={send} rows={4} />
      <div class="reply-row">
        {#if root.kind === "question"}
          <label><input type="checkbox" bind:checked={answer} /> answer</label>
        {/if}
        <span class="grow"></span>
        <button class="primary" disabled={sending || !reply.trim()} onclick={send}>Reply</button>
      </div>
    </section>
  </article>
{:else}
  <div class="muted pad">Loading…</div>
{/if}

<style>
  .thread {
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
  .reply {
    margin-top: 18px;
  }
  .reply-row {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 8px;
  }
  .pad {
    padding: 30px;
  }
</style>
