# Zerpto relay

| Folder | What |
| --- | --- |
| [`service/`](service) | The Rust service (Loco), service name `relay`: the gate to external parties (email, SMS, push, webhooks, third-party data). HTTP `4003`, gRPC `5003`. See its [README](service/README.md) |
| [`federation/`](federation) | Its federated frontend (port `3003`): a placeholder page that `web.app` cannot load yet. It serves the extension's `manifest.yaml`. See its [README](federation/README.md) |

One git repository covers both. The CI workflows in `.github/` run inside `service/`.

## Docker

One image holds the backend and the frontend. Build it from the root of this repository:

```sh
docker build -t zerpto/relay .
```

Cargo downloads `srv-core` and `contract-proto` at the tags in `service/Cargo.toml`, and pnpm downloads `web-ui`
within the range in `federation/package.json`. For private repositories, pass `--secret id=GIT_AUTH_TOKEN`. The build
uses `--locked` and `--frozen-lockfile`, so commit `service/Cargo.lock` and `federation/pnpm-lock.yaml` up to date. It serves
HTTP on 4003, gRPC on 5003 and the frontend on 3003. Settings come from environment variables; those without a default
are in [service/config/production.yaml](service/config/production.yaml).
