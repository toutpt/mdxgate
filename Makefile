CARGO ?= cargo
BIN := target/debug/mdxgate
MD_FILES := $(shell find . -name '*.md' -not -path './target/*' -not -path './.git/*')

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
	$(BIN) md check $(MD_FILES)
	@for f in $(MD_FILES); do \
		echo "mermaid validate --strict $$f"; \
		$(BIN) mermaid validate --strict "$$f" || exit 1; \
	done

check: fmt lint test dogfood

ci: check
	$(CARGO) build --locked --release

clean:
	$(CARGO) clean
