"""Runs in the container beside Claude Code: logs every open, change, rename
and delete of the project's memory files, and every start of `forum`.

    python watch.py <app folder> <output folder>

Uses fanotify, which Docker keeps from an ordinary container. So agent.py runs
this in a helper container that has the right to and enters the benchmarked one;
that one, with Claude in it, gets no extra rights. The
kernel holds each open of a watched file until this process has written down
who is asking, so nothing can be missed or read before it is logged, and the
content before and after each write is exact. It also holds each program start,
to know who a process was when it deletes a file and is gone at once. Opens
outside the watched places aren't slowed at all.

Writes `access.jsonl` (events, times in ns since 1970) and `blobs/<sha256>`
(every version of every watched file).
"""

import ctypes
import fcntl
import hashlib
import json
import os
import queue
import select
import signal
import stat
import struct
import sys
import threading
import time
from collections import deque

APP, OUT = sys.argv[1].rstrip("/"), sys.argv[2]
BINARIES = {"/usr/local/bin/forum": "wrapper", "/opt/bench/forum": "forum"}
TREES = (f"{APP}/.forum", f"{APP}/.claude")
FILES = (f"{APP}/NOTES.md", f"{APP}/CLAUDE.md")

CLOSE_WRITE, CLOSE_NOWRITE, OPEN_PERM, OPEN_EXEC_PERM = 0x8, 0x10, 0x10000, 0x40000
CREATE, DELETE, RENAME, ONDIR, ON_CHILD, OVERFLOW = 0x100, 0x200, 0x10000000, 0x40000000, 0x08000000, 0x4000
MARK_ADD, MARK_MOUNT = 0x1, 0x10

libc = ctypes.CDLL(None, use_errno=True)
libc.fanotify_mark.argtypes = [ctypes.c_int, ctypes.c_uint, ctypes.c_uint64, ctypes.c_int, ctypes.c_char_p]
ME = os.getpid()


def check(r, what):
    if r < 0:
        raise OSError(ctypes.get_errno(), what)
    return r


# Two groups: opens and closes (which can block the opener), and names coming
# and going (which can't be asked for in the same group).
access = check(libc.fanotify_init(0x1 | 0x2 | 0x4 | 0x10 | 0x20, os.O_RDONLY | os.O_CLOEXEC | os.O_LARGEFILE), "fanotify_init")
names = check(libc.fanotify_init(0x1 | 0x2 | 0x10 | 0x20 | 0x400 | 0x800, os.O_CLOEXEC), "fanotify_init names")

lines = queue.SimpleQueue()
count = 0


def log(**row):
    """Rows are numbered, so a missing one shows."""
    global count
    count += 1
    lines.put(dict(n=count, **row))


def writer():
    """Saves on its own thread: the output folder can be a slow host mount."""
    with open(f"{OUT}/access.jsonl", "a", encoding="utf-8") as f:
        while True:
            row = lines.get()
            if isinstance(row, tuple):
                with open(f"{OUT}/blobs/{row[0]}", "wb") as b:
                    b.write(row[1])
                continue
            if row is None:
                return
            f.write(json.dumps(row) + "\n")
            f.flush()


def watched(path):
    return path in FILES or path.startswith(tuple(t + "/" for t in TREES)) or path in TREES


# --- content -----------------------------------------------------------------
saved = set()
content = {}  # path -> sha256 of its present content
inode = {}  # path -> inode, for files that were opened. Both follow the events,
# not the disk, which can be ahead of them.
handles = {}  # directory file handle -> path


def blob(data):
    sha = hashlib.sha256(data).hexdigest()
    if sha not in saved:
        saved.add(sha)
        lines.put((sha, data))
    return sha


def read_fd(fd):
    data, at = [], 0
    while chunk := os.pread(fd, 1 << 20, at):
        data.append(chunk)
        at += len(chunk)
    return b"".join(data)


def handle(path):
    buf = ctypes.create_string_buffer(struct.pack("Ii", 128, 0) + bytes(128), 136)
    mount = ctypes.c_int()
    check(libc.name_to_handle_at(-100, path.encode(), buf, ctypes.byref(mount), 0x200), f"name_to_handle_at {path}")
    size, kind = struct.unpack_from("Ii", buf.raw)
    return kind, buf.raw[8 : 8 + size]


