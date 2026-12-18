# Builds the relay image locally. Run `make help`. Needs Docker with BuildKit (buildx).
#
#   make build-dev     fast build (no LTO) with the local contract.proto and web.ui; tag :dev
#   make build-prod    release build (fat LTO) with everything from GitHub; tag :<version>
#
# The manifests decide where the shared code comes from; the targets only differ in the build contexts
# and PRODUCTION:
#
#   build-dev    passes the contexts contract.proto and web.ui, for local development: service/Cargo.toml
#                has `path = "../../contract.proto/crate"` and federation/package.json has
#                `link:../../web.ui`. With git manifests it also works; the contexts are then unused.
#   build-prod   passes no context: both manifests must point to GitHub (git + tag, and
#                git+https://github.com/zerpto/web-ui.git#semver:~0.1.0). With path or link manifests it
#                fails: the target below checks for them first and says so.
#
# To switch, edit the two manifests and refresh the lockfiles (see README.md, Docker).

# The GitHub token (build secret GIT_AUTH_TOKEN, never stored in the image) comes from the
# environment variable GIT_AUTH_TOKEN, or from the file named by GIT_AUTH_TOKEN_FILE. With neither,
# no secret is passed, which works only while every repository the build reads is public.

SERVICE ?= relay
IMAGE ?= zerpto/$(SERVICE)

# Where the local checkouts are (build-dev).
CONTRACT_PROTO_DIR ?= ../contract.proto
WEB_UI_DIR ?= ../web.ui

# The tag of the production image: the repository version (scripts/version.py).
IMAGE_TAG ?= $(shell python3 scripts/version.py)

# Passed to docker build as is, for example DOCKER_BUILD_ARGS="--no-cache --progress=plain".
DOCKER_BUILD_ARGS ?=

COMMA := ,
SECRET := $(if $(GIT_AUTH_TOKEN_FILE),--secret id=GIT_AUTH_TOKEN$(COMMA)src=$(GIT_AUTH_TOKEN_FILE),$(if $(GIT_AUTH_TOKEN),--secret id=GIT_AUTH_TOKEN,))

.PHONY: help build build-dev build-prod

help:
	@echo "make build-dev    fast image $(IMAGE):dev; local folders $(CONTRACT_PROTO_DIR) and $(WEB_UI_DIR) as build contexts"
	@echo "make build-prod   release image $(IMAGE):$(IMAGE_TAG); the manifests must point to GitHub"
	@echo "make build        same as build-dev"
	@echo ""
	@echo "Variables: CONTRACT_PROTO_DIR, WEB_UI_DIR, IMAGE_TAG, IMAGE, DOCKER_BUILD_ARGS,"
	@echo "GIT_AUTH_TOKEN (environment) or GIT_AUTH_TOKEN_FILE (path to a file holding the token)."

build: build-dev

build-dev:
	docker build \
		--build-context contract.proto=$(CONTRACT_PROTO_DIR) \
		--build-context web.ui=$(WEB_UI_DIR) \
		--build-arg PRODUCTION=false \
		$(SECRET) \
		$(DOCKER_BUILD_ARGS) \
		-t $(IMAGE):dev .

build-prod:
	@test -n "$(IMAGE_TAG)" || { echo "IMAGE_TAG is empty: set it, for example make build-prod IMAGE_TAG=0.1.0"; exit 1; }
	@if grep -Eq '^[^#]*zerpto-proto *= *\{ *path' service/Cargo.toml; then \
		echo "service/Cargo.toml still has zerpto-proto as a local path: switch it to the git tag (README.md, Docker)"; exit 1; fi
	@if grep -q 'link:' federation/package.json; then \
		echo "federation/package.json still has a link: dependency: switch @zerpto/ui to the web-ui git tag (README.md, Docker)"; exit 1; fi
	docker build \
		--build-arg PRODUCTION=true \
		$(SECRET) \
		$(DOCKER_BUILD_ARGS) \
		-t $(IMAGE):$(IMAGE_TAG) .
