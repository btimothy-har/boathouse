.PHONY: check layout fmt lint test wire

# What CI runs.
check: layout fmt lint test

layout:
	./scripts/check-layout.sh

fmt:
	cargo fmt --all --check

lint:
	cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

test:
	cargo test --locked --workspace --all-features

# Writes the examples that the web app checks its types against. Run it after changing crates/protocol.
wire:
	BOATHOUSE_WRITE_WIRE=1 cargo test --locked -p boathouse-protocol --test wire_examples
