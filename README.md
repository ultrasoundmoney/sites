# sites

Plain static sites for Ultra Sound, generated from markdown. The relay and
builder docs come from their own repos, which stay as they are and keep
working on GitHub. The OFA docs live here, in `content/ofa/`.

| Host                            | Serves         | Worker               |
| ------------------------------- | -------------- | -------------------- |
| `index.ultrasound.money`        | cover page     | `sites-index`        |
| `relay-docs.ultrasound.money`   | `relay-docs`   | `sites-relay-docs`   |
| `builder-docs.ultrasound.money` | `builder-docs` | `sites-builder-docs` |
| `ofa-docs.ultrasound.money`     | `content/ofa`  | `sites-ofa-docs`     |

Docs live on their own hostnames, apart from the products. All four are
proxied Cloudflare hostnames on assets-only Workers, so nothing touches the
relay, builder or OFA backends.

## Build

```sh
git clone --recursive <this repo>
./build.sh            # → dist/index, dist/builder, dist/relay, dist/ofa
```

Needs a Rust toolchain. `build.sh` compiles `gen` and runs it once per site.
To preview, serve a folder, e.g. `python3 -m http.server -d dist/relay`.

To build against the latest docs instead of the pinned submodule commits:

```sh
git submodule update --init --remote
```

## Layout

```text
content/relay/     submodule → relay-docs, branch main
content/builder/   submodule → builder-docs, branch main
content/ofa/       OFA docs, plain files in this repo
index/cover.html   cover page (also the 404 for every site)
theme/             page.html, site.css, wave.svg, wave.js, favicon.png, fonts/
gen/               the generator (Rust)
deploy/            one wrangler config per Worker, _headers
scripts/           fetch-fonts.sh
```

## Header wave

Each tab picks Strands or Weave once. Session storage keeps the choice and
start time through navigation and reloads. When crossing from the index to a
docs origin, a temporary URL fragment carries the same state and is removed
on arrival. No shared cookie is needed. The canvas settles after 18 seconds,
then responds only to pointer movement or resizing. Reduced motion disables
both animation and pointer displacement. Without JavaScript the SVG remains.

## How `gen` reads the docs

- Every `.md` is a page. `x/README.md` is the folder's page at `/x/`,
  `x/foo.md` is `/x/foo/`. A folder with no README gets a plain listing.
- Title is the first `# heading`. Heading ids follow GitHub's rules, so shared
  `#anchors` keep working.
- Relative links to `.md` files and folders become page URLs. Links to other
  files (e.g. `block_stream.proto`) copy the file. A broken relative link or
  `#anchor` fails the build.
- The tree follows the folders and shows page titles. A folder's children are
  ordered as its README links to them, then alphabetically.
- CommonMark plus GFM tables, task lists, strikethrough, footnotes and bare-URL
  autolinks. Raw HTML passes through. No syntax highlighting.

## Deploy

`.github/workflows/deploy.yml` builds on every push and PR, and deploys from
`main`. It also runs on `repository_dispatch` (`docs-updated`), which each docs
repo sends on push using `deploy/docs-repo-dispatch.yml`.

Secrets in this repo: `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`.
Secret in each docs repo: `SITES_DISPATCH_TOKEN`.

### Where things live

Account details, token names and where their copies are kept are in the
internal handoff brief, not here.

- **Cloudflare:** the Workers live in the same Cloudflare account as the
  `ultrasound.money` zone. `CLOUDFLARE_API_TOKEN` is an account API token made
  from the "Edit Cloudflare Workers" template.
- **Dispatch token:** `SITES_DISPATCH_TOKEN` is a fine-grained GitHub token
  with Contents read/write on this repo only. It expires 2027-12-09 (the org's
  maximum); after that, docs pushes stop deploying. Rotate it and reset the
  secret in both docs repos.
- **Wrangler:** pinned with `wranglerVersion` in `deploy.yml`. The version
  `wrangler-action@v3` installs by default is too old to apply `_headers`.
- **Zone redirect rules** (Rules → Redirect Rules on `ultrasound.money`):
  `docs.ultrasound.money` → `index.ultrasound.money` and
  `builder.ultrasound.money` → `builder-docs.ultrasound.money`, both 302 so
  either host can take a real site later. The old 308 rules that sent
  `relay-docs.` and `builder-docs.` to GitHub are deleted, but browsers that
  followed them may keep a cached redirect until their cache is cleared.

### Old relay docs links

`relay.ultrasound.money` is DNS-only and geo-routed for mev-boost, so the docs
don't live there. If old `relay.ultrasound.money/docs` links matter, each
regional relay ingress can get one fixed redirect to
`https://relay-docs.ultrasound.money/`. It never changes after that.

## Not done yet

- If the org is renamed, update the repo path in `deploy/docs-repo-dispatch.yml`.
- Optional `/docs` redirect on the relay ingresses (see above).
  `relay.ultrasound.money/docs` returns 404 today.
- Wrangler bumps are manual. To automate, move Wrangler into a small
  `package.json` that Dependabot watches.
- Performance work (prerender, hashed assets, critical CSS): see the handoff
  brief's Later section. Font preloads are done.
