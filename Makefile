CARGO ?= cargo
BIN := target/debug/mdxgate

.PHONY: build test fmt lint dogfood check ci clean

build:
	$(CARGO) build --locked

test:
	$(CARGO) test --locked

fmt:
	$(CARGO) fmt --check

lint:
	$(CARGO) clippy --locked --all-targets -- -D warnings

dogfood: build
	$(BIN) --max-warnings 0 README.md docs

check: fmt lint test dogfood

ci: check
	$(CARGO) build --locked --release

clean:
	$(CARGO) clean
