CARGO ?= cargo
BIN := target/debug/mdxgate

.PHONY: build test fmt lint dogfood coverage check ci clean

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

coverage:
	$(CARGO) llvm-cov --summary-only --fail-under-lines 80

check: fmt lint test dogfood

ci: fmt lint dogfood coverage
	$(CARGO) build --locked --release

clean:
	$(CARGO) clean
