.PHONY: demo drafts setup check test frontend-check rust-check

# One command for a reviewer with Node/npm, Make and Rust installed.
demo: setup
	npm --prefix frontend run build
	cd backend && cargo run --locked

drafts:
	@cd backend && cargo run --quiet --locked -- drafts

setup:
	npm --prefix frontend ci

check: frontend-check rust-check test

frontend-check:
	npm --prefix frontend run typecheck
	npm --prefix frontend run lint
	npm --prefix frontend run build

rust-check:
	cd backend && cargo fmt --all -- --check
	cd backend && cargo clippy --locked --all-targets -- -D warnings

test:
	cd backend && cargo test --locked
