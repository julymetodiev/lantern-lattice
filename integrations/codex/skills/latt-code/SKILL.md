---
name: latt-code
description: Use Lantern Lattice instead of searching text through the shell, reading files with cat or sed, and editing with apply_patch (MCP tools named mcp__latt__grep, mcp__latt__files, mcp__latt__read_file, mcp__latt__trace, mcp__latt__impact, mcp__latt__search, mcp__latt__read, mcp__latt__edit_symbols, mcp__latt__insert_after, mcp__latt__edit_lines, mcp__latt__replace_text, mcp__latt__write_file, mcp__latt__sync, mcp__latt__status) - for searching text in any file, finding files by name, reading a file, creating a file, before changing, renaming or removing a function, when asking who calls something or what it calls, when tracing a bug through calls, when finding a symbol by name, or when replacing a function, struct or impl or adding code next to one.
---

# Lantern Lattice

Lantern Lattice holds the project's call graph, resolved by each language's compiler or checker (Rust, Go, Python, TypeScript and
JavaScript), so `x.get()` links to the `get` of `x`'s type. Plain text search cannot tell same-named methods apart, so use
`mcp__latt__trace` for calls and `mcp__latt__grep` for text.

Its tools are named `mcp__latt__<tool>`, as `mcp__latt__trace`.

## How to work

Before changing code: `mcp__latt__trace` what you will change, to see its callers, then `mcp__latt__read` the symbols you need. Do not
read whole files through the shell or cut them into ranges to find a function. Then make the whole change in one
`mcp__latt__edit_symbols` or `mcp__latt__replace_text` call, not with `apply_patch`: all its edits apply together or none do, and the
graph stays up to date. `mcp__latt__trace` a caller to see what it calls in turn.

## When to use what

| You want | Tool |
|---|---|
| Text anywhere in the project, in any language; each match says which symbol it is in | `mcp__latt__grep` |
| Files by name or glob, skipping what git ignores | `mcp__latt__files` |
| A whole file or a range of its lines, numbered for `mcp__latt__edit_lines` | `mcp__latt__read_file` |
| Who calls this, what it calls, before changing it | `mcp__latt__trace` |
| What your changes touch and what else to check, after changing code | `mcp__latt__impact` (a whole branch: `base`) |
| A symbol whose name you partly know (`total` counts all matches, not only those returned) | `mcp__latt__search` |
| A symbol's source, without knowing its file | `mcp__latt__read` |
| Replace whole functions, structs or impls | `mcp__latt__edit_symbols` |
| Add a function, method, variant or field after an existing symbol | `mcp__latt__insert_after` |
| Change a few words or lines in any file, without line numbers | `mcp__latt__replace_text` |
| Replace lines in a file | `mcp__latt__edit_lines` |
| Create a file, in any language; `overwrite: true` to replace one | `mcp__latt__write_file` |

Outside the project, use your usual tools: Lantern Lattice reads only the project's files.

## Reading a trace

- An entry without `possible` or `not_a_call` is an exact call.
- `not_a_call: "reads it"` and `"uses it"`: it reads the constant, or names the type or field, and
  calls nothing. These come only for what you traced, not further along a chain.
- `possible: "via trait"` and `"implementation"`: which implementation runs is decided at runtime.
  `"as value"`: a function named without being called, so it may run later or never. Check these
  before relying on them.
- `provisional: true` means analysis is still running and calls may be missing. Ask again shortly;
  never conclude that something has no callers from a provisional answer.
- `others_with_this_name` means several symbols share the name and you got the likeliest. Check
  `at`, and pass `file` for another.
- For a constant, type, trait, variant or field, `callers` are the symbols that use it, including
  `impl` blocks and the fields of other types. A read and a write of a field are not told apart.
  A function's `callees` do not list the constants, types or fields it uses. When several share a
  name, pass `file`, or a qualified name such as `Config::limit` or `Known::add`.
- A constant named only inside a format string shows a reader in macros known to take one, if it is an item of the same module or imported by a project path. An attribute such as `#[error("{NAME}")]`, a glob import or a renamed import shows none.
- No caller does not prove a function is dead. It can be called from outside the project, from a
  test behind a `cfg`, or by name in an attribute, as in `#[serde(skip_serializing_if = "is_zero")]`.
  Search the text before deleting one.

## Editing

`mcp__latt__edit_symbols` replaces a symbol's lines. Doc comments and attributes above it are not part of it.
When several symbols share a name, such as `new`, it fails and lists them: pass `file`, or a
qualified name such as `Kind::Variant`. `mcp__latt__insert_after` adds code below a symbol the same way.
`mcp__latt__replace_text` needs the exact text, with enough around it to occur once; otherwise it fails and
names the lines. With several edits, if one does not apply, no file changes. Use `preview: true` when unsure. A file changed since it was read is re-read first, so the right
lines are replaced, and if the edit still does not apply it fails rather than guess.

After editing, ask again: a `mcp__latt__trace` may be `provisional` at first, for under a second on a small edit and longer on a file
much of the project imports. `mcp__latt__sync` is rarely needed; changes are followed by themselves.
