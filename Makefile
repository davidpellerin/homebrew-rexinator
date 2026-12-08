.PHONY: help build test install uninstall sha

PREFIX ?= $(HOME)/.local
VERSION := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
REPO := davidpellerin/homebrew-rexinator

help: ## Show this help message
	@grep -E '^[a-zA-Z_-]+:.*##' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "}; {printf "  %-12s %s\n", $$1, $$2}'

build: ## Build a release binary
	cargo build --release

test: ## Run clippy and the unit tests
	cargo clippy -- -D warnings
	cargo test

install: build ## Install rexinator to PREFIX (default: $(PREFIX))
	install -d $(PREFIX)/bin
	install -m755 target/release/rexinator $(PREFIX)/bin/rexinator

uninstall: ## Remove rexinator from PREFIX
	rm -f $(PREFIX)/bin/rexinator

sha: ## Print sha256 of the v$(VERSION) release tarballs (for Formula/rexinator.rb)
	@for t in aarch64-apple-darwin x86_64-apple-darwin; do \
	  printf '%s  ' $$t; \
	  curl -fsSL https://github.com/$(REPO)/releases/download/v$(VERSION)/rexinator-$$t.tar.gz | shasum -a 256 | cut -d' ' -f1; \
	done
