// Typed wrappers over the Tauri commands in src-tauri/src/lib.rs.
import { invoke } from "@tauri-apps/api/core";

export type Status = "todo" | "doing" | "done" | "blocked" | "open" | "resolved";

/** Tags the tool gives meaning to; they come first in lists. */
export const RESERVED = ["task", "decision", "question"] as const;

/** CSS class for a label: the reserved words and `comment` have a colour, the rest share one. */
export function labelClass(label: string): string {
  return label === "comment" || (RESERVED as readonly string[]).includes(label) ? label : "other";
}

/** Tags with the reserved ones first, then alphabetical. */
export function sortTags(tags: string[]): string[] {
  const rank = (t: string) => {
    const i = (RESERVED as readonly string[]).indexOf(t);
    return i < 0 ? RESERVED.length : i;
  };
  return [...tags].sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
}

export interface ForumInfo {
  name: string;
  root: string;
  goal: string;
  /** Tags in use. */
  tags: string[];
  /** Names of the repo's own fields in use. */
  fields: string[];
  posts: number;
  /** Entries waiting on the user. */
  waiting: number;
  errors: [string, string][];
  has_git: boolean;
}

export interface Summary {
  forum: string;
  id: string;
  /** comment, task, decision, question, another tag, or entry */
  label: string;
  headline: string;
  is_comment: boolean;
  on: string | null;
  /** The entry at the top of the chain a comment is in. */
  root: string;
  root_headline: string;
  to: string | null;
  waiting: boolean;
  status: Status | null;
  tags: string[];
  /** 0 current, 1 stale, 2 superseded */
  level: number;
  gone: boolean;
  agent: boolean;
  author: string;
  created: string;
  last_active: string;
  comments: number;
  commits: number;
  score: number;
}

export interface SearchOut {
  hits: Summary[];
  hidden_stale: number;
  hidden_superseded: number;
  depth: number;
  error: string | null;
}

export interface CommitInfo {
  sha: string;
  summary: string;
  time: number;
}

export interface AnchorOut {
  forum: string;
  path: string;
  lines: [number, number] | null;
  sha: string;
  state: "fresh" | "stale" | "gone" | "unknown";
  moved_to: string | null;
}

export interface LinkOut {
  kind: "post" | "commit";
  forum: string;
  id: string;
  text: string;
  level: number;
  missing: boolean;
}

/** An entry, with its comments under it in `children`. */
export interface EntryOut extends Summary {
  title: string | null;
  statuses: Status[];
  html: string;
  body: string;
  author_kind: "human" | "agent";
  model: string | null;
  role: string | null;
  session: string | null;
  fields: [string, string][];
  files: AnchorOut[];
  links: LinkOut[];
  supersedes: Summary[];
  superseded_by: Summary[];
  incoming: Summary[];
  commit_list: CommitInfo[];
  excerpt: string | null;
  children: EntryOut[];
}

export interface EntryPage {
  entry: EntryOut;
  /** The id asked for: the entry itself, or a comment inside it. */
  focus: string;
}

export interface FileOut {
  path: string;
  sha: string;
  text: string | null;
  head_text: string | null;
  diff: string | null;
  moved_to: string | null;
  gone: boolean;
  language: string;
}

export interface CommitOut {
  sha: string;
  author: string;
  time: number;
  summary: string;
  body: string;
  patch: string;
  truncated: boolean;
}

export interface GraphNode {
  key: string;
  forum: string;
  id: string;
  title: string;
  /** The label: a reserved tag, another tag, or entry. */
  kind: string;
  status: Status | null;
  tags: string[];
  level: number;
  comments: number;
  waiting: boolean;
  created: string;
}

export interface GraphEdge {
  from: string;
  to: string;
  kind: "link" | "supersedes";
}

export interface Graph {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

export interface Completion {
  insert: string;
  label: string;
  detail: string;
}

export interface WriteOut {
  id: string;
  warnings: string[];
}

export type Change =
  | { type: "status"; status: Status }
  | { type: "supersedes"; old: string }
  | { type: "body"; body: string }
  | { type: "title"; title: string }
  | { type: "tags"; tags: string[] }
  | { type: "to"; to: string | null }
  | { type: "fields"; fields: [string, string][] };

export const api = {
  workspace: () => invoke<ForumInfo[]>("workspace"),
  workspaceAdd: (dir: string, initName?: string) => invoke<ForumInfo[]>("workspace_add", { dir, initName }),
  workspaceRemove: (name: string) => invoke<ForumInfo[]>("workspace_remove", { name }),
  search: (query: string, depth?: number, limit?: number) => invoke<SearchOut>("search", { query, depth, limit }),
  quickOpen: (pattern: string, limit?: number) => invoke<Summary[]>("quick_open", { pattern, limit }),
  entry: (forum: string, id: string) => invoke<EntryPage>("entry", { forum, id }),
  waiting: (who?: string) => invoke<Summary[]>("waiting", { who: who ?? null }),
  fileView: (forum: string, path: string, sha?: string) => invoke<FileOut>("file_view", { forum, path, sha }),
  commitView: (forum: string, sha: string) => invoke<CommitOut>("commit_view", { forum, sha }),
  graph: () => invoke<Graph>("graph"),
  tracker: (forum: string) => invoke<string>("tracker", { forum }),
  complete: (forum: string, what: "post" | "file" | "commit" | "tag" | "field" | "value", prefix: string) =>
    invoke<Completion[]>("complete", { forum, what, prefix }),
  createPost: (p: {
    forum: string;
    title?: string;
    tags: string[];
    to?: string;
    fields?: [string, string][];
    body: string;
    supersedes?: string[];
    status?: Status;
  }) =>
    invoke<WriteOut>("create_post", {
      forum: p.forum,
      title: p.title || null,
      tags: p.tags,
      to: p.to || null,
      fields: p.fields ?? [],
      body: p.body,
      supersedes: p.supersedes ?? [],
      status: p.status ?? null,
    }),
  comment: (forum: string, on: string, body: string) => invoke<WriteOut>("comment", { forum, on, body }),
  update: (forum: string, id: string, change: Change) => invoke<void>("update_post", { forum, id, change }),
};
