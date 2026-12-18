# Zerpto relay

| Folder | What |
| --- | --- |
| [`service/`](service) | The Rust service (Loco), service name `relay`: the gate to external parties (email, SMS, push, webhooks, third-party data). HTTP `4003`, gRPC `5003`. See its [README](service/README.md) |
| [`federation/`](federation) | Its federated frontend (port `3003`): a placeholder page that `web.app` cannot load yet. The backend serves the extension's `manifest.yaml`, kept at the root of this repository. See its [README](federation/README.md) |

One git repository covers both. The CI workflows in `.github/` run inside `service/`.

## Docker

One image holds the backend and the frontend. It starts from two shared base images (see `infra.container` in the
monorepo): `ghcr.io/zerpto/baseimg-builder` for the build stages (toolchains, build settings and shared caches) and
`ghcr.io/zerpto/baseimg-runtime` for the final image (runtime packages, Node, the `node` user). The Dockerfile pulls
version `0.1.1` of both from the registry. Build with the [Makefile](Makefile) from the root of this repository:

```sh
make build-dev     # fast build (no LTO) for development and testing: zerpto/relay:dev
make build-prod    # release build (fat LTO, size): zerpto/relay:<version> (scripts/version.py)
make help          # the targets and variables
```

The manifests decide where the shared code comes from; there are no build flags for it:

| | `service/Cargo.toml` (`zerpto-proto`) | `federation/package.json` (`@zerpto/ui`) |
| --- | --- | --- |
| Local development | `path = "../../contract.proto/crate"` | `"link:../../web.ui"` |
| Release / production | `git = ".../contract-proto", tag = "vX.Y.Z"` | `"git+https://github.com/zerpto/web-ui.git#semver:~0.1.0"` |

- `make build-dev` passes the checkouts as the named build contexts `contract.proto` and `web.ui` (`CONTRACT_PROTO_DIR`,
  `WEB_UI_DIR`; defaults `../contract.proto`, `../web.ui`), without LTO. With git manifests it works too (the contexts
  are unused).
- `make build-prod` passes no context and builds with LTO, tagged with the repository version (`scripts/version.py`,
  override with `IMAGE_TAG`). It stops with a message if a manifest still has the path or the link. The git tags must
  exist on GitHub and carry what the service uses (`zerpto-core` `v0.2.0` for the message log, the `relay` feature of
  `zerpto-proto`). The release workflow does the same, so **the manifests checked
  in for a release must be the git ones**.
- The image builds with `--locked` and `--frozen-lockfile`, so after flipping a manifest, refresh the lockfiles:
  `cargo update -p zerpto-proto` in `service/` and `pnpm install` in `federation/` (the link and the git dependency each
  have their own lockfile entry). Commit both lockfiles with the manifests.

To switch: (1) edit the `zerpto-proto` line in `service/Cargo.toml` (the other form is the commented line there) and the
`@zerpto/ui` line in `federation/package.json`; (2) refresh the lockfiles as above; (3) `make build-dev` or
`make build-prod`.

The packages are private, so log in to the registry once (`docker login ghcr.io` with a token that can read packages).
To build on local bases instead, build them from `infra.container` (`docker buildx bake`, tagged `:dev`) and pass
`--build-arg BUILDER_IMAGE=zerpto/baseimg-builder:dev --build-arg RUNTIME_IMAGE=zerpto/baseimg-runtime:dev`.

| Build argument | Default | |
| --- | --- | --- |
| `PRODUCTION` | `false` | `true`: fully optimised binary (fat LTO, size), slower to compile. Leave it off for development and testing |
| `BUILDER_IMAGE` | `ghcr.io/zerpto/baseimg-builder:0.1.1` | The base image of the build stages |
| `RUNTIME_IMAGE` | `ghcr.io/zerpto/baseimg-runtime:0.1.1` | The base image of the final image |
| `BUILD_SHA` | | Commit id, compiled into the app's version and the Sentry release |
| `HTTP_PORT`, `GRPC_PORT`, `FRONTEND_PORT` | `80`, `50051`, `3030` | The image's default ports |

The ports can also be changed without a rebuild, when the container starts: set `PORT`, `GRPC_PORT` or
`FRONTEND_PORT` (for example `docker run -e PORT=4100 -p 4100:4100 …`).

The [Dockerfile](Dockerfile), [docker/](docker) and [Dockerfile.dockerignore](Dockerfile.dockerignore) are the same in
every service except the values under "The service" at the top of the Dockerfile (`SERVICE` and the three ports):
copy them to a new service and change those.

Downloads and compiled Rust dependencies are kept in BuildKit caches shared with the other services on the same
builder, so only what changed is fetched and compiled.

Cargo downloads `srv-core` at the tag in `service/Cargo.toml` (`zerpto-proto` and `@zerpto/ui` come as described above), and
pnpm downloads `web-ui` within the ranges in `federation/package.json`. For private repositories, pass
`--secret id=GIT_AUTH_TOKEN`. The build uses `--locked` and `--frozen-lockfile`, so commit `service/Cargo.lock` and
`federation/pnpm-lock.yaml` up to date. It serves HTTP on 80, gRPC on 50051 and the frontend on 3030. Postgres, Redis
and NATS run outside the container. Settings come from environment variables; those without a default are in
[service/config/production.yaml](service/config/production.yaml). Also set `EXTENSION_URL` to the frontend's public
address. The backend calls IAM over gRPC: set `IAM_GRPC_URL`.

Merging the Set Version pull request (below) and publishing the draft release it leaves, or publishing a GitHub release by hand with a version tag (`v1.2.3`), builds the optimised image (`PRODUCTION=true`) for `linux/amd64` and `linux/arm64`
and pushes it as `ghcr.io/<owner>/relay`, tagged `1.2.3`, `1.2` and `latest`
([release-build.yaml](.github/workflows/release-build.yaml)). It needs the repository secret `REPO_READ_TOKEN` (a token
that can read `srv-core`, `contract-proto`, `web-ui` and `web-sdk`), read access to the packages `baseimg-builder` and
`baseimg-runtime` (published by `infra.container`), and optionally the repository variable `BASE_IMAGE_TAG` to pin the
base images (default `0.1.1`). The image layers are cached in the registry (`ghcr.io/<owner>/relay-buildcache` (one tag per architecture)), so no run
has to warm a cache first.

### Setting the version

The repository has one version, in `federation/package.json`, `service/Cargo.toml`, `service/migration/Cargo.toml` and
`service/Cargo.lock` and `manifest.yaml`. `python3 scripts/version.py set 0.2.0` writes all of them and
`python3 scripts/version.py check` fails if they differ.

On GitHub, run the workflow [Set Version](.github/workflows/version.yaml) with the new version: it opens a pull
request on `main` from `release/v<version>`. Merging it makes [Tag Version](.github/workflows/tag.yaml) push the tag
`v<version>`. It also creates a draft GitHub release (generated notes; a version such as `0.2.0-rc.1` is marked as a pre-release). Publishing the draft starts [release-build.yaml](.github/workflows/release-build.yaml), which builds and publishes the image. The repository setting "Allow GitHub Actions to create and approve pull requests" must be on,
and CI does not start on that pull request by itself (close and reopen it).
