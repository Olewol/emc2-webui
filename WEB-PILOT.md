# Web pilot fork (`feat/web-browser-target`)

This fork adds an optional browser host mode to Emc² without changing the
shipping GPUI desktop app or its per-launch desktop-token auth:

- The React renderer removed upstream in PRs #413/#414 is restored from
  `bae9585` (parent of #414) under `legacy/electron/src` + `shared/`, without
  restoring the Electron desktop shell or the Node mail service.
- The Rust mail service (`server-rs/`) gains a browser session gate
  (`server-rs/src/http/web_auth.rs`): `EMC2_WEB_PASSWORD` enables
  `/auth` login, `/auth/session`, `/auth/lock`, an HttpOnly
  `SameSite=Strict` cookie (SHA-256 kept server-side, idle 30 min / total
  8 h), scrypt verification and 5 failures/minute rate limiting. A valid
  session cookie is accepted by `desktop_session` middleware alongside the
  desktop token; loopback binding, Host/Origin allowlists and CSRF checks
  are kept.
- `EMC2_WEB_ALLOWED_ORIGINS` (comma-separated exact origins) extends the
  Origin and Host allowlists for one configured deployment origin.
- `npm run build:web` builds the frontend to `dist/` (served by
  `MAIL_STATIC_DIR`); `npm run dev:web` runs Vite on port 15173 proxying
  `/api` and `/auth` to `EMC2_API_ORIGIN` (default pilot backend below).

Fork layout: `main` is this fork's integrated default branch (the web host
mode is merged there); `feat/web-browser-target` is the development branch.
To publish, merge the development branch into `main`. To update from
upstream, merge `upstream/main` into `main`, build/test, then push:

```sh
git fetch upstream
git checkout main && git merge upstream/main   # resolve conflicts; expected areas: package.json, tsconfig.json, legacy/electron/vite.config.ts, server-rs auth files
git push origin main
git checkout feat/web-browser-target && git merge main
```

## Pilot ports

Backend pilot port **13245** and Vite dev port **15173** were verified free
with `ss -tln` on the pilot host (2026-12-14). Port 3001 (legacy browser
default) and 9120 (Hermes) were already in use there — do not reuse them.
Re-verify before every run:

```sh
ss -tln | grep -E ':(13245|15173) ' || echo "both free"
```

## Run the pilot

Requires Node 24.x (`.nvmrc` pins 24.22.1) and Rust 1.99.

```sh
npm install
npm run build:web
cargo build --locked -j 1 --manifest-path server-rs/Cargo.toml
mkdir -p .pilot/data
```

Create `.pilot/web.env` (mode 0600, gitignored via `.pilot/`) with a fresh
isolated profile — never reuse a desktop profile or commit these secrets:

```sh
SERVER_PORT=13245
EMC2_BIND_ADDR=127.0.0.1
APP_URL=http://127.0.0.1:13245
MAIL_DATA_DIR=$PWD/.pilot/data
MAIL_DATA_KEY=<32-byte base64>
MAIL_DESKTOP_TOKEN=<64 hex chars>
MAIL_STATIC_DIR=$PWD/dist
EMC2_WEB_PASSWORD=<passphrase, 16..=256 chars>
EMC2_WEB_ALLOWED_ORIGINS=http://127.0.0.1:13245
```

First run only: add `MAIL_DESKTOP_SIDECAR=1` so a fresh
`mail.sqlite` is created, then remove the line for normal runs (sidecar
mode reads parent stdin, which stops background launches).

```sh
set -a; . ./.pilot/web.env; set +a
./server-rs/target/debug/emc2-mail-service   # http://127.0.0.1:13245/auth
```

## Pilot limits (deliberate)

- Bind address is configurable via `EMC2_BIND_ADDR` (default loopback,
  upstream design). The pilot host runs `0.0.0.0` on operator instruction
  for tailnet access, with the tailnet origins allowlisted exact in
  `EMC2_WEB_ALLOWED_ORIGINS`; note `0.0.0.0` also listens on LAN
  interfaces. No Tailscale Serve, Funnel, reverse-proxy or Authelia
  exposure yet; per-user gateway placement is a later prototype decision. Password login is allowed from the exact
  configured origins — unlike legacy, which restricted recovery login to
  localhost; do not add origins without the gateway controls described in
  the research notes (`/home/ole/reports/EMC2 Electron til webapp.md` on
  the pilot host).
- No passkeys/phone pairing, no OAuth round-trip tested (redirect URIs are
  built per `APP_URL` origin), no real accounts — synthetic/isolated
  profiles only.
- Frontend `*.test.*` and fixture files are excluded from the build
  `tsconfig.json` because they import the deleted Node server; they were
  not run in this pilot.
- Framework-generated 405 pages for wrong-method calls bypass the
  middleware JSON conversion (router-level responses); the frontend
  `api()` helper parses bodies safely and surfaces a readable
  `Request failed (405)` error instead of a JSON SyntaxError.
- Code-quality tooling (added 2026-12-14): Alibaba Open Code Review CLI
  (`ocr` v1.14.12, delegation mode — host agent reviews per OCR rules;
  delegate skill installed at user level in `~/.config/opencode/skills/`),
  Fallow 3.58 (`fallow`/`fallow-review` skills user-level; repo config
  `.fallowrc.jsonc`, devDependency + `npm run lint:fallow`), OxLint 1.97
  (devDependency + `npm run lint:oxlint`), and the rustup `clippy`
  component. Baselines on the restored legacy frontend (warn-level, not
  regressions): fallow dead-code 147 issues (92 unused exports, 48 types,
  3 class members, 1 duplicate export pair, 2 import cycles, 1 unused
  component prop — largely shared exports only the deleted Node server
  and tests consumed); oxlint production files clean after documented
  overrides for intentional patterns (11 warnings remain in test files);
  clippy 21 warnings, all in upstream files (0 in fork-authored files). Not installed on the pilot
  host (checked): semgrep, gitleaks, zizmor, actionlint, shellcheck,
  cargo-audit. Native OCR mode (own LLM provider) was not configured;
  delegation mode was used.
- Verification on the pilot host (Fleet bounded wrapper unavailable there:
  `FLEET_BIN` unset, no `fleet` binary found): `cargo check` and
  `cargo build -j 1`, `cargo test --locked -j 1 --manifest-path
  server-rs/Cargo.toml` (69 passed), `cargo check` of
  `desktop/gpui-prototype` (passes), `npm test` (111 passed),
  `npm run build:web`, plus an 11-step curl sequence against the running
  service (unauthenticated 403, wrong password 401, login 303 + cookie,
  session true, CSRF issued, bootstrap 200, write without CSRF 403, lock
  invalidates session). Re-run through Fleet bounded verification where
  available before proposing upstream changes.
