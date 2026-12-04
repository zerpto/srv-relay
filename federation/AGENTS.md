# Agent guide: relay frontend

The federated web frontend of the relay service, loaded by `web.app`. Today it is a
skeleton with one placeholder page. Read [README.md](README.md) (commands, layout, relation to
IAM) and [`web.ui/README.md`](../../web.ui/README.md) (the host and extension contract) first.

## Rules

- Stack: Next.js 16 (App Router) serves the remote's files on one port; Rsbuild
  with Module Federation 2.0 builds the UI in `remote/` into `public/mf/`. React, TypeScript,
  Tailwind CSS, Headless UI, Heroicons and `@zerpto/ui`.
- This Next.js version differs from what you may remember: read the matching guide in
  `node_modules/next/dist/docs/` before writing Next.js code.
- pnpm only: no `npm`, `npx` or `yarn`, no `package-lock.json` or `yarn.lock`.
- Screens cover this service's data only (messages, webhooks and files). Anything else is undecided: ask
  first. Shared components belong in `web.ui`, never copied here.
- `public/mf/` and `dist-standalone/` are generated. Never edit or commit them.
- Don't add `pages/`, `src/pages/` or `src/app/` directories at the project root (Next.js would
  treat them as routes). Federated code goes in `remote/`, server code in `app/`, `lib/` and
  `proxy.ts`.
- Contract: `web.ui/src/extension.ts` and `federation.js` are the source of truth. Never redefine
  their types or the shared list here, and never fix `web.ui` from this project; report it.
- `key`, `route` and `port` live in `extension.json` only. Do not hard-code them elsewhere.
- `relay` is a core extension key: it is never registered in IAM. `../manifest.yaml` (served by the backend) is its only copy, which IAM fetches at startup. Do not change IAM from this repository; report it.
- The manifest declares the `zerpto.relay.*` permissions the service checks and no events or menu entry.
  A new `zerpto.relay.*` permission goes there, never in Rust or in IAM; adding events or a menu entry is
  a decision to ask about. Permission keys are `relay.{resource}.{action}`, menu keys
  `relay.{name}`. The manifest must pass
  `srv.iam/service/src/extensions/manifest_check.rs`; menu icons must exist in
  `web.app/src/components/app/menu-icons.ts`.
- Hosted code adds no provider and no global CSS. Anything standalone stays in
  `remote/standalone/`.
- Call the platform API with the host's `apiFetch` only. Never set `Authorization`. A new call also
  updates the `Service dependencies` section of `../service/README.md`.
- All UI text of the extension in English and Bahasa Indonesia (`remote/messages.ts`).
- Money and quantity are decimal strings, never floats.
- Never read or print `.env`; document variables in `.env.example`. Nothing secret belongs in the
  federated UI.
- Never run remote git operations. Local commits only when asked.

## Checks

`pnpm typecheck`, `pnpm format:check`, `pnpm build` and `pnpm build:standalone`. For UI changes,
look at it with `pnpm dev:standalone`.
