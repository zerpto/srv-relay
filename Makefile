# Builds the relay image locally. Run `make help`. Needs Docker with BuildKit (buildx).
#
#   make build-dev     fast build (no LTO), for development and testing; tag :dev
#   make build-prod    release build (fat LTO, size), slower to compile; tag :<version>
#
# Shared code (zerpto-core, zerpto-proto, @zerpto/ui, @zerpto/sdk) always comes from GitHub, at the
# versions in service/Cargo.lock and federation/pnpm-lock.yaml (see the Dockerfile header).
#
# The GitHub token (build secret GIT_AUTH_TOKEN, never stored in the image) comes from the
# environment variable GIT_AUTH_TOKEN, or from the file named by GIT_AUTH_TOKEN_FILE. With neither,
# no secret is passed, which works only while every repository the build reads is public.

SERVICE ?= relay
IMAGE ?= zerpto/$(SERVICE)

# Where srv.core is checked out. build-dev passes it as the named context `srv.core`, for while
# service/Cargo.toml takes zerpto-core by path. build-prod does not: a release uses the git tag.
CORE_DIR ?= ../srv.core

# The tag of the production image: the repository version (scripts/version.py).
IMAGE_TAG ?= $(shell python3 scripts/version.py)

# Passed to docker build as is, for example DOCKER_BUILD_ARGS="--no-cache --progress=plain".
DOCKER_BUILD_ARGS ?=

COMMA := ,
SECRET := $(if $(GIT_AUTH_TOKEN_FILE),--secret id=GIT_AUTH_TOKEN$(COMMA)src=$(GIT_AUTH_TOKEN_FILE),$(if $(GIT_AUTH_TOKEN),--secret id=GIT_AUTH_TOKEN,))

.PHONY: help build build-dev build-prod

help:
	@echo "make build-dev    fast image $(IMAGE):dev (no LTO)"
	@echo "make build-prod   release image $(IMAGE):$(IMAGE_TAG) (fat LTO)"
	@echo "make build        same as build-dev"
	@echo ""
	@echo "Shared code comes from GitHub at the versions in service/Cargo.lock and federation/pnpm-lock.yaml."
	@echo "build-dev also takes zerpto-core from CORE_DIR ($(CORE_DIR)) when Cargo.toml uses a path."
	@echo "Variables: IMAGE_TAG, IMAGE, DOCKER_BUILD_ARGS, CORE_DIR,"
	@echo "GIT_AUTH_TOKEN (environment) or GIT_AUTH_TOKEN_FILE (path to a file holding the token)."

build: build-dev

build-dev:
	docker build \
		--build-arg PRODUCTION=false \
		--build-context srv.core=$(CORE_DIR) \
		$(SECRET) \
		$(DOCKER_BUILD_ARGS) \
		-t $(IMAGE):dev .

build-prod:
	@test -n "$(IMAGE_TAG)" || { echo "IMAGE_TAG is empty: set it, for example make build-prod IMAGE_TAG=0.1.0"; exit 1; }
	docker build \
		--build-arg PRODUCTION=true \
		$(SECRET) \
		$(DOCKER_BUILD_ARGS) \
		-t $(IMAGE):$(IMAGE_TAG) .
