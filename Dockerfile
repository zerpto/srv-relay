# syntax=docker/dockerfile:1
#
# One image for the whole service: the backend (HTTP and gRPC) and the federated frontend, each on
# its own port. Kept small: Alpine, one static Rust binary, the Node executable alone, and only the
# files Next.js traced for its standalone server. Logs and generated files go to the /data volume.
#
# This file is the same in every service except the four values under "The service" below. To reuse
# it, copy it with docker/ and Dockerfile.dockerignore, and change those values.
#
# The build context is this repository, wherever it is checked out. Build with make, from its root
# (`make help` lists the targets):
#
#   make build-dev     fast build (no LTO) for development and testing: zerpto/relay:dev
#   make build-prod    release build (fat LTO, size): zerpto/relay:<repository version>
#
# Where the shared code comes from is decided by the manifests, not by build flags:
#
#   local development   service/Cargo.toml: zerpto-proto = { path = "../../contract.proto/crate", ... }
#                       federation/package.json: "@zerpto/ui": "link:../../web.ui"
#                       The folders come in as the BuildKit named contexts `contract.proto` and
#                       `web.ui` (--build-context; `make build-dev` passes them).
#   production          zerpto-proto = { git = ".../contract-proto", tag = "vX.Y.Z", ... } and
#                       "@zerpto/ui": "git+https://github.com/zerpto/web-ui.git#semver:~0.1.0".
#                       Downloaded from GitHub with the GIT_AUTH_TOKEN secret; the named contexts are
#                       not passed and stay unused (`make build-prod`, the release workflow).
#
# So the stages `contract.proto` and `web.ui` below are empty stand-ins, and the COPY lines that read
# them use wildcards (`crat[e]/`) that copy nothing from an empty context. Flipping between the two is
# editing the two manifests and refreshing the lockfiles (`cargo update --workspace` in service/,
# `pnpm install` in federation/); the image builds with --locked and --frozen-lockfile, so a
# lockfile that does not match its manifest fails the build. A path or link manifest built without
# its context fails (the folder is missing). zerpto-core always comes from git.
#
# Shared code that is not local (zerpto-core, and @zerpto/ui and zerpto-proto in production) comes from GitHub, downloaded by
# the package managers at the versions in service/Cargo.lock and federation/pnpm-lock.yaml. For
# private repositories, the GIT_AUTH_TOKEN secret is a token that can read them; it is never stored
# in the image. What is sent to the builder is limited by Dockerfile.dockerignore, beside this file.
#
# The build stages start from ghcr.io/zerpto/baseimg-builder (infra.container): the toolchains, the shared Cargo
# profile, and git set up for GIT_AUTH_TOKEN. Downloads and sccache live in the BuildKit cache mounts
# the base documents, under ids shared by every service. The compiled dependencies are a layer of
# the backend stage (see "Backend"). The final stage
# starts from ghcr.io/zerpto/baseimg-runtime (also infra.container): the runtime packages, Node and the
# `node` user, so nothing is installed here.

# --- The service ---------------------------------------------------------------
# Its name: the Rust binary, and the directory this repository is placed in during the build.
ARG SERVICE=relay
# The image's default ports. Each can also be changed when the container starts, with the
# environment variables PORT, GRPC_PORT and FRONTEND_PORT. Outside Docker, the defaults are in
# service/config/*.yaml and federation/extension.json (each service differs, so several can run on
# one machine). In Docker every service uses the same three: HTTP 80, gRPC 50051, frontend 3030.
ARG HTTP_PORT=80
ARG GRPC_PORT=50051
ARG FRONTEND_PORT=3030

# --- Build settings ------------------------------------------------------------
ARG BUILDER_IMAGE=ghcr.io/zerpto/baseimg-builder:0.1.1
ARG RUNTIME_IMAGE=ghcr.io/zerpto/baseimg-runtime:0.1.1
# true: the optimised release build; otherwise the fast one (see zerpto-cargo-build in the base).
ARG PRODUCTION=true

# --- Local folders (local development only) -----------------------------------
# Empty stand-ins, so the file also builds without --build-context; a named context of the same name
# replaces each. Production manifests (git) never read them.
FROM scratch AS contract.proto
FROM scratch AS web.ui

