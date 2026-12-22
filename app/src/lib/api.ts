// Typed wrappers over the Tauri commands in src-tauri/src/lib.rs.
import { invoke } from "@tauri-apps/api/core";

export type Kind = "task" | "question" | "decision" | "finding" | "note" | "answer" | "reply";
export type Status = "todo" | "doing" | "done" | "blocked" | "open" | "resolved";

export const ROOT_KINDS: Kind[] = ["task", "question", "decision", "finding", "note"];
export const STATUSES: Record<string, Status[]> = {
  task: ["todo", "doing", "done", "blocked"],
  question: ["open", "resolved"],
  finding: ["open", "resolved"],
};

export interface ForumInfo {
  name: string;
  root: string;
  goal: string;
  tags: string[];
  posts: number;
  drafts: number;
  /** Published agent posts nobody has verified yet. */
  unverified: number;
  errors: [string, string][];
  has_git: boolean;
}

export interface Summary {
  forum: string;
  id: string;
  kind: Kind;
  title: string;
  is_root: boolean;
  thread: string;
  thread_title: string;
  status: Status | null;
  tags: string[];
  /** 0 current, 1 stale, 2 superseded */
  level: number;
  gone: boolean;
  draft: boolean;
  verified: boolean;
  agent: boolean;
  author: string;
  created: string;
  last_active: string;
  replies: number;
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
  path: string;
  lines: [number, number] | null;
  sha: string;
  state: "fresh" | "stale" | "gone" | "unknown";
  moved_to: string | null;
}

export interface PostOut extends Summary {
  html: string;
  body: string;
  author_kind: "human" | "agent";
  author_name: string | null;
  model: string | null;
  role: string | null;
  session: string | null;
  verified_by: string | null;
  reply_to: string | null;
  accepted: string | null;
  supersedes: Summary[];
  superseded_by: Summary[];
  linked_from: Summary[];
  anchors: AnchorOut[];
  commit_list: CommitInfo[];
  excerpt: string | null;
}

export interface ThreadOut {
  root: PostOut;
  replies: PostOut[];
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
  kind: Kind;
  status: Status | null;
  tags: string[];
  level: number;
  replies: number;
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
  | { type: "approve" }
  | { type: "verify" }
  | { type: "unverify" }
  | { type: "accept"; answer: string }
  | { type: "supersedes"; old: string }
  | { type: "body"; body: string }
  | { type: "title"; title: string }
  | { type: "tags"; tags: string[] };

export const api = {
  workspace: () => invoke<ForumInfo[]>("workspace"),
  workspaceAdd: (dir: string, initName?: string) => invoke<ForumInfo[]>("workspace_add", { dir, initName }),
  workspaceRemove: (name: string) => invoke<ForumInfo[]>("workspace_remove", { name }),
  search: (query: string, depth?: number, limit?: number) => invoke<SearchOut>("search", { query, depth, limit }),
  quickOpen: (pattern: string, limit?: number) => invoke<Summary[]>("quick_open", { pattern, limit }),
  thread: (forum: string, id: string) => invoke<ThreadOut>("thread", { forum, id }),
  fileView: (forum: string, path: string, sha?: string) => invoke<FileOut>("file_view", { forum, path, sha }),
  commitView: (forum: string, sha: string) => invoke<CommitOut>("commit_view", { forum, sha }),
  graph: () => invoke<Graph>("graph"),
  tracker: (forum: string) => invoke<string>("tracker", { forum }),
  complete: (forum: string, what: "post" | "file" | "commit", prefix: string) =>
    invoke<Completion[]>("complete", { forum, what, prefix }),
  createPost: (p: {
    forum: string;
    kind: Kind;
    title: string;
    tags: string[];
    body: string;
    supersedes?: string[];
    status?: Status;
  }) => invoke<WriteOut>("create_post", { ...p, supersedes: p.supersedes ?? [], status: p.status ?? null }),
  reply: (forum: string, id: string, body: string, answer: boolean) =>
    invoke<WriteOut>("reply", { forum, id, body, answer }),
  update: (forum: string, id: string, change: Change) => invoke<void>("update_post", { forum, id, change }),
  discard: (forum: string, id: string) => invoke<void>("discard", { forum, id }),
  tagAdd: (forum: string, tag: string) => invoke<string[]>("tag_add", { forum, tag }),
};