def mark_dir(path):
    p = path.encode()
    check(libc.fanotify_mark(access, MARK_ADD, OPEN_PERM | CLOSE_WRITE | CLOSE_NOWRITE | ONDIR | ON_CHILD, -100, p), f"mark {path}")
    check(libc.fanotify_mark(names, MARK_ADD, CREATE | DELETE | RENAME | ONDIR, -100, p), f"mark names {path}")
    handles[handle(path)] = path


def mark_tree(path):
    """Watch a directory and all in it. Opens them: use it through `aside`."""
    todo = [path]
    while todo:
        path = todo.pop()
        mark_dir(path)
        todo += [e.path for e in os.scandir(path) if e.is_dir(follow_symlinks=False)]


def under(tree):
    return [os.path.join(folder, name) for folder, _, fs in os.walk(tree) for name in fs]


def load(path):
    try:
        with open(path, "rb") as f:
            return blob(f.read())
    except OSError as e:
        return f"unreadable: {e.strerror}"


def files_now():
    """Content of every watched file, read from disk."""
    found = [p for tree in TREES for p in under(tree)] + [f for f in FILES if os.path.exists(f)]
    return {p: load(p) for p in found}


# --- who -----------------------------------------------------------------------
known = {}
last = {}  # pid -> what it was when it was last looked at


def who(pid):
    """The process behind an event that didn't wait for us: it may be gone."""
    key = process(pid)
    if key is None and pid in last:
        key, program, parent = last[pid]
        if program:  # it was starting this then
            key = f"{key}>{program}"
            if key not in known:
                known[key] = True
                log(ev="process", key=key, pid=pid, name=os.path.basename(program), exe=program, argv=[program], parent=parent)
    return key


def process(pid):
    """A key for this process image, logging what it is the first time."""
    try:
        with open(f"/proc/{pid}/stat", "rb") as f:
            text = f.read().decode(errors="replace")
        name, rest = text[text.index("(") + 1 : text.rindex(")")], text[text.rindex(")") + 2 :].split()
        ppid, start = int(rest[1]), rest[19]
        key = f"{pid}/{start}/{name}"
        if key in known:
            last[pid] = (key, None, known[key])
            return key
        with open(f"/proc/{pid}/cmdline", "rb") as f:
            argv = f.read().decode(errors="replace").split("\0")[:-1]
        if not argv:  # it is ending: nothing left but its name
            return None
        try:
            exe = os.readlink(f"/proc/{pid}/exe")
        except OSError:
            exe = None
        parent = known[key] = process(ppid) if ppid > 1 and name != "claude" else None
        last[pid] = (key, None, parent)
        log(ev="process", key=key, pid=pid, ppid=ppid, name=name, exe=exe, argv=argv, parent=parent)
        return key
    except (OSError, ValueError):
        return None


# --- events ---------------------------------------------------------------------
pending, renames = deque(), deque()


def pull_access():
    while True:
        try:
            data = os.read(access, 24 * 256)
        except BlockingIOError:
            return
        t = time.time_ns()
        for at in range(0, len(data), 24):
            _, _, _, _, mask, fd, pid = struct.unpack_from("=IBBHQii", data, at)
            pending.append((t, mask, fd, pid))


def pull_names():
    while True:
        try:
            data = os.read(names, 1 << 16)
        except BlockingIOError:
            return
        t, at = time.time_ns(), 0
        while at < len(data):
            size, _, _, meta, mask, _, pid = struct.unpack_from("=IBBHQii", data, at)
            info, places = at + meta, {}
            while info < at + size:
                kind, _, length = struct.unpack_from("=BBH", data, info)
                n, hkind = struct.unpack_from("=Ii", data, info + 12)
                h = data[info + 20 : info + 20 + n]
                name = data[info + 20 + n : info + length].split(b"\0")[0].decode(errors="replace")
                places[kind] = ((hkind, h), name)
                info += length
            renames.append((t, mask, pid, places))
            at += size


def path_of(fd):
    path = os.readlink(f"/proc/self/fd/{fd}")
    return (path[:-10], True) if path.endswith(" (deleted)") else (path, False)


