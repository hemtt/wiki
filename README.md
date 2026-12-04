# Arma 3 Wiki

A project to store data about Arma 3 in a usable format, for tools like
[HEMTT](https://github.com/BrettMayson/HEMTT) to lint SQF with.

The [dist](https://github.com/hemtt/wiki/tree/dist) branch contains all the parsed files:

| Path | What | From |
| --- | --- | --- |
| `commands/<command>.yml` | scripting commands | [Category:Scripting Commands](https://community.bistudio.com/wiki/Category:Scripting_Commands) |
| `events/<namespace>/<id>.yml` | event handlers | the event handler pages of the wiki |
| `functions/arma3/<name>.yml` | base game functions (`BIS_fnc_*`, `BIN_fnc_*`) | [Category:Arma 3: Functions](https://community.bistudio.com/wiki/Category:Arma_3:_Functions) |
| `functions/<mod>/<name>.yml` | functions of [ACE3](https://github.com/acemod/ace3) (`ace`), [CBA](https://github.com/CBATeam/CBA_A3) (`cba`), [ACRE2](https://github.com/idi-systems/acre2) (`acre`), [ZEN](https://github.com/zen-mod/ZEN) (`zen`) | the documentation headers of their source files |
| `stringtables/<pbo>.yml` | localized `STR_` keys in every language | the game files: run by hand, see below |
| `report.json` | the results of the last run | |

Versions 0.4.x and below used the [dist](https://github.com/hemtt/wiki/tree/dist) branch.

## Clients

[Rust](https://github.com/hemtt/wiki/tree/main/clients/rust)

## Website

[wiki.hemtt.dev](https://wiki.hemtt.dev) shows everything on the `dist` branch:
search, typed syntax, examples, and links between commands, functions and event
handlers. See [website/README.md](website/README.md).

## Help Wanted

Checkout the open issues and help contribute to the Arma 3 Wiki!

## Development

Pages are read through the wiki API, which needs the WAF bypass token:
`BI_WAF_SKIP` in the environment, or a `BI_WAF_SKIP=...` line in
`waf_skip.md` (git-ignored). Downloaded pages are cached in `.cache/wiki` and
only downloaded again when their revision changes.

Every PAGE argument below accepts a title (`a == b`), a file key
(`a_%3D%3D_b`) or a wiki URL. Add `--offline` to use only the cache.

### Parsing

```sh
cargo run --bin arma3-wiki-parse                  # what CI runs: sync, parse everything, write dist/ and the report
cargo run --bin arma3-wiki-parse -- sync          # update the cache
cargo run --bin arma3-wiki-parse -- check setDir  # status, problems, and the change against dist/ (also function pages)
cargo run --bin arma3-wiki-parse -- failures      # failing pages grouped by problem (--partial, --verbose, --names)
cargo run --bin arma3-wiki-parse -- failures --loose   # pages that pass but have vague types
cargo run --bin arma3-wiki-parse -- parse --out /tmp/a # write every result elsewhere, to diff a parser change
cargo run --bin arma3-wiki-parse -- events        # event handlers: write dist/events, list failures
cargo run --bin arma3-wiki-parse -- events HandleDamage  # one handler's output (`id` or `namespace/id`)
cargo run --bin arma3-wiki-parse -- events --untyped     # handlers with vague argument types
cargo run --bin arma3-wiki-parse -- mods                 # mod functions: fetch the mods, write dist/functions/<mod>
cargo run --bin arma3-wiki-parse -- mods CBA_fnc_addPerFrameHandler  # one function's output
cargo run --bin arma3-wiki-parse -- mods --unknown       # header types that are not understood (--skipped: files without a header)
```

Function pages (`BIS_fnc_*`) use the same template as command pages, so `check`,
`failures`, `parse`, fixtures and edits work for them as for commands; their
output goes to `dist/functions/arma3`.

Mod functions are read from shallow clones of the mods in `.cache/mods` (the
list is `MODS` in `bin-parse/src/mods.rs`). A function is
`<prefix>_<component>_fnc_<name>` for `addons/<component>/.../fnc_<name>.sqf`,
or the name its header gives (`Function: CBA_fnc_x`). Its arguments are
numbered in the header and named by the `params [...]` of the code; `public`
is the header's `Public: Yes/No` (CBA: `Function:` or `Internal Function:`).
The header parser is in `model/src/parser/function_header.rs`.

`run` also deletes `dist/` files for commands and functions that are no longer
in their wiki category (or are listed in `bin-parse/src/broken.txt`), for event
handlers that are no longer documented and for mod functions that are gone,
and lists them in the report. `bin-github` then commits each kind (commands,
events, functions) as one commit.
It refuses to delete more than 1 in 20 files at once.

Event handlers come from the pages listed in
`model/src/parser/event_handler.rs` (`PAGES`), which also maps each page section
to a namespace (`dist/events/<namespace>/<id>.yml`).

Before and after a parser change, parse the whole cache with `parse --offline --out DIR`
and `diff -r` the two directories: a page that still passes can still have
changed.

Regression fixtures live in `bin-parse/tests/fixtures` (`<page>.wiki` and the
expected `<page>.yml`; event handler pages in `events/`, with every handler of
the page in one snapshot). Add one with `arma3-wiki-parse fixture PAGE`; accept
intended output changes with `UPDATE_SNAPSHOTS=1 cargo test -p arma3-wiki-parse`.

### Stringtables

The game's localized strings come from the game files, so CI can't read them.
After a game update, run the tool against an Arma 3 install and commit the
result to the `dist` branch:

```sh
git worktree add ../wiki-dist dist        # a checkout of dist (once)
cd ../wiki-dist && git pull && cd -
cargo run --release -p arma3-wiki-stringtables -- "/path/to/steamapps/common/Arma 3" --out ../wiki-dist/stringtables
cd ../wiki-dist && git add stringtables && git commit -m "Update stringtables" && git push
```

It reads every `stringtable.xml` in every PBO of the install (skipping
`!Workshop` and `@mod` folders) and writes one file per PBO, replacing the
folder's contents. Encrypted creator DLC (`.ebo`) can't be read. The CI run
leaves `stringtables/` alone; the website and the Rust client
(`wiki.stringtables()`) pick it up from `dist`.

### Editing the wiki

When a page can't be parsed because it doesn't follow the usual format
([WIKI_STYLE.md](WIKI_STYLE.md)), fix the page rather than the parser. Edits are
queued in `edits/`, one YAML file per page, to be reviewed (and committed)
before anything is sent to the wiki:

```sh
cargo run --bin arma3-wiki-edit -- edit setDir           # writes a working copy, prints its path
cargo run --bin arma3-wiki-edit -- save setDir -s "why"  # queues the difference, shows the parse result
cargo run --bin arma3-wiki-edit -- replace 'old' 'new' -s "why" [--regex] [--pages ...]
cargo run --bin arma3-wiki-edit -- list
cargo run --bin arma3-wiki-edit -- check                 # diff and parse change of each queued edit
cargo run --bin arma3-wiki-parse -- failures --with-edits  # what is left once the queue is applied
cargo run --bin arma3-wiki-edit -- apply                 # review and submit, one page at a time
```

A queued edit is a list of `find`/`replace` changes; each `find` must match the
live page exactly once, so an edit still applies if other parts of the page
changed since it was written. This works for event handler pages too, and
`check` and `apply` then show which handlers each edit fixes or changes.
`apply` fetches each live page, shows the diff
and the parse change, and asks before submitting. Submitting needs a logged in
session in `.community_details.yaml` (git-ignored); check it with
`arma3-wiki-edit whoami`.
