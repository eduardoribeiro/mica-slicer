# Website and update channel (vellumslice.app)

Tracked in Windshift as VE-19 (story) with VE-94 to VE-99.

## How it is built

- The website is the `site/` folder of this repository. `.github/workflows/pages.yml` deploys it to
  GitHub Pages on every push to `main` that touches `site/`.
- `site/CNAME` holds `vellumslice.app`. `site/.nojekyll` turns Jekyll off, so files are served as they are.
- The update manifest is **not** a file of this repository: the Release workflow signs the packages and attaches
  `latest.json` to the GitHub release (VE-97), and the Website workflow copies it from the newest release into
  `/updates/alpha/` on every deploy. The app reads `https://vellumslice.app/updates/alpha/latest.json` (VE-96).
  Packages stay on GitHub Releases.
- Until a manifest exists the URL answers 404, which the app treats as "no update".

## One-time setup (repository owner)

1. Repository **Settings > Pages**: Source **GitHub Actions**. Custom domain `vellumslice.app`.
2. DNS at the domain's registrar (confirm against GitHub's current Pages docs):
   - apex `vellumslice.app`: A records `185.199.108.153`, `185.199.109.153`, `185.199.110.153`,
     `185.199.111.153` (AAAA records are in the same docs);
   - `www`: CNAME to `eduardoribeiro.github.io`.
3. When the certificate is issued, turn on **Enforce HTTPS** (the `.app` domains require HTTPS).
4. Run the **Website** workflow once from the Actions tab, or merge any change under `site/`.

## Signing decisions

- **Update packages:** two minisign (Ed25519) keys made by the owner (VE-94): the main key signs in CI (VE-97), the
  backup stays offline. Only the public halves are in the repository.
- **macOS:** no paid Apple program. Builds are ad-hoc signed and not notarized, so the first launch
  needs Open Anyway in System Settings (VE-98). Revisit if it costs too many users.
- **Windows:** apply to SignPath Foundation (free for open source) once there are public releases (VE-99).
