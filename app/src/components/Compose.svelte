<script lang="ts">
  import { untrack } from "svelte";
  import { api, sortTags } from "../lib/api";
  import { app, openEntry, refresh, fail, toast } from "../lib/state.svelte";
  import Editor from "./Editor.svelte";

  const pre = untrack(() => app.compose);
  let forum = $state(untrack(() => app.current || app.forums[0]?.name || ""));
  let title = $state(pre?.title ?? "");
  let tagsText = $state((pre?.tags ?? []).join(", "));
  let to = $state(pre?.to ?? "");
  let rows = $state<{ k: string; v: string }[]>([]);
  let body = $state("");
  let supersedes = $state(pre?.supersedes ?? "");
  let startStatus = $state<"todo" | "doing">("todo");
  let sending = $state(false);

  // The prefill is single use.
  app.compose = null;

  const info = $derived(app.forums.find((f) => f.name === forum));
  const inUse = $derived(sortTags(info?.tags ?? []));
  const picked = $derived(
    tagsText
      .split(/[\s,]+/)
      .map((t) => t.trim().replace(/^#/, "").toLowerCase())
      .filter(Boolean),
  );
  /** The tag being typed, for completion from the tags in use. */
  const partial = $derived(/[\s,]$/.test(tagsText) ? "" : (tagsText.split(/[\s,]+/).pop() ?? "").replace(/^#/, "").toLowerCase());
  const sugs = $derived(
    inUse.filter((t) => !picked.slice(0, partial ? -1 : undefined).includes(t) && (!partial || (t.includes(partial) && t !== partial))).slice(0, 14),
  );
  const fresh = $derived(picked.filter((t) => !inUse.includes(t)));

  $effect(() => {
    if (!forum && app.forums.length) forum = app.current || app.forums[0].name;
  });

  function addTag(t: string) {
    const head = tagsText.replace(/[^\s,]*$/, "");
    tagsText = head + t + ", ";
  }

  async function submit() {
    if (sending) return;
    if (!title.trim() && !body.trim()) return toast("An entry needs a title or a body", true);
    if (!forum) return toast("No forum selected", true);
    sending = true;
    try {
      const sup = supersedes
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean);
      const r = await api.createPost({
        forum,
        title: title.trim() || undefined,
        tags: picked,
        to: to.trim() || undefined,
        fields: rows.filter((r) => r.k.trim() || r.v.trim()).map((r) => [r.k.trim(), r.v.trim()] as [string, string]),
        body,
        supersedes: sup,
        status: picked.includes("task") ? startStatus : undefined,
      });
      r.warnings.forEach((w) => toast(w, true));
      await refresh();
      await openEntry(forum, r.id);
    } catch (e) {
      fail(e);
    } finally {
      sending = false;
    }
  }
</script>

<article class="compose">
  <h1>New entry</h1>

  <div class="row">
    <label class="field">
      <span class="lbl muted">Forum</span>
      <select bind:value={forum}>
        {#each app.forums as f (f.name)}<option value={f.name}>{f.name}</option>{/each}
      </select>
    </label>
    <label class="field">
      <span class="lbl muted">To</span>
      <input type="text" list="to-list" bind:value={to} placeholder="nobody" />
      <datalist id="to-list"><option value="user"></option></datalist>
    </label>
    {#if picked.includes("task")}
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
    <span class="lbl muted">Title (optional)</span>
    <input type="text" bind:value={title} placeholder="Title" />
  </label>

  <div class="field">
    <span class="lbl muted">Tags</span>
    <input type="text" bind:value={tagsText} placeholder="task, decision, question, or your own; comma separated" spellcheck="false" />
    {#if sugs.length}
      <div class="tags">
        {#each sugs as t (t)}
          <button type="button" class="chip" onclick={() => addTag(t)}>#{t}</button>
        {/each}
      </div>
    {/if}
    {#if fresh.length}
      <div class="help muted">New tag{fresh.length > 1 ? "s" : ""}: {fresh.map((t) => "#" + t).join(" ")}. Tags are free; a close existing one is mentioned after posting.</div>
    {/if}
  </div>

  <div class="field">
    <span class="lbl muted">Fields</span>
    {#each rows as r, i (i)}
      <div class="frow">
        <input type="text" list="field-names" class="fk" placeholder="name" bind:value={r.k} />
        <input type="text" class="fv" placeholder="value (a, b for a list)" bind:value={r.v} />
        <button type="button" class="ghost" title="Remove" onclick={() => (rows = rows.filter((_, j) => j !== i))}>×</button>
      </div>
    {/each}
    <datalist id="field-names">
      {#each info?.fields ?? [] as n (n)}<option value={n}></option>{/each}
    </datalist>
    <div><button type="button" class="ghost" onclick={() => (rows = [...rows, { k: "", v: "" }])}>+ field</button></div>
  </div>

  <div class="field">
    <span class="lbl muted">Body</span>
    <Editor bind:value={body} {forum} rows={14} placeholder="Write markdown… (Ctrl+Enter posts)" onsubmit={submit} />
    <div class="help muted">
      <kbd>[[</kbd> links an entry, a file (<span class="mono">#L10-20</span> for lines) or a commit (<span class="mono">@</span>).
    </div>
  </div>

  <label class="field">
    <span class="lbl muted">Supersedes</span>
    <input type="text" bind:value={supersedes} placeholder="entry ids, comma separated" />
  </label>

  <div class="actions">
    <button class="primary" disabled={sending || (!title.trim() && !body.trim())} onclick={submit}>Post</button>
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
  .frow {
    display: flex;
    gap: 6px;
  }
  .fk {
    width: 160px;
  }
  .fv {
    flex: 1;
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
