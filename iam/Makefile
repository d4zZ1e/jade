.PHONY: fmt fmt-check clippy build unit-test check
fmt:
	cargo fmt --all
fmt-check:
	cargo fmt --all --check
clippy:
	cargo clippy --workspace --all-targets --all-features -- -D warnings
build:
	SQLX_OFFLINE=true cargo build --workspace --locked
unit-test:
	cargo test --workspace --lib
check: fmt-check clippy test build sqlx-check openapi

.PHONY: test sqlx-check openapi compose-up
test:
	SQLX_OFFLINE=true cargo test --workspace
sqlx-check:
	cargo sqlx prepare --workspace --check
openapi:
	python3 -m openapi_spec_validator api/openapi.yaml
compose-up:
	docker compose up -d
