# Websites

Two independent websites live here, each with its own design, assets and
docs book:

| Folder | Website | Docs (mdBook) |
| --- | --- | --- |
| `sites/spinor/` | https://pi-foundry.github.io/spinor/ | https://pi-foundry.github.io/spinor/docs/ |
| `sites/spine/` | https://pi-foundry.github.io/spine/ | https://pi-foundry.github.io/spine/docs/ |

Each site is a plain HTML page (`index.html`), a `style.css`, an `assets/`
folder with its own logos, a `site.env` with its base path, and a `docs/`
mdBook with its own smaller logo copies. The docs books include the agent
skills in `.agents/skills/` and `docs/DESIGN.md`, so one text serves both.

## Build

```sh
asdf plugin add mdbook          # once
asdf install
sh sites/build.sh _site         # _site/spinor/, _site/spine/
python3 -m http.server -d _site 8000
# open http://localhost:8000/spinor/ and http://localhost:8000/spine/
```

The base paths come from each `site.env`. To build for another place,
override them: `SPINOR_BASE=/ SPINE_BASE=/ sh sites/build.sh out`. In the
pages, `{{base}}` is the site's own base path, and `{{spinor}}` and
`{{spine}}` are the two sites, for links between them.

## Publishing setup

GitHub serves a repository's own Pages site at
`https://pi-foundry.github.io/<repository>/`, so this repository could
only serve `/spinor/`. One deployment that covers both `/spinor/` and
`/spine/` has to come from the organization site, the repository named
`pi-foundry.github.io`. The workflow `.github/workflows/pages.yml` builds
both sites here and pushes the combined tree into that repository, which
publishes it.

Steps, done once by an owner of the organization:

1. Create the public repository `pi-foundry/pi-foundry.github.io` with a
   README, so it has a `main` branch.
2. Make a key pair for deploying:
   `ssh-keygen -t ed25519 -N "" -C "spinor pages deploy" -f pages_deploy_key`
3. In `pi-foundry.github.io`: Settings > Deploy keys > Add deploy key.
   Paste `pages_deploy_key.pub` and tick "Allow write access".
4. In `spinor`: Settings > Secrets and variables > Actions > New repository
   secret, named `PAGES_DEPLOY_KEY`, with the contents of
   `pages_deploy_key` (the private key). Then delete both key files.
5. In `pi-foundry.github.io`: Settings > Pages > Build and deployment >
   Source: "Deploy from a branch", branch `main`, folder `/ (root)`.
6. Run the "Websites" workflow in `spinor` (Actions > Websites > Run
   workflow), or push a change under `sites/` to `wip`.

Keep GitHub Pages turned off in the `spinor` repository, and do not turn
it on in a future repository named `spine`: a repository's own Pages site
takes over the matching path of the organization site. The organization
homepage (`https://pi-foundry.github.io/`) can be added later as an
`index.html` at the root of `pi-foundry.github.io`; the workflow only
replaces the `spinor/` and `spine/` folders.

Until the secret exists, the workflow builds both sites, keeps them as a
downloadable artifact, and fails at the publish step with a message that
names the missing secret.
