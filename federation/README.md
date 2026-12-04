# Relay frontend

The pluggable frontend of the relay service: a first-party extension for the web app
(`web.app`) to load at run time. The theme and components come from [`@zerpto/ui`](../../web.ui).
The backend is in [`../service`](../service).

It is a skeleton: one placeholder page at `/relay`, in English and Bahasa Indonesia. It
has no message or webhook screens, calls no API and adds no menu entry. The manifest declares the
`zerpto.relay.files.upload` permission.

**`web.app` cannot load it yet.** See [How the web app finds it](#how-the-web-app-finds-it).

One **Next.js 16** app serves everything on **one port, 3003**:

| URL                                         | What                                                |
| ------------------------------------------- | --------------------------------------------------- |
| <http://localhost:3003/>                    | Index page listing these URLs                       |
| <http://localhost:3003/manifest.yaml>       | The extension's manifest                            |
| <http://localhost:3003/mf/mf-manifest.json> | Module Federation manifest, the manifest's `remote` |
| `http://localhost:3003/mf/static/...`       | Remote entry, chunks and stylesheets                |

Next.js cannot expose Module Federation modules itself, so the federated UI in `remote/` is built
by **Rsbuild** (Module Federation 2.0) into `public/mf/`, which Next.js serves as static files. That
output is generated and gitignored.

The contract between host and extension (props, shared libraries, CSS scoping) is defined in
`web.ui`: read [its README](../../web.ui/README.md) and `src/extension.ts`. It is not repeated here.

## Set up and run

Needs Node 22.12 or later and pnpm. `@zerpto/ui` is downloaded from GitHub by `pnpm install`, within
the range in `package.json`.

```bash
pnpm install
pnpm dev                      # for web.app, http://localhost:3003
pnpm dev:standalone           # alone, with a mock host, same address
pnpm build && pnpm start      # production
```

| Command                                       | What                                                               |
| --------------------------------------------- | ------------------------------------------------------------------ |
| `pnpm dev`                                    | Builds the remote, rebuilds it on change, and runs `next dev`      |
| `pnpm build`                                  | `public/mf/` (Rsbuild), then `next build`                          |
| `pnpm start`                                  | `next start` on what `pnpm build` made                             |
| `pnpm dev:standalone`                         | Rsbuild dev server with the mock host                              |
| `pnpm build:standalone`, `preview:standalone` | The mock host as a static site in `dist-standalone/`, and serve it |
| `pnpm typecheck`, `pnpm format:check`         | Checks                                                             |

- The remote is **always a production build**, so a `next dev` and a production web app can both
  load it. There is no hot reload inside the web app: after a change under `remote/`, reload the
  page. Use the standalone run for hot reload.
- The servers use the same port, so run one at a time. `pnpm dev` and `pnpm build` also write the
  same folders; run `pnpm build` again before `pnpm start`.
- Rsbuild prints a Module Federation warning that CORS options are not set. With `pnpm dev`, CORS
  is set in `proxy.ts`, not by an Rsbuild server.

### Standalone mock host

`remote/standalone/` stands in for the web app, with switches for language and dark mode. It passes
no permissions, and its platform API answers `404` to everything (`mock-api.ts`). It runs on
Rsbuild alone, without Next.js. It is never part of the build for the host, and `dist-standalone/`
must never be deployed for the web app.

## Settings

The port is `port` in [`extension.json`](extension.json). Override it with the `PORT` environment
variable (`PORT=3114 pnpm dev`), not in `.env`. The rest is in [`.env.example`](.env.example),
read when the server starts (no rebuild needed):

| Variable        | Default                   | What                                                           |
| --------------- | ------------------------- | -------------------------------------------------------------- |
| `EXTENSION_URL` | `http://localhost:<port>` | Public address of this app; builds the URLs in `manifest.yaml` |
| `WEB_APP_URL`   | `http://localhost:3000`   | The one origin allowed (CORS) to load the remote               |

## How the web app finds it

`relay` is a **core extension** (`CORE_KEYS` in
`srv.iam/service/src/extensions/manifest_check.rs`), installed with the platform. It cannot be
registered through `POST /v1/iam/extensions`. IAM fetches the `manifest.yaml` served here from its
`RELAY_MANIFEST_URL` (default `http://localhost:3003/manifest.yaml` in development) when it
starts, retrying until this app answers. Restart IAM after a change to the manifest.

### Follow-up (not built)

**The web app gets a way to the page.** `web.app` loads an extension for a path only when a menu or
settings menu entry of its manifest owns that path (`web.app/src/lib/extension-routes.ts`). Without
an entry, `/relay` stays "not found". Either the manifest gets a menu entry (which needs a
permission key), or `web.app` gets a dedicated gate, as it has for IAM
(`components/extensions/iam-settings-gate.tsx`). Neither is decided.

## Layout

```
extension.json              key, route, port
manifest.yaml               manifest template (${key}, ${remote} ...)
app/manifest.yaml/          fills and serves it
app/page.tsx                index page
proxy.ts                    CORS for /manifest.yaml and /mf/*
lib/config.ts               public URL and web app origin
rsbuild.config.ts           builds remote/ into public/mf/, or the standalone mock host
scripts/run.mjs             runs the processes of pnpm dev and pnpm start
remote/Routes.tsx           the exposed module: page switch
remote/router.ts            app paths and path matching
remote/messages.ts          every text, en and id
remote/pages/               one file per page
remote/hosted.ts            entry of the build for the host
remote/standalone/          mock host (never part of the hosted build)
```

## Writing pages

- `Routes` receives the whole pathname in `path`. Add a page in `router.ts` and `Routes.tsx`.
- Navigate with the `Link` and `navigate` props, never `window.location`.
- Do not add a `UiProvider` or `ExtensionScope` outside `remote/standalone/`: the host provides both.
- Call the platform API with the `apiFetch` prop only. Do not set `Authorization`. Show failures
  with `QueryError`. A new endpoint also needs a canned answer in `remote/standalone/mock-api.ts`.
- Permissions only hide controls; the service enforces access.
- Every text goes in `messages.ts` in both languages.
- The host's React and `@zerpto/ui` are used at run time, whatever versions are installed here.
- A portal you render yourself needs `useExtensionScope()`; see the `web.ui` README for this and the
  other CSS rules.

## Deploy

Run `pnpm build`, then `pnpm start` with `EXTENSION_URL=https://<public address>` and
`WEB_APP_URL=<web app origin>`. Don't let a proxy or CDN cache `mf-manifest.json` and
`manifest.yaml` for long; the files under `mf/static/` carry content hashes.
