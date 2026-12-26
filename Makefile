.PHONY: check layout fmt lint test web adapter ages wire build release

# What CI runs.
check: layout fmt lint test web adapter

layout:
	./scripts/check-layout.sh

fmt:
	cargo fmt --all --check

lint:
	cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

test:
	cargo test --locked --workspace --all-features

# Its own checks are the `check:` scripts in web/package.json, and they run side by side.
web:
	cd web && pnpm install --frozen-lockfile && pnpm check

# The types and lint of every engine's adapter. What they do is tested with their engines.
adapter:
	set -e; for each in agents/*/adapter; do (cd $$each && pnpm install --frozen-lockfile && pnpm check); done

# That no crate in Cargo.lock is younger than 5 days or yanked. A job of its own in CI, since it asks crates.io.
ages:
	./scripts/tests/crate-age.sh
	./scripts/check-crate-age.sh

# The binary with the web app inside, in target/release/hopper.
build:
	cd web && pnpm install --frozen-lockfile && pnpm build
	cargo build --locked --release -p hopper

# The release file for this machine, in target/release-files. Uploads nothing.
release:
	./scripts/release.sh

# Writes the examples that the web app checks its types against. Run it after changing crates/protocol.
wire:
	HOPPER_WRITE_WIRE=1 cargo test --locked -p hopper-protocol --test wire_examples
