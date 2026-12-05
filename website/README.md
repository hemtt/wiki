# HEMTT Wiki website

The site at [wiki.hemtt.dev](https://wiki.hemtt.dev): every command, function
(base game and mods) and event handler from the `dist` branch, with search,
typed syntax, examples and links between them. Angular, Tailwind, static
(GitHub Pages, hash routing).

## Local development

The site reads its data from `src/assets/data`, which `bin-website` writes
(git-ignored):

```sh
# from the repository root: data from a checkout of the dist branch
git worktree add /tmp/wiki-dist dist   # or any directory with the dist files
WEBSITE_DIST=/tmp/wiki-dist WEBSITE_OUT=website/src/assets/data cargo run -p arma3-wiki-website

cd website
npm ci
npm start            # http://localhost:4200
npm run build:prod   # ../dist-website
```

## Layout

- `src/app/services/data.service.ts`: loads `index.json` (every entry, for
  search and lists) and the detail files on demand; resolves names to pages
- `src/app/pages/`: home, browse (one list for each kind, filters in the URL),
  command, function, event handler, config reference (with a checker), parser
  status
- `src/app/util/config.ts`: the config checker: a small config parser and the
  same type rules as `ConfigType::accepts` in the model crate
- `src/app/shared/`: syntax, parameter lists, examples, SQF code blocks (with
  links to commands and functions), badges
- `src/app/components/wiki-text/`: renders wikitext (via `wikiparser-node`):
  `wiki-tree.ts` turns the parser's flat output into a tree, including the
  common templates (`Feature`, `GVI`, `Link`, `hl`, `Controls`, ...)
- `src/bindings/`: TypeScript types of the Rust model (`model/bindings/`,
  written by `cargo test -p arma3-wiki-model`)
