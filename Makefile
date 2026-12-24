.PHONY: check layout fmt lint test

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
