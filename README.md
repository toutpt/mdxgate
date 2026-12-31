<img src="docs/logo.svg" alt="" width="144" height="96">

# mdxgate

Deterministic Markdown and Mermaid checks for CI and coding agents.

mdxgate is a zero-dependency Rust CLI that gates the two things that rot
fastest in documentation: links that point nowhere and diagrams that never
render. Point it at a path and it checks every Markdown and Mermaid file it
finds, with ESLint-style output that CI systems can annotate.

```mermaid
flowchart LR
    A[paths, directories, stdin] --> B{content sniffed}
    B -->|Markdown| C[link, box-art, mermaid block checks]
    B -->|raw diagram| D[mermaid lint]
    C --> E[stylish, json, or unix report]
    D --> E
    E --> F{errors or too many warnings?}
    F -->|no| G[exit 0]
    F -->|yes| H[exit 1]
```

## What it checks

| Input | Checks |
| --- | --- |
| `.md` file | broken relative links, box-art diagrams, mermaid block lint |
| `.mmd` / `.mermaid` file | raw mermaid lint (extensions case-insensitive) |
| stdin (`-`) | content sniffed: Markdown or raw diagram |

Rules and severities:

| Rule | Severity | Meaning |
| --- | --- | --- |
| `md/broken-link` | error | relative link target does not exist |
| `md/box-art` | error | ASCII or Unicode box-art diagram |
| `mermaid/missing-diagram-type` | warning | no diagram type declaration |
| `mermaid/unbalanced-brackets` | warning | unbalanced brackets in a diagram |
| `mermaid/empty-diagram` | warning | mermaid block with no content |

See [docs/checks.md](docs/checks.md) for the full rule reference.

## Install

```sh
cargo install --git https://github.com/toutpt/mdxgate
```

## Usage

```sh
mdxgate                 # check the current directory
mdxgate .               # same, explicitly
mdxgate README.md docs  # check specific files and directories
mdxgate --stdin         # read from stdin, content is sniffed
```

Directories are searched recursively for `.md`, `.mmd`, and `.mermaid`
files (case-insensitive), skipping hidden files and directories and paths
matched by `.gitignore` files. This means dependency and build directories
(`node_modules/`, `target/`, `vendor/`, `dist/`, etc.) are automatically
skipped when they appear in your project's `.gitignore`, regardless of
ecosystem. When scanning a subdirectory inside a git repository, ancestor
`.gitignore` files (from the repo root down) are also loaded. Nested
`.gitignore` files apply at their level, and `!` negation re-includes
files. Explicitly passed files are always checked, even inside gitignored
directories.

### Options

The option names follow ESLint where the semantics overlap:

| Option | Meaning |
| --- | --- |
| `--format <fmt>`, `-f <fmt>` | output format: `stylish` (default), `json`, `unix` |
| `--output-file <path>`, `-o <path>` | write the report to a file instead of stdout |
| `--quiet` | report errors only |
| `--stdin` | read from stdin (`-` is an alias) |
| `--stdin-filename <path>` | name the stdin input, used for display and resolving relative links |
| `--ignore-pattern <glob>` | skip files matching the glob (repeatable); `*` and `?` match within a segment, `**` across segments |
| `--max-warnings <N>` | exit 1 when warnings exceed N (default: no limit) |
| `--report` | print findings but always exit 0 |

Ignore patterns are matched against the path as given and relative to the
current directory, so prefer `**/name` forms when invoking with absolute
paths.

## Output

Findings are printed ESLint-style, grouped by file, and a clean run prints
nothing:

```text
README.md
  12:5  error    broken link: ./missing.md  md/broken-link
  20:1  warning  missing diagram type: no diagram type declaration found  mermaid/missing-diagram-type

2 problem(s) (1 error(s), 1 warning(s))
```

`--format json` emits an ESLint-shaped array of per-file results,
including clean files, with severity 2 for errors and 1 for warnings:

```json
[
  {
    "filePath": "README.md",
    "messages": [
      {
        "ruleId": "md/broken-link",
        "severity": 2,
        "message": "broken link: ./missing.md",
        "line": 12,
        "column": 5
      }
    ],
    "errorCount": 1,
    "warningCount": 0
  }
]
```

`--format unix` emits one grep-friendly line per finding:
`path:line:column: message [Error/rule]`.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | no errors, warnings within `--max-warnings`, or `--report` |
| 1 | errors found, too many warnings, or an I/O error |
| 2 | usage error |

Errors always fail the run. Warnings fail only when they exceed
`--max-warnings <N>` (default: no limit). `--report` prints findings but
always exits 0.

## CI example

GitHub Actions annotates findings when a problem matcher is registered. A
ready-to-use matcher ships in
[.github/problem-matchers.json](.github/problem-matchers.json):

```yaml
- run: echo "::add-matcher::.github/problem-matchers.json"
- run: mdxgate --max-warnings 0 .
```

## Development

```sh
make check     # fmt, clippy, tests, and dogfooding
make coverage  # per-file coverage report, fails below 80% overall
make ci        # everything CI runs, including the release build
```

## Release

Releases are cut on demand from the
[release workflow](.github/workflows/release.yml) (Actions tab, `release`,
"Run workflow"):

1. Run the workflow: release-please opens a release PR that bumps
   `Cargo.toml`, `Cargo.lock`, and `CHANGELOG.md` according to the
   Conventional Commits on `main` (see [AGENTS.md](AGENTS.md)).
2. Review and merge the release PR.
3. Run the workflow again: it tags the release, builds binaries for Linux
   (x86_64, aarch64), macOS (x86_64, arm64), and Windows (x86_64), attaches
   them to the GitHub release, and publishes the crate to crates.io.

Publishing to crates.io requires a `CARGO_REGISTRY_TOKEN` secret on the
repository.

## License

Apache-2.0, see [LICENSE](LICENSE).
