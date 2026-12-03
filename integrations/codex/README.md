# Lantern Lattice for Codex

Connects Codex to [Lantern Lattice](../../README.md), the call graph of a project. It bundles:

- **MCP server** `latt`, the `latt mcp` command, which runs in the project's directory.
- **Skill** `latt-code`: when to use it instead of searching text through the shell or editing with
  `apply_patch`.
- **Hook**: the first command that reads a git repository's files through the shell in a session is
  refused once, with what to use instead, unless the session has used Lantern Lattice already. So is
  the first `apply_patch` of its files. Repeating the call goes through. Once the session has used
  Lantern Lattice, a read through the shell is refused every time; pipe filters, builds and tests are
  not. Images, PDFs, files git ignores and files outside the repository are left alone. It reads no
  graph and takes about 15 ms; a `latt` too old for it changes nothing.

## Install

The `latt` binary must be on your `PATH`: see [how to install it](../../README.md#install).

Then:

```bash
codex plugin marketplace add julymetodiev/lantern-lattice
codex plugin add latt@latt
```

Codex asks you to trust the hook once, as it does every plugin's: open `/hooks` in the CLI, or
Settings > Hooks in the desktop app, and trust `latt`. Until then the hook is skipped, and the server
and the skill work all the same.

A new version comes with `codex plugin add latt@latt` again, after `codex plugin marketplace upgrade latt`
for a marketplace added from GitHub; one added from a folder is read from the disk as it is. Codex asks
for the hook's trust again then, as the copy it runs is new.

Nothing else to start. The first tool call in a git repository starts Lantern Lattice's daemon, which
stops after 30 idle minutes. The first index of a project takes a minute or more; until it is done, an
answer is marked provisional.