def closed(t, mask, fd, pid):
    path, _ = path_of(fd)
    if watched(path) and pid != ME:
        ino = os.fstat(fd).st_ino
        now = [p for p, i in inode.items() if i == ino]
        if not now:  # opened under another name, and renamed since: see the rename
            os.close(fd)
            return
        if mask & CLOSE_WRITE and mask & CLOSE_NOWRITE:
            # Two opens closed back to back: the kernel joins the closes.
            log(ev="close", t=t, pid=pid, path=now[0], ino=ino, wrote=False)
        row = dict(ev="close", t=t, pid=pid, path=now[0], ino=ino, wrote=bool(mask & CLOSE_WRITE))
        if mask & CLOSE_WRITE:
            row["after"] = blob(read_fd(fd))
            for p in now:  # more than one if the file has several names
                content[p] = row["after"]
        log(**row)
    os.close(fd)


def named(t, mask, pid, places):
    def full(kind):
        h, name = places.get(kind, (None, None))
        return f"{handles[h]}/{name}" if h in handles else None

    if mask & OVERFLOW:
        log(ev="overflow", t=t)
        return
    folder = bool(mask & ONDIR)
    if mask & RENAME:
        old, new = full(10), full(12)
        if not any(p and watched(p) for p in (old, new)) or pid == ME:
            return
        row = dict(ev="rename", t=t, pid=pid, who=who(pid), old=old, new=new, dir=folder)
        if folder:
            for p in [p for p in content if old and p.startswith(old + "/")]:
                sha = content.pop(p)
                if new and watched(new):
                    content[new + p[len(old) :]] = sha
            for p in [p for p in inode if old and (p == old or p.startswith(old + "/"))]:
                ino = inode.pop(p)
                if new:
                    inode[new + p[len(old) :]] = ino
            for h, p in list(handles.items()):
                if old and (p == old or p.startswith(old + "/")):
                    if new:
                        handles[h] = new + p[len(old) :]
            if new and watched(new):
                arrived(new, row)
        else:
            row["before"] = content.get(new)
            sha = content.pop(old, None) if old else None
            inode.pop(new, None)
            if old in inode:
                inode[new] = inode.pop(old)
            if new and watched(new):
                if sha is None:
                    sha = aside(lambda: load(new))
                content[new] = sha
                if new not in inode:  # comes from outside; it can still be open
                    try:
                        inode[new] = os.lstat(new).st_ino
                    except OSError:
                        pass
            row["after"] = sha
        log(**row)
        return
    path = full(2)
    if not path or not watched(path) or pid == ME:
        return
    if mask & DELETE and mask & CREATE:  # the kernel joins the two if they come close together
        both = (DELETE, CREATE) if os.path.lexists(path) else (CREATE, DELETE)
        for one in both:
            named(t, one | mask & ONDIR, pid, places)
        return
    row = dict(ev="delete" if mask & DELETE else "create", t=t, pid=pid, who=who(pid), path=path, dir=folder)
    if mask & DELETE:
        inode.pop(path, None)
        row["before"] = content.pop(path, None)
        handles_gone = [h for h, p in handles.items() if p == path]
        for h in handles_gone if folder else []:
            del handles[h]
    elif folder:
        arrived(path, row)
    else:
        try:
            s = os.lstat(path)
            if s.st_nlink > 1 or stat.S_ISLNK(s.st_mode):  # a link: nobody opens it to fill it
                row["after"] = content[path] = aside(lambda: load(path))
        except OSError:
            pass
    log(**row)


def arrived(path, row):
    """A new directory: watch it, and note files that were put in before."""

    def look():
        mark_tree(path)
        return {p: load(p) for p in under(path) if p not in content}

    try:
        found = aside(look)
    except OSError as e:
        row["not_watched"] = str(e)
        return
    if found:
        content.update(found)
        row["already_in_it"] = found


def aside(work):
    """Run something that opens watched files. The kernel asks us about our
    own opens too, so a thread does the work while this one answers."""
    got = []

    def run():
        try:
            got.append((work(), None))
        except BaseException as e:
            got.append((None, e))

    th = threading.Thread(target=run)
    th.start()
    while th.is_alive():
        pull_access()
        for e in [e for e in pending if e[3] == ME]:
            pending.remove(e)
            answer(e)
        th.join(0.0002)
    result, error = got[0]
    if error:
        raise error
    return result


