<script lang="ts">
  // The markdown editor used for replies and new posts. Ctrl+Enter submits.
  // (T8 adds the `[[` picker for posts, files and commits.)
  let {
    value = $bindable(""),
    forum,
    placeholder = "",
    rows = 6,
    id,
    onsubmit,
  }: { value?: string; forum: string; placeholder?: string; rows?: number; id?: string; onsubmit?: () => void } = $props();

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      onsubmit?.();
    }
  }
</script>

<textarea {id} bind:value {placeholder} {rows} spellcheck="true" data-forum={forum} onkeydown={onKey}></textarea>

<style>
  textarea {
    width: 100%;
    line-height: 1.55;
    background: var(--bg-deep);
  }
</style>
