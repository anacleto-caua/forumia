// Saved searches: a per-machine convenience, kept in localStorage.
const KEY = "forumia.saved";

function read(): { name: string; query: string }[] {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "[]");
  } catch {
    return [];
  }
}

export const saved = $state({ list: read() });

function write() {
  try {
    localStorage.setItem(KEY, JSON.stringify(saved.list));
  } catch {
    /* storage off: keep it for this run only */
  }
}

export function addSaved(name: string, query: string) {
  saved.list = [...saved.list.filter((s) => s.name !== name), { name, query }];
  write();
}

export function removeSaved(name: string) {
  saved.list = saved.list.filter((s) => s.name !== name);
  write();
}
