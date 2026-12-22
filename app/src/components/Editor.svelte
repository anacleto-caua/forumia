<script lang="ts">
  // The markdown editor used for comments and new entries. Ctrl+Enter submits.
  // Typing `[[` opens a picker for posts, files and commits.
  import { tick } from "svelte";
  import { api, type Completion } from "../lib/api";

  let {
    value = $bindable(""),
    forum,
    placeholder = "",
    rows = 6,
    id,
    onsubmit,
  }: { value?: string; forum: string; placeholder?: string; rows?: number; id?: string; onsubmit?: () => void } = $props();

  let ta: HTMLTextAreaElement | undefined = $state();
  let items = $state<Completion[]>([]);
  let kindOf = $state<"post" | "file" | "commit">("post");
  let open = $state(false);
  let idx = $state(0);
  /** Index in `value` just after the `[[` being completed. */
  let fragStart = -1;
  let fragment = "";
  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;

  function close() {
    open = false;
    items = [];
    fragStart = -1;
    fragment = "";
    clearTimeout(timer);
    seq++;
  }

  function detect() {
    if (!ta) return;
    const caret = ta.selectionStart;
    if (caret !== ta.selectionEnd) return close();
    const before = ta.value.slice(0, caret);
    const lineStart = before.lastIndexOf("\n") + 1;
    const at = before.lastIndexOf("[[");
    if (at < lineStart) return close();
    const frag = before.slice(at + 2);
    if (frag.includes("]]")) return close();
    if (fragStart === at + 2 && frag === fragment) return;
    fragStart = at + 2;
    fragment = frag;
    clearTimeout(timer);
    timer = setTimeout(() => void fetchItems(frag), 80);
  }

  async function fetchItems(frag: string) {
    const my = ++seq;
    try {
      let what: "post" | "file" | "commit";
      let list: Completion[];
      if (frag.startsWith("@")) {
        what = "commit";
        list = await api.complete(forum, what, frag.slice(1));
      } else if (/[/.]/.test(frag)) {
        what = "file";
        list = await api.complete(forum, what, frag);
      } else {
        what = "post";
        list = await api.complete(forum, what, frag);
        if (my === seq && list.length === 0) {
          what = "file";
          list = await api.complete(forum, what, frag);
        }
      }
      if (my !== seq) return;
      kindOf = what;
      items = list;
      idx = 0;
      open = list.length > 0;
    } catch {
      if (my === seq) close();
    }
  }

  async function accept(c: Completion) {
    if (!ta || fragStart < 0) return;
    const caret = ta.selectionStart;
    const start = fragStart;
    const el = ta;
    value = `${value.slice(0, start)}${c.insert}]]${value.slice(caret)}`;
    const pos = start + c.insert.length + (kindOf === "file" ? 0 : 2);
    close();
    await tick();
    el.focus();
    el.setSelectionRange(pos, pos);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      onsubmit?.();
      return;
    }
    if (!open || items.length === 0) return;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      idx = (idx + 1) % items.length;
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      idx = (idx - 1 + items.length) % items.length;
    } else if (e.key === "Tab" || e.key === "Enter") {
      e.preventDefault();
      void accept(items[idx]);
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  }

  function onKeyUp(e: KeyboardEvent) {
    if (open && ["ArrowDown", "ArrowUp", "Tab", "Enter", "Escape"].includes(e.key)) return;
    detect();
  }

  $effect(() => {
    void idx;
    if (open) document.querySelector(".picker .on")?.scrollIntoView({ block: "nearest" });
  });
</script>

<div class="wrap">
  <textarea
    {id}
    bind:this={ta}
    bind:value
    {placeholder}
    {rows}
    spellcheck="true"
    data-forum={forum}
    onkeydown={onKey}
    onkeyup={onKeyUp}
    oninput={detect}
    onclick={detect}
    onblur={() => setTimeout(close, 120)}
  ></textarea>
  {#if open}
    <div class="picker" role="listbox" tabindex="-1">
      {#each items as c, i (c.insert + i)}
        <button
          type="button"
          role="option"
          aria-selected={i === idx}
          class={["item", { on: i === idx }]}
          onmousedown={(e) => (e.preventDefault(), void accept(c))}
          onmouseenter={() => (idx = i)}
        >
          <span class="label">{c.label}</span>
          {#if c.detail}<span class="detail muted">{c.detail}</span>{/if}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
  }
  textarea {
    width: 100%;
    line-height: 1.55;
    background: var(--bg-deep);
  }
  .picker {
    position: absolute;
    left: 0;
    top: 100%;
    z-index: 30;
    margin-top: 4px;
    min-width: 320px;
    max-width: 100%;
    max-height: 240px;
    overflow-y: auto;
    background: var(--bg-dark);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    box-shadow: 0 8px 24px #00000066;
  }
  .item {
    display: flex;
    gap: 12px;
    align-items: baseline;
    width: 100%;
    text-align: left;
    padding: 6px 12px;
    border: 0;
    border-radius: 0;
    background: transparent;
    font-size: 13px;
  }
  .item.on {
    background: var(--highlight);
  }
  .label {
    color: var(--fg);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .detail {
    margin-left: auto;
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 50%;
  }
</style>