# --- Backend -------------------------------------------------------------------
# The binary is statically linked (musl).
#
# The dependencies are compiled in a layer of their own, so a release, which only changes this
# crate's version and sources, compiles this crate and not the dependencies. The registry cache of
# the image build keeps that layer, so a new tag reuses it. Two build stages:
#   recipe   what decides the dependencies: the manifests and the lockfile, with this crate's own
#            version set to 0.0.0 (a version bump must not change the layer), and empty sources.
#   backend  compiles that recipe, then adds the real sources and compiles this crate.
FROM ${BUILDER_IMAGE} AS recipe
ARG SERVICE

# zerpto-proto as a path dependency: service/ is /src/${SERVICE}/service, so ../../contract.proto/crate
# is /src/contract.proto/crate. Only crate/ and proto/ are copied (the crate's build.rs reads
# ../proto), so nothing else of contract.proto, such as its target/, is sent to the builder.
# The bracketed names are wildcards on purpose: a wildcard that matches nothing copies nothing, so
# these lines also work with the git dependency, where the context is the empty stand-in.
COPY --from=contract.proto crat[e]/ /src/contract.proto/crate/
COPY --from=contract.proto prot[o]/ /src/contract.proto/proto/

WORKDIR /src/${SERVICE}/service
COPY service/Cargo.toml service/Cargo.lock ./
COPY service/migration/Cargo.toml migration/

