.PHONY: check layout fmt lint test web wire

# What CI runs.
check: layout fmt lint test web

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

# Writes the examples that the web app checks its types against. Run it after changing crates/protocol.
wire:
	BOATHOUSE_WRITE_WIRE=1 cargo test --locked -p boathouse-protocol --test wire_examples
