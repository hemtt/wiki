# bin-website

Turns `dist/` (commands, event handlers, functions, `report.json`) into the
JSON the website loads, in `dist-website/assets/data/`:

| File | What |
| --- | --- |
| `index.json` | every entry (kind, name, route id, file, package or namespace, groups, plain-text summary, earliest version, flags) plus counts, packages and namespaces |
| `c/<slug>.json` | a command, with the event handler namespaces it adds and what mentions it |
| `f/<package>/<slug>.json` | a function, with what mentions it |
| `e/<namespace>/<slug>.json` | an event handler, with the commands that add it |
| `status.json` | the parse report, summarized |

File names are slugs (`[A-Za-z0-9_-]`, other bytes as `~XX`), so command keys
like `a_%3D%3D_b` are safe to fetch.

```sh
cargo run -p arma3-wiki-website   # reads dist/, writes dist-website/assets/data/
# overrides: WEBSITE_DIST (input) and WEBSITE_OUT (output)
```

CI (`deploy-website.yml`, and after each parser run) builds the Angular app
into `dist-website/` first, then runs this.
