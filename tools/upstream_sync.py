#!/usr/bin/env python3
"""Brings a newer WinRust (https://github.com/HuhDept/WinRust, MIT OR Apache-2.0) into Moon Shell.

Moon Shell is WinRust, renamed, plus our own changes (the same way Moon Explorer stands on rustyfiles). The WinRust we stand on
(tools/upstream.json) and the new one are renamed the same way, and only the difference between the two is merged into our tree
with git's three-way merge. What both sides changed comes out as a conflict to solve by hand.

    git clone https://github.com/HuhDept/WinRust ../WinRust
    python3 tools/upstream_sync.py ../WinRust v0.9.1      # merges into the working tree, nothing is committed
    git status                                            # solve the conflicts, check, commit

    python3 tools/upstream_sync.py ../WinRust --import    # only for the first import: writes the renamed files, no merge

How the name is written:
  WinRust  -> MoonShell    (folders, registry keys, tasks, window classes, and texts: one word, so both sides of a lookup agree)
  winrust  -> moonshell    (file names, protocols)
Kept: Rust identifiers and the crate `winrust-common` (easier merges), WINRUST_* variables, the look codes WINRUST-LOOK-1 (looks
shared by WinRust users still import), and the address of WinRust's own mod store, whose mods are signed by its moderators.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STATE = os.path.join(ROOT, "tools", "upstream.json")
REPO = "Luna-OS/Moon-Windows-Theme"

# Upstream's own project files (CI, site, translated READMEs, rules for contributors), the files that are ours to write,
# and the file manager Moon Explorer took the place of.
NOT_TAKEN = re.compile(
    r"^(plugins/(rust-explorer|rs-shell)/|\.github/|\.claude/|bucket/|docs/screenshots/|README[\w.-]*\.md$|ROADMAP[\w.-]*\.md$|ANTHROPIC-[\w-]*\.md$|CODE_SIGNING\.md$"
    r"|CONTRIBUTING\.md$|SECURITY\.md$|docs/dev-channel-owner-setup\.md$|\.gitignore$|\.gitattributes$|update-key\.pub$"
    r"|dev-update-key\.pub$|app\.ico$|assets/logo\.svg$|scripts/(publish|release|sign-mods)\.ps1$)"
)
KEEP = [
    "raw.githubusercontent.com/HuhDept/WinRust",
    "github.com/HuhDept/WinRust/blob/main/mods",
    "winrust-common", "winrust-picker",
]


def rebrand(text):
    for i, k in enumerate(KEEP):
        text = text.replace(k, f"\0{i}\0")
    text = text.replace("HuhDept/WinRust", REPO)
    text = text.replace("WinRust", "MoonShell").replace("WINRUST-UPDATE:", "MOONSHELL-UPDATE:")
    # an identifier (winrust_common, run_winrust) keeps its name; a file name or protocol does not
    text = re.sub(r"(?<!_)winrust(?!_)", "moonshell", text)
    for i, k in enumerate(KEEP):
        text = text.replace(f"\0{i}\0", k)
    return text


def rename_path(path):
    return re.sub(r"(?<!_)winrust(?!_|-common)", "moonshell", path.replace("WinRust", "MoonShell"))


def git(*args, cwd=ROOT, env=None):
    r = subprocess.run(["git", *args], cwd=cwd, stdout=subprocess.PIPE, env={**os.environ, **(env or {})}, check=True)
    return r.stdout.decode().strip()


def renamed_files(upstream, commit, folder):
    """Upstream's files at `commit`, renamed, written into `folder`."""
    os.makedirs(folder, exist_ok=True)
    archive = subprocess.Popen(["git", "archive", commit], cwd=upstream, stdout=subprocess.PIPE)
    subprocess.run(["tar", "-x", "-C", folder], stdin=archive.stdout, check=True)
    if archive.wait() != 0:
        sys.exit(f"git archive {commit} failed in {upstream}")
    for here, _, files in os.walk(folder):
        for name in files:
            path = os.path.join(here, name)
            rel = os.path.relpath(path, folder).replace(os.sep, "/")
            if NOT_TAKEN.search(rel):
                os.remove(path)
                continue
            if os.path.islink(path):
                continue
            with open(path, "rb") as f:
                raw = f.read()
            if b"\0" not in raw and not rel.startswith(("LICENSE", "plugins/view-bar-spotify/README")):  # the credits there name WinRust
                try:
                    new = rebrand(raw.decode("utf-8")).encode("utf-8")
                except UnicodeDecodeError:
                    new = raw
                if new != raw:
                    with open(path, "wb") as f:
                        f.write(new)
            to = os.path.join(folder, rename_path(rel))
            if to != path:
                os.makedirs(os.path.dirname(to), exist_ok=True)
                os.rename(path, to)


def renamed_tree(upstream, commit, work):
    folder = os.path.join(work, commit[:12])
    renamed_files(upstream, commit, folder)
    env = {"GIT_INDEX_FILE": os.path.join(work, commit[:12] + ".index"), "GIT_WORK_TREE": folder, "GIT_DIR": git("rev-parse", "--absolute-git-dir")}
    git("-c", "core.autocrlf=false", "add", "-A", "-f", ".", cwd=folder, env=env)
    return git("write-tree", cwd=folder, env=env)


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    upstream = os.path.abspath(sys.argv[1])
    with open(STATE, encoding="utf-8") as f:
        state = json.load(f)
    work = tempfile.mkdtemp(prefix="upstream-sync-")
    try:
        if "--import" in sys.argv:
            renamed_files(upstream, state["commit"], os.path.join(work, "files"))
            shutil.copytree(os.path.join(work, "files"), ROOT, dirs_exist_ok=True, symlinks=True)
            return
        ref = sys.argv[2] if len(sys.argv) > 2 else git("describe", "--tags", "--abbrev=0", cwd=upstream)
        new = git("rev-parse", ref + "^{commit}", cwd=upstream)
        if new == state["commit"]:
            print(f"already on {ref}")
            return
        if git("status", "--porcelain", "--untracked-files=no"):
            sys.exit("the working tree has changes: commit them first")
        who = {f"GIT_{n}_{k}": v for n in ("AUTHOR", "COMMITTER") for k, v in (("NAME", "upstream-sync"), ("EMAIL", "sync@localhost"))}
        before = git("commit-tree", renamed_tree(upstream, state["commit"], work), "-m", "WinRust before", env=who)
        after = git("commit-tree", renamed_tree(upstream, new, work), "-p", before, "-m", f"WinRust {ref}", env=who)
    finally:
        shutil.rmtree(work, ignore_errors=True)
    print(f"merging {state['commit'][:8]} -> {ref} ({new[:8]})")
    subprocess.run(["git", "-c", "merge.renameLimit=20000", "-c", "merge.conflictStyle=zdiff3", "cherry-pick", "--no-commit", after], cwd=ROOT)
    state.update(version=ref, commit=new)
    with open(STATE, "w", encoding="utf-8") as f:
        f.write(json.dumps(state, indent=2) + "\n")
    conflicts = git("diff", "--name-only", "--diff-filter=U")
    print(f"conflicts:\n{conflicts}" if conflicts else "merged without conflicts")


if __name__ == "__main__":
    main()