def answer(event):
    _, mask, fd, _ = event
    if mask & (OPEN_PERM | OPEN_EXEC_PERM):
        os.write(access, struct.pack("=iI", fd, 1))
    os.close(fd)


def settle():
    """Handle the names that changed so far. A close queued before a rename
    comes first: it says what the renamed file holds."""
    pull_names()
    pull_access()
    if not renames:
        return
    for e in [e for e in pending if not e[1] & (OPEN_PERM | OPEN_EXEC_PERM | OVERFLOW)]:
        pending.remove(e)
        closed(*e)
    while renames:
        named(*renames.popleft())


def opened(event):
    t, mask, fd, pid = event
    try:
        path, _ = path_of(fd)
        if pid == ME:
            return
        if mask & OPEN_EXEC_PERM and path not in BINARIES:
            key = process(pid)
            if key and "/ld-" not in path:
                last[pid] = (key, path, known[key])
        elif mask & OPEN_EXEC_PERM:
            try:
                cwd = os.readlink(f"/proc/{pid}/cwd")
            except OSError:
                cwd = None
            log(ev="exec", t=t, pid=pid, who=process(pid), what=BINARIES[path], cwd=cwd)
            if BINARIES[path] == "forum":
                end = os.pidfd_open(pid)
                running[end] = pid
                poll.register(end, select.POLLIN)
        elif mask & OPEN_PERM and watched(path):
            settle()
            s = os.fstat(fd)
            folder = stat.S_ISDIR(s.st_mode)
            inode[path] = s.st_ino
            log(ev="open", t=t, pid=pid, who=process(pid), path=path, ino=s.st_ino, dir=folder, before=content.get(path))
    finally:
        answer(event)


running = {}  # pidfd -> pid of a `forum`


def ended(fd):
    """The kernel's word on how a `forum` ended, also when it was killed."""
    pid, info = running.pop(fd), bytearray(struct.pack("=Q", 8) + bytes(56))
    poll.unregister(fd)
    try:
        fcntl.ioctl(fd, 3 << 30 | 64 << 16 | 0xFF << 8 | 11, info)  # PIDFD_GET_INFO
        mask, status = struct.unpack_from("=Q", info)[0], struct.unpack_from("=i", info, 60)[0]
        status = status if mask & 8 else None
    except OSError:
        status = None
    log(ev="exit", t=time.time_ns(), pid=pid, code=None if status is None else status >> 8 & 0xFF, signal=None if status is None else status & 0x7F)
    os.close(fd)


def step():
    settle()
    while pending:
        event = pending.popleft()
        if event[1] & OVERFLOW:
            log(ev="overflow", t=event[0])
        elif event[1] & (OPEN_PERM | OPEN_EXEC_PERM):
            opened(event)
        else:
            closed(*event)
        settle()


go = True


def stop(*_):
    global go
    go = False


os.makedirs(f"{OUT}/blobs", exist_ok=True)
signal.signal(signal.SIGTERM, stop)
thread = threading.Thread(target=writer)
thread.start()
poll = select.poll()
poll.register(access, select.POLLIN)
poll.register(names, select.POLLIN)
content.update(files_now())  # before anything is marked
try:
    mark_dir(APP)
    for tree in TREES:
        if os.path.isdir(tree):
            aside(lambda: mark_tree(tree))
    check(libc.fanotify_mark(access, MARK_ADD | MARK_MOUNT, OPEN_EXEC_PERM, -100, b"/"), "mark program starts")
    log(ev="start", t=time.time_ns(), files=dict(content), binaries=BINARIES)
    print("watching", flush=True)
    while go:
        ready = poll.poll(200)
        step()
        for fd, _ in ready:
            if fd in running:
                ended(fd)
    step()
except BaseException as e:
    log(ev="error", t=time.time_ns(), error=repr(e))
    raise
finally:
    # Closing the group lets every waiting open through.
    os.close(access)
    os.close(names)
    log(ev="stop", t=time.time_ns(), files=files_now(), expected=dict(content))
    lines.put(None)
    thread.join()
