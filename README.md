# Zerpto relay

| Folder | What |
| --- | --- |
| [`service/`](service) | The Rust service (Loco), service name `relay`: the gate to external parties (email, SMS, push, webhooks, third-party data). HTTP `4003`, gRPC `5003`. See its [README](service/README.md) |
| [`federation/`](federation) | Its federated frontend (port `3003`): a placeholder page that `web.app` cannot load yet. It serves the extension's `manifest.yaml`. See its [README](federation/README.md) |

One git repository covers both. The CI workflows in `.github/` run inside `service/`.

## Docker

One image holds the backend and the frontend. Build it from the root of this repository:

```sh
docker build --secret id=GIT_AUTH_TOKEN -t zerpto/relay:dev .                                   # fast
docker build --secret id=GIT_AUTH_TOKEN --build-arg PRODUCTION=true -t zerpto/relay:<version> .  # release
```

It starts from two shared base images (see `infra.container` in the monorepo):
`ghcr.io/zerpto/baseimg-builder:0.1.0` for the build stages and `ghcr.io/zerpto/baseimg-runtime:0.1.0` for the final
image. If the packages are private, run `docker login ghcr.io` first. Downloads and compiled Rust dependencies are kept in
BuildKit caches shared with the other services on the same builder.

| Build argument | Default | |
| --- | --- | --- |
| `PRODUCTION` | `false` | `true`: fully optimised binary (fat LTO, size), slower to compile. Leave it off for development and testing |
| `BUILDER_IMAGE`, `RUNTIME_IMAGE` | the `ghcr.io/zerpto/baseimg-*` images above | The base images, for example local `:dev` builds of `infra.container` |
| `BUILD_SHA` | | Commit id, compiled into the app's version and the Sentry release |
| `HTTP_PORT`, `GRPC_PORT`, `FRONTEND_PORT` | `4003`, `5003`, `3003` | The image's default ports |

The ports can also be changed without a rebuild, when the container starts: set `PORT`, `GRPC_PORT` or `FRONTEND_PORT`.
The [Dockerfile](Dockerfile) and [docker/](docker) are the same in every service except the values under "The service"
at the top of the Dockerfile (`SERVICE` and the three ports).

Cargo downloads `srv-core` and `contract-proto` at the tags in `service/Cargo.toml`, and pnpm downloads `web-ui`
within the range in `federation/package.json`. For private repositories, pass `--secret id=GIT_AUTH_TOKEN`. The build
uses `--locked` and `--frozen-lockfile`, so commit `service/Cargo.lock` and `federation/pnpm-lock.yaml` up to date. It serves
HTTP on 4003, gRPC on 5003 and the frontend on 3003. Settings come from environment variables; those without a default
are in [service/config/production.yaml](service/config/production.yaml).

Publishing a GitHub release with a version tag (`v1.2.3`) builds the optimised image (`PRODUCTION=true`) for `linux/amd64`
and pushes it as `ghcr.io/<owner>/relay`, tagged `1.2.3`, `1.2` and `latest`
([release-build.yaml](.github/workflows/release-build.yaml)). It needs the repository secret `REPO_READ_TOKEN` (a token
that can read `srv-core`, `contract-proto`, `web-ui` and `web-sdk`), read access to the packages `baseimg-builder` and
`baseimg-runtime` (published by `infra.container`), and optionally the repository variable `BASE_IMAGE_TAG` to pin the
base images (default `0.1.0`). A push to `main` that changes a lockfile or the Dockerfile runs the same build without
publishing, to warm the caches releases start from.