# The version of this crate and of its migration crate, in each manifest and in the lockfile (--locked
# needs them to agree), then empty sources for the targets the manifests name.
RUN <<'EOF'
set -eu
for manifest in Cargo.toml migration/Cargo.toml; do
    name="$(perl -ne 'if (/^name = "([^"]+)"/) { print $1; exit }' "$manifest")"
    perl -0pi -e 's/^version = "[^"]*"/version = "0.0.0"/m' "$manifest"
    NAME="$name" perl -0pi -e 's/(name = "\Q$ENV{NAME}\E"\nversion = )"[^"]*"/$1"0.0.0"/' Cargo.lock
done
mkdir -p src/bin migration/src
: > src/lib.rs
echo 'fn main() {}' > src/bin/main.rs
: > migration/src/lib.rs
EOF

FROM ${BUILDER_IMAGE} AS backend
ARG SERVICE
ARG PRODUCTION

# The target directory is part of the image layers here, not a cache mount: a mount is not kept in a
# layer, and the compiled dependencies must be. This replaces the base's /cargo-target.
ENV CARGO_TARGET_DIR=/build-target

COPY --from=recipe /src/ /src/
WORKDIR /src/${SERVICE}/service

# The profile and sccache come from the base; zerpto-cargo-build reads PRODUCTION. The same --bin
# is built as below, so the dependencies are compiled the way the real build needs them. The empty
# sources are removed afterwards, so they cannot stay beside the real ones.
RUN --mount=type=secret,id=GIT_AUTH_TOKEN \
    --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=sccache,target=/sccache,sharing=locked \
    zerpto-cargo-build --locked --bin "${SERVICE}" \
    && rm -rf src migration/src

# Optional commit id, compiled into the app's version and the Sentry release. Declared here, after
# the dependency layer, because a changed build argument changes the layers that follow it.
ARG BUILD_SHA

COPY service/ /src/${SERVICE}/service/
# The extension manifest, compiled into the binary (include_str! of ../../../manifest.yaml in
# service/src/http/manifest.rs), which serves it at /manifest.yaml.
COPY manifest.yaml /src/${SERVICE}/

# Cargo decides whether a path crate is current by file times. Touch the sources, so none can look
# older than the empty ones the dependency layer was built with. The binary is copied out, because
# the build directory is not part of the final image.
RUN --mount=type=secret,id=GIT_AUTH_TOKEN \
    --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=sccache,target=/sccache,sharing=locked \
    find src migration/src -type f -exec touch {} + \
    && zerpto-cargo-build --locked --bin "${SERVICE}" \
    && install -D -m 0755 "${CARGO_TARGET_DIR}/release/${SERVICE}" "/out/${SERVICE}"

# --- Frontend build ------------------------------------------------------------
FROM ${BUILDER_IMAGE} AS web-build
ARG SERVICE
ENV pnpm_config_verify_deps_before_run=false

# Manifests first, so source changes keep the dependency layers.
COPY federation/package.json \
     federation/pnpm-lock.yaml \
     federation/pnpm-workspace.yaml \
     /app/${SERVICE}/federation/

WORKDIR /app/${SERVICE}/federation

# `link:../../web.ui` from /app/${SERVICE}/federation is /app/web.ui. The link only has to exist for
# the install, so its manifest comes first and its sources after the install (the dependency layer is
# kept when they change). Wildcards on purpose: with the git dependency the context is the empty
# stand-in and nothing is copied. web.ui's own node_modules and the rest are never copied.
COPY --from=web.ui pac[k]age.json /app/web.ui/

# With the git dependency (production), the GIT_AUTH_TOKEN secret lets the install read the private
# repository.
RUN --mount=type=secret,id=GIT_AUTH_TOKEN \
    --mount=type=cache,id=corepack,target=/opt/corepack \
    --mount=type=cache,id=pnpm-store,target=/pnpm/store \
    pnpm install --frozen-lockfile --store-dir /pnpm/store

COPY --from=web.ui sr[c]/ /app/web.ui/src/

COPY federation/ ./
# Rsbuild writes public/mf/, then `next build` writes .next/. NEXT_PRIVATE_STANDALONE is Next's
# switch for `output: "standalone"`, set here so next.config.ts stays the same for local work.
# Next.js lays out the standalone server under the directory names above (<service>/federation).
# The result is gathered in /out, laid out as the standalone server expects it. The Corepack mount
# provides the pnpm that the install step downloaded.
RUN --mount=type=cache,id=corepack,target=/opt/corepack \
    NEXT_PRIVATE_STANDALONE=true pnpm run build \
    && server=".next/standalone/${SERVICE}/federation" \
    && { test -f "${server}/server.js" || { echo "no standalone server in ${server}" >&2; exit 1; }; } \
    && mkdir -p /out \
    && cp -a .next/standalone/. /out/ \
    && out="/out/${SERVICE}/federation" \
    && cp -a public "${out}/" \
    && cp -a .next/static "${out}/.next/" \
    && cp extension.json "${out}/" \
    && rm -rf "${out}/.next/cache" \
    && ln -s /data/cache "${out}/.next/cache" \
    && find /out -name '*.map' -delete

# --- Runtime -------------------------------------------------------------------
# Alpine with bash, tini, ca-certificates, Node and the `node` user owning /data, from the base.
FROM ${RUNTIME_IMAGE} AS runtime
ARG SERVICE
ARG HTTP_PORT
ARG GRPC_PORT
ARG FRONTEND_PORT

# SERVICE names the binary the entrypoint starts. PORT and GRPC_PORT are read by the backend's
# config, FRONTEND_PORT by the entrypoint; all three by the healthcheck.
ENV SERVICE=${SERVICE} \
    PORT=${HTTP_PORT} \
    GRPC_PORT=${GRPC_PORT} \
    FRONTEND_PORT=${FRONTEND_PORT} \
    NODE_ENV=production \
    NEXT_TELEMETRY_DISABLED=1 \
    LOCO_ENV=production \
    FEDERATION_DIR=/app/${SERVICE}/federation \
    LOG_DIR=/data/logs

# Backend: the binary, and config/ relative to its working directory.
COPY --from=backend /out/${SERVICE} /usr/local/bin/${SERVICE}
COPY service/config/production.yaml /app/service/config/

# Frontend: the standalone server with its traced dependencies.
COPY --from=web-build /out/ /app/

COPY --chmod=0755 docker/entrypoint.sh /usr/local/bin/entrypoint.sh
COPY --chmod=0755 docker/healthcheck.sh /app/healthcheck.sh

WORKDIR /app/service
USER node
# Logs and the Next.js cache: what the container writes at run time.
VOLUME ["/data"]

# The default ports (documentation only: a port changed at run time is published with -p as usual).
EXPOSE ${HTTP_PORT} ${GRPC_PORT} ${FRONTEND_PORT}

# The start period covers migrations on boot.
HEALTHCHECK --interval=30s --timeout=5s --start-period=60s --retries=3 \
    CMD ["/app/healthcheck.sh"]

# `serve` runs both servers; any other command runs as given (see entrypoint.sh).
ENTRYPOINT ["/sbin/tini", "--", "/usr/local/bin/entrypoint.sh"]
CMD ["serve"]
