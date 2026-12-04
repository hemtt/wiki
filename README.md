# Arma 3 Wiki

A project to store data about Arma 3 commands in a useable format.

The [dist](https://github.com/hemtt/wiki/tree/dist) branch contains all the parsed files.

Versions 0.4.x and below used the [dist](https://github.com/hemtt/wiki/tree/dist) branch.

## Clients

[Rust](https://github.com/hemtt/wiki/tree/main/clients/rust)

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
cargo run --bin arma3-wiki-parse                  # what CI runs: sync, parse all, write dist/ and the report
cargo run --bin arma3-wiki-parse -- sync          # update the cache
cargo run --bin arma3-wiki-parse -- check setDir  # status, problems, and the change against dist/
cargo run --bin arma3-wiki-parse -- failures      # failing pages grouped by problem (--partial, --verbose, --names)
cargo run --bin arma3-wiki-parse -- failures --loose   # pages that pass but have vague types
cargo run --bin arma3-wiki-parse -- parse --out /tmp/a # write every result elsewhere, to diff a parser change
```

Before and after a parser change, parse the whole cache with `parse --offline --out DIR`
and `diff -r` the two directories: a page that still passes can still have
changed.

Regression fixtures live in `bin-parse/tests/fixtures` (`<page>.wiki` and the
expected `<page>.yml`). Add one with `arma3-wiki-parse fixture PAGE`; accept
intended output changes with `UPDATE_SNAPSHOTS=1 cargo test -p arma3-wiki-parse`.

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
changed since it was written. `apply` fetches each live page, shows the diff
and the parse change, and asks before submitting. Submitting needs a logged in
session in `.community_details.yaml` (git-ignored); check it with
`arma3-wiki-edit whoami`.
