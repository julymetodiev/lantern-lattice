#!/usr/bin/env python3
"""Architecture rule 10: every direct dependency is on its latest stable version.

Compares what the manifests declare with crates.io. `cargo outdated` compares the lock file, and
can miss a dependency a major version behind. Every registry is asked at once; crates come from the
sparse index cargo reads, as crates.io asks of tools (its API allows one request a second).
"""
import json, pathlib, re, sys, tomllib, urllib.request
from concurrent.futures import ThreadPoolExecutor


def declared():
    root = tomllib.load(open("Cargo.toml", "rb"))
    found = {}
    tables = [root["workspace"]["dependencies"]]
    for manifest in pathlib.Path("crates").glob("*/Cargo.toml"):
        crate = tomllib.load(open(manifest, "rb"))
        for target in crate.get("target", {}).values():
            tables.append(target.get("dependencies", {}))
        tables += [crate.get(section, {}) for section in ("dependencies", "dev-dependencies", "build-dependencies")]
    for table in tables:
        for name, spec in table.items():
            if isinstance(spec, dict) and (spec.get("workspace") or "path" in spec):
                continue
            found[name] = spec if isinstance(spec, str) else spec["version"]
    return found


def fetch(url):
    request = urllib.request.Request(url, headers={"User-Agent": "latt-check-deps"})
    with urllib.request.urlopen(request, timeout=20) as response:
        return response.read()


def index_path(name):
    """Where the sparse index keeps a crate: by the length of its name and its first letters."""
    name = name.lower()
    if len(name) <= 2:
        return f"{len(name)}/{name}"
    if len(name) == 3:
        return f"3/{name[0]}/{name}"
    return f"{name[:2]}/{name[2:4]}/{name}"


def newest_stable(index):
    """The highest release of an index file that is not yanked and not a prerelease."""
    releases = []
    for line in index.decode().splitlines():
        entry = json.loads(line)
        version = entry["vers"].split("+")[0]
        if not entry["yanked"] and "-" not in version:
            releases.append(tuple(int(part) for part in version.split(".")))
    return ".".join(map(str, max(releases)))


def behind(version, newest):
    """A declared `1.2` is current only if the newest is the same in every part it names."""
    parts = version.lstrip("^=").split(".")
    return parts != newest.split("+")[0].split(".")[: len(parts)]


def tested(path, constant):
    return re.search(rf'{constant}: &str = "(.+?)"', pathlib.Path(path).read_text()).group(1)


# The programs Lantern Lattice runs, with the version each was measured with, which is in the code,
# and where the newest is said.
GO_TOOLS = "crates/latt-resolve-go/src/tools.rs"
TOOLS = [
    ("tsrs", tested("crates/latt-resolve-lsp/src/tsrs.rs", "TESTED_VERSION"),
     "https://registry.npmjs.org/tsrs/latest", lambda answer: answer["version"]),
    ("pyrefly", tested("crates/latt-resolve-lsp/src/pyrefly.rs", "TESTED_VERSION"),
     "https://pypi.org/pypi/pyrefly/json", lambda answer: answer["info"]["version"]),
    ("scip-go", tested(GO_TOOLS, "SCIP_GO_TESTED"),
     "https://proxy.golang.org/github.com/scip-code/scip-go/@latest", lambda answer: answer["Version"].lstrip("v")),
    ("gopls", tested(GO_TOOLS, "GOPLS_TESTED"),
     "https://proxy.golang.org/golang.org/x/tools/gopls/@latest", lambda answer: answer["Version"].lstrip("v")),
    ("clangd-indexer", tested("crates/latt-resolve-clang/src/tools.rs", "CLANGD_INDEXER_TESTED"),
     "https://api.github.com/repos/clangd/clangd/releases/latest", lambda answer: answer["tag_name"]),
]

crates = sorted(declared().items())
with ThreadPoolExecutor(max_workers=16) as pool:
    crate_answers = pool.map(lambda entry: fetch(f"https://index.crates.io/{index_path(entry[0])}"), crates)
    tool_answers = pool.map(lambda tool: json.loads(fetch(tool[2])), TOOLS)
    stale = [(name, version, newest_stable(index)) for (name, version), index in zip(crates, crate_answers)]
    stale = [entry for entry in stale if behind(entry[1], entry[2])]
    for (name, version, _, newest), answer in zip(TOOLS, tool_answers):
        if version != newest(answer):
            stale.append((name, version, newest(answer)))
for name, version, newest in stale:
    print(f"error: {name} is at {version}, the latest is {newest}")
if not stale:
    print("every dependency is on its latest version")
sys.exit(1 if stale else 0)
