<script lang="ts">
  import { untrack } from "svelte";
  import { api, ROOT_KINDS, type Kind } from "../lib/api";
  import { app, openThread, refresh, fail, toast } from "../lib/state.svelte";
  import Editor from "./Editor.svelte";

  const pre = untrack(() => app.compose);
  let forum = $state(untrack(() => app.current || app.forums[0]?.name || ""));
  let kind = $state<Kind>(ROOT_KINDS.includes(pre?.kind as Kind) ? (pre!.kind as Kind) : "note");
  let title = $state(pre?.title ?? "");
  let body = $state("");
  let supersedes = $state(pre?.supersedes ?? "");
  let startStatus = $state<"todo" | "doing">("todo");
  let picked = $state<string[]>([]);
  let newTag = $state("");
  let sending = $state(false);

  // The prefill is single use.
  app.compose = null;

  const tags = $derived(app.forums.find((f) => f.name === forum)?.tags ?? []);
  const cleanTag = $derived(newTag.trim().toLowerCase());
  const tagOk = $derived(/^[a-z0-9_-]+$/.test(cleanTag));

  $effect(() => {
    if (!forum && app.forums.length) forum = app.current || app.forums[0].name;
  });

  function toggle(t: string) {
    picked = picked.includes(t) ? picked.filter((x) => x !== t) : [...picked, t];
  }

  async function addTag() {
    if (!tagOk || !forum) return;
    try {
      await api.tagAdd(forum, cleanTag);
      if (!picked.includes(cleanTag)) picked = [...picked, cleanTag];
      newTag = "";
      await refresh();
    } catch (e) {
      fail(e);
    }
  }

  async function submit() {
    if (sending) return;
    if (!title.trim()) return toast("A post needs a title", true);
    if (!forum) return toast("No forum selected", true);
    sending = true;
    try {
      const sup = supersedes
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean);
      const r = await api.createPost({
        forum,
        kind,
        title: title.trim(),
        tags: picked,
        body,
        supersedes: sup,
        status: kind === "task" ? startStatus : undefined,
      });
      r.warnings.forEach((w) => toast(w, true));
      await refresh();
      await openThread(forum, r.id);
    } catch (e) {
      fail(e);
    } finally {
      sending = false;
    }
  }
</script>

<article class="compose">
  <h1>New post</h1>

  <div class="row">
    <label class="field">
      <span class="lbl muted">Forum</span>
      <select bind:value={forum}>
        {#each app.forums as f (f.name)}<option value={f.name}>{f.name}</option>{/each}
      </select>
    </label>
    <div class="field">
      <span class="lbl muted">Kind</span>
      <div class="seg">
        {#each ROOT_KINDS as k (k)}
          <button type="button" class={[`kind ${k}`, { on: kind === k }]} onclick={() => (kind = k)}>{k}</button>
        {/each}
      </div>
    </div>
    {#if kind === "task"}
      <div class="field">
        <span class="lbl muted">Starts as</span>
        <div class="seg">
          {#each ["todo", "doing"] as const as s (s)}
            <button type="button" class={[`status ${s}`, { on: startStatus === s }]} onclick={() => (startStatus = s)}>{s}</button>
          {/each}
        </div>
      </div>
    {/if}
  </div>

  <label class="field">
    <span class="lbl muted">Title</span>
    <input type="text" bind:value={title} placeholder="Title" />
  </label>

  <div class="field">
    <span class="lbl muted">Tags</span>
    <div class="tags">
      {#each tags as t (t)}
        <button type="button" class={["chip", { on: picked.includes(t) }]} onclick={() => toggle(t)}>#{t}</button>
      {/each}
      <input
        class="newtag"
        type="text"
        placeholder="add tag"
        bind:value={newTag}
        onkeydown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            void addTag();
          }
        }}
      />
      <button type="button" class="ghost" disabled={!tagOk} onclick={addTag}>Add</button>
    </div>
  </div>

  <div class="field">
    <span class="lbl muted">Body</span>
    <Editor bind:value={body} {forum} rows={14} placeholder="Write markdown… (Ctrl+Enter posts)" onsubmit={submit} />
    <div class="help muted">
      <kbd>[[</kbd> links a post, a file (<span class="mono">#L10-20</span> for lines) or a commit (<span class="mono">@</span>).
    </div>
  </div>

  <label class="field">
    <span class="lbl muted">Supersedes</span>
    <input type="text" bind:value={supersedes} placeholder="post ids, comma separated" />
  </label>

  <div class="actions">
    <button class="primary" disabled={sending || !title.trim()} onclick={submit}>Post</button>
    <span class="muted">Ctrl+Enter</span>
  </div>
</article>

<style>
  .compose {
    max-width: 860px;
    margin: 0 auto;
    padding: 18px 24px 60px;
  }
  h1 {
    font-size: 21px;
    font-weight: 600;
    margin: 4px 0 16px;
  }
  .row {
    display: flex;
    gap: 20px;
    flex-wrap: wrap;
    align-items: flex-end;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
    margin-bottom: 14px;
  }
  .lbl {
    font-size: 12px;
  }
  .seg {
    display: flex;
    gap: 4px;
  }
  .seg button {
    border: 1px solid transparent;
    opacity: 0.55;
    cursor: pointer;
  }
  .seg button.on {
    opacity: 1;
    border-color: currentColor;
  }
  .seg button:hover {
    opacity: 1;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .chip {
    cursor: pointer;
    opacity: 0.6;
  }
  .chip.on {
    opacity: 1;
    border-color: var(--blue);
  }
  .newtag {
    width: 130px;
  }
  .help {
    font-size: 12.5px;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 12px;
  }
</style>
