// App-wide state and navigation. Components read `app` and call the
// functions here; they don't talk to each other directly.
import { listen } from "@tauri-apps/api/event";
import { api, type ForumInfo, type SearchOut, type ThreadOut } from "./api";

export type View = "search" | "thread" | "board" | "graph" | "review" | "compose" | "tracker";

export type Side =
  | { type: "file"; forum: string; path: string; sha?: string; lines?: [number, number] | null }
  | { type: "commit"; forum: string; sha: string }
  | null;

interface Place {
  view: View;
  thread: { forum: string; id: string } | null;
}

export const app = $state({
  forums: [] as ForumInfo[],
  view: "search" as View,
  query: "",
  depth: 0,
  results: null as SearchOut | null,
  searching: false,
  sel: 0,
  thread: null as ThreadOut | null,
  threadKey: null as { forum: string; id: string } | null,
  side: null as Side,
  quickOpen: false,
  /** Forum new posts go to; the first one by default. */
  current: "" as string,
  /** Bumped on every live change, so views can refetch. */
  tick: 0,
  toast: null as { text: string; error: boolean } | null,
  /** Prefill for the compose view. */
  compose: null as null | { kind?: string; supersedes?: string; title?: string },
});

const back: Place[] = [];

export function toast(text: string, error = false) {
  app.toast = { text, error };
  const t = app.toast;
  setTimeout(() => {
    if (app.toast === t) app.toast = null;
  }, error ? 6000 : 2500);
}

export function fail(e: unknown) {
  toast(String(e), true);
}

export function go(view: View) {
  if (view === app.view && view !== "thread") return;
  back.push({ view: app.view, thread: app.threadKey });
  app.view = view;
}

export function goBack() {
  if (app.side) {
    app.side = null;
    return;
  }
  const p = back.pop();
  if (!p) {
    app.view = "search";
    return;
  }
  app.view = p.view;
  if (p.thread) void loadThread(p.thread.forum, p.thread.id);
}

export async function openThread(forum: string, id: string) {
  if (app.view !== "thread" || app.threadKey?.forum !== forum || app.threadKey?.id !== id) {
    back.push({ view: app.view, thread: app.threadKey });
  }
  app.view = "thread";
  await loadThread(forum, id);
}

/** Load a thread into `app.thread` without changing the view (Review previews with it). */
export async function loadThread(forum: string, id: string) {
  try {
    app.threadKey = { forum, id };
    app.thread = await api.thread(forum, id);
  } catch (e) {
    fail(e);
  }
}

let searchSeq = 0;
export async function runSearch() {
  const seq = ++searchSeq;
  app.searching = true;
  try {
    // A filter still being typed (`tag:`) is left out until it has a value.
    const q = app.query
      .split(/\s+/)
      .filter((t) => !/^-?[a-z]+:$/.test(t))
      .join(" ");
    const r = await api.search(q, app.depth, 300);
    if (seq !== searchSeq) return;
    app.results = r;
    if (app.sel >= r.hits.length) app.sel = Math.max(0, r.hits.length - 1);
  } catch (e) {
    fail(e);
  } finally {
    if (seq === searchSeq) app.searching = false;
  }
}

export function setQuery(q: string) {
  app.query = q;
  app.sel = 0;
  if (app.view !== "search") go("search");
}

/** Add or remove a `key:value` term in the query. */
export function toggleTerm(term: string) {
  const parts = app.query.split(/\s+/).filter(Boolean);
  const i = parts.indexOf(term);
  if (i >= 0) parts.splice(i, 1);
  else parts.push(term);
  setQuery(parts.join(" "));
}

export async function refreshForums() {
  try {
    app.forums = await api.workspace();
    if (!app.forums.some((f) => f.name === app.current)) app.current = app.forums[0]?.name ?? "";
  } catch (e) {
    fail(e);
  }
}

/** After a write: refresh whatever is on screen. */
export async function refresh() {
  app.tick++;
  await Promise.all([refreshForums(), runSearch(), app.threadKey && (app.view === "thread" || app.view === "review") ? loadThread(app.threadKey.forum, app.threadKey.id) : null]);
}

export async function start() {
  await refreshForums();
  await runSearch();
  await listen<string[]>("forum-changed", () => void refresh());
}

export function relTime(iso: string): string {
  const d = (Date.now() - new Date(iso).getTime()) / 1000;
  if (d < 60) return "now";
  if (d < 3600) return `${Math.floor(d / 60)}m`;
  if (d < 86400) return `${Math.floor(d / 3600)}h`;
  if (d < 86400 * 30) return `${Math.floor(d / 86400)}d`;
  return new Date(iso).toISOString().slice(0, 10);
}
