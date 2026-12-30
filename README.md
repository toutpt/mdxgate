# mdxgate

Deterministic Markdown and Mermaid checks for CI and coding agents.

mdxgate is a zero-dependency Rust CLI that gates the two things that rot
fastest in documentation: links that point nowhere and diagrams that never
render. Every check is a single command with a stable exit code, so it drops
into CI, pre-commit hooks, or an agent review loop.

```mermaid
flowchart LR
    A[mdxgate] --> B{md check}
    A --> C{mermaid validate}
    B --> D[broken relative links]
    B --> E[box-art diagrams]
    C --> F[missing diagram type]
    C --> G[unbalanced brackets]
```

## Checks

| Command | What it catches |
| --- | --- |
| `mdxgate md check <PATH>...` | broken relative links, box-art diagrams |
| `mdxgate mermaid validate [FILE]` | missing diagram types, unbalanced brackets, empty blocks |

See [docs/checks.md](docs/checks.md) for the full rule reference.

## Install

```sh
cargo install --git https://github.com/toutpt/mdxgate
```

## Usage

Check a single file, or a whole directory tree (hidden files and
directories are skipped):

```sh
mdxgate md check README.md
mdxgate md check .
```

Validate the mermaid blocks of a Markdown file, a standalone diagram
file (`.mmd` or `.mermaid`, linted as raw diagram text), or stdin.
Stdin is treated as Markdown when it contains code fences, and as raw
diagram text otherwise:

```sh
mdxgate mermaid validate docs/checks.md
mdxgate mermaid validate --strict docs/checks.md
mdxgate mermaid validate diagram.mmd
cat docs/checks.md | mdxgate mermaid validate --strict
some-generator | mdxgate mermaid validate --strict
```

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | no problems (mermaid warnings still pass without `--strict`) |
| 1 | problems found, or warnings found with `--strict` |
| 2 | usage error |

## CI example

```yaml
- run: mdxgate md check .
- run: mdxgate mermaid validate --strict docs/checks.md
```

## Development

```sh
make check    # fmt, clippy, tests, and dogfooding
make ci       # everything CI runs, including the release build
```

## License

Apache-2.0, see [LICENSE](LICENSE).
