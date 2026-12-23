# Raccourcis de développement pour Lightdio.
#
# `make help` liste les cibles.

PERF_DATA ?= $(HOME)/.cache/lightdio-perf
CORPUS_DIR ?= /tmp/lightdio-perf
RELEASE_BIN ?= src-tauri/target/release/lightdio
TEST_DATA ?= $(HOME)/.cache/lightdio-manuel
BUNDLES ?= deb,appimage
BUMP ?= patch
NEXT_VERSION ?=
PUBLIC_REMOTE ?= github
GITEA_REMOTE ?= origin
VERSION ?= $(shell node -p "require('./src-tauri/tauri.conf.json').version")
RELEASE_DIR ?= dist/release/v$(VERSION)

.PHONY: help dev prepare-mpv build release release-local release-linux22 release-collect release-verify publish-github publish-public publish-gitea run run-test reset-test check test corpus perf-run

help:
	@echo "Cibles disponibles :"
	@echo "  make dev        Lance l'application en mode développement"
	@echo "  make prepare-mpv Emballe le mpv local pour le bundle"
	@echo "  make build      Compile l'application (release, sans installateur)"
	@echo "  make release    Crée tous les installateurs et les regroupe dans $(RELEASE_DIR)"
	@echo "                  Linux : deb + AppImage (Ubuntu 22.04 via Docker)"
	@echo "                  Windows : installateur NSIS"
	@echo "  make release-local Crée les installateurs sur la machine locale (test)"
	@echo "  make release-linux22 Alias de make release (compatibilité Ubuntu 22.04)"
	@echo "  make release-collect Regroupe les installateurs déjà générés dans $(RELEASE_DIR)"
	@echo "  make publish-github Crée une release GitHub et y téléverse les installateurs"
	@echo "  make publish-public Bump la version, committe/pousse sur Gitea et publie le snapshot + tag sur GitHub"
	@echo "                  (BUMP=patch|minor|major, NEXT_VERSION=x.y.z ; CHANGELOG à modifier à la main)"
	@echo "  make publish-gitea Crée une release Gitea et y téléverse les installateurs"
	@echo "  make run        Compile puis lance le binaire release (données réelles)"
	@echo "  make run-test   Compile et lance sur un profil isolé (TEST_DATA=$(TEST_DATA))"
	@echo "  make reset-test Efface le profil de test"
	@echo "  make check      fmt + clippy + tests Rust + svelte-check"
	@echo "  make test       Tests Rust et frontend"
	@echo "  make corpus     Génère les WAV du jeu de test (CORPUS_DIR=$(CORPUS_DIR))"
	@echo "  make perf-run   Lance le binaire debug sur le jeu de test"

dev:
	pnpm tauri dev

prepare-mpv:
	bash scripts/prepare-mpv.sh

build: prepare-mpv
	pnpm tauri build --no-bundle

release:
	bash scripts/release.sh

release-local: prepare-mpv
	pnpm tauri build --bundles $(BUNDLES)
	@if [ -d src-tauri/target/release/bundle/appimage ]; then \
		bash scripts/patch-appimage.sh; \
	fi
	RELEASE_DIR="$(RELEASE_DIR)" bash scripts/collect-release.sh

release-linux22: release

release-collect:
	RELEASE_DIR="$(RELEASE_DIR)" bash scripts/collect-release.sh

release-verify:
	@if [ ! -d "$(RELEASE_DIR)" ] || [ -z "$$(find "$(RELEASE_DIR)" -maxdepth 1 -type f -print -quit)" ]; then \
		echo "Aucun installateur dans $(RELEASE_DIR). Lancez d'abord make release."; \
		exit 1; \
	fi

publish-github: release-verify
	bash scripts/publish-github-release.sh

publish-public:
	PUBLIC_REMOTE="$(PUBLIC_REMOTE)" GITEA_REMOTE="$(GITEA_REMOTE)" BRANCH="$(BRANCH)" \
		BUMP="$(BUMP)" NEXT_VERSION="$(NEXT_VERSION)" TAG="$(TAG)" GITHUB_REPO="$(GITHUB_REPO)" \
		bash scripts/publish-github-source.sh

publish-gitea: release-verify
	bash scripts/publish-gitea-release.sh

run: build
	$(RELEASE_BIN)

run-test: build
	XDG_DATA_HOME=$(TEST_DATA) $(RELEASE_BIN)

reset-test:
	rm -rf $(TEST_DATA)
	@echo "Profil de test effacé : $(TEST_DATA)"

check: prepare-mpv
	cd src-tauri && cargo fmt --check
	cd src-tauri && cargo clippy --all-targets -- -D warnings
	cd src-tauri && cargo test
	pnpm check

test: prepare-mpv
	cd src-tauri && cargo test
	pnpm check

corpus:
	python3 scripts/make-test-corpus.py --dir $(CORPUS_DIR)

perf-run:
	XDG_DATA_HOME=$(PERF_DATA) ./src-tauri/target/debug/lightdio
