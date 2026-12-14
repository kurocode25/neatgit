.PHONY: check build release install fmt lint lint-fix

check:
	cargo fmt --check
	cargo check
	cargo test
	cargo clippy -- -D warnings

fmt:
	cargo fmt

lint:
	cargo clippy -- -D warnings

lint-fix:
	cargo clippy --fix

build: check
	cargo build

release: check
	cargo build --release

install: check
	cargo install --path .

