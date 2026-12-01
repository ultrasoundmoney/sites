# sites

Plain static sites for Ultra Sound, generated from the markdown docs repos.
The docs repos stay as they are and keep working on GitHub.

| Host                            | Serves                         | Worker              |
| ------------------------------- | ------------------------------ | ------------------- |
| `index.ultrasound.money`        | cover page                     | `sites-index`       |
| `builder.ultrasound.money/docs` | `builder-docs`                 | `sites-builder`     |
| `relay.ultrasound.money/docs`   | `relay-docs`, via relay ingress | `sites-relay-docs` |

## Build

```sh
git clone --recursive <this repo>
./build.sh            # → dist/index, dist/builder, dist/relay
```

Needs a Rust toolchain. `build.sh` compiles `gen` and runs it once per site.
To preview, serve a folder, e.g. `python3 -m http.server -d dist/relay` and open
`/docs/`.

To build against the latest docs instead of the pinned submodule commits:

```sh
git submodule update --init --remote
```

## Layout

```text
content/relay/     submodule → relay-docs, branch main
content/builder/   submodule → builder-docs, branch main
index/cover.html   cover page (also the 404 for every site)
theme/             page.html, site.css, fonts/
gen/               the generator (Rust)
deploy/            one wrangler config per Worker, _headers, builder _redirects
scripts/           fetch-fonts.sh
```

## How `gen` reads the docs

- Every `.md` is a page. `x/README.md` is the folder's page at `/docs/x/`,
  `x/foo.md` is `/docs/x/foo/`. A folder with no README gets a plain listing.
- Title is the first `# heading`. Heading ids follow GitHub's rules, so shared
  `#anchors` keep working.
- Relative links to `.md` files and folders become page URLs. Links to other
  files (e.g. `block_stream.proto`) copy the file. A broken relative link or
  `#anchor` fails the build.
- The tree follows the folders. A folder's children are ordered as its README
  links to them, then alphabetically.
- CommonMark plus GFM tables, task lists, strikethrough, footnotes and bare-URL
  autolinks. Raw HTML passes through. No syntax highlighting.

## Deploy

`.github/workflows/deploy.yml` builds on every push and PR, and deploys from
`main`. It also runs on `repository_dispatch` (`docs-updated`), which each docs
repo sends on push using `deploy/docs-repo-dispatch.yml`.

Secrets in this repo: `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`.
Secret in each docs repo: `SITES_DISPATCH_TOKEN`.

### Relay docs

`relay.ultrasound.money` is DNS-only and geo-routed for mev-boost, so it can't
be proxied. Each regional relay ingress gets one plain prefix rule: `/docs` and
`/docs/*` go to the `sites-relay-docs` origin (Host header set to the origin
hostname, small rate limit). Everything else goes to the relay as today. Relay
API paths live under `/eth/v1/` and `/relay/v1/`, so `/docs` doesn't collide.

## Not done yet

- Repo name and GitHub home (org rename pending); the dispatch template assumes
  `ultrasoundmoney/sites`.
- Relay origin hostname (`relay-docs-origin.ultrasound.money` is a placeholder)
  and the ingress rule in `relay-infra`.
- Cloudflare secrets and the docs-repo dispatch workflows.
- Performance work (prerender, preloads, hashed assets): see the handoff brief's
  Later section.
