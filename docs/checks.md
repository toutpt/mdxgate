# Check reference

## Inputs

`mdxgate [OPTIONS] [PATH]...` checks each path:

- A directory is searched recursively for `.md`, `.mmd`, and `.mermaid`
  files (case-insensitive). Hidden files and directories (names starting
  with a dot) are skipped, as are paths matched by `.gitignore` files.
  When the starting directory is inside a git repository (a `.git` entry
  is found walking upward), `.gitignore` files are loaded from the
  repository root down through the starting directory, so ancestor rules
  apply even when scanning a subdirectory. During traversal, each
  directory's own `.gitignore` is loaded at its level, and deeper patterns
  override shallower ones. Supported syntax: `name` (matches the basename
  at any depth), `name/` (directories only), `/name` (anchored to the
  `.gitignore` location), `*.ext` (glob within a segment), `**/name`
  (across segments), `name/**` (all descendants, but not the directory
  itself), and `!name` (negation, last match wins). Unanchored patterns
  without a slash match only the entry's basename, so negating a directory
  name does not re-include its contents. Consistent with git, a file
  cannot be re-included if its parent directory is excluded. Symlinked
  `.gitignore` files are not followed. Explicitly passed file paths are
  always checked, even inside gitignored directories. Results are sorted
  so output is deterministic.
- A `.md` file gets link, box-art, and mermaid block checks.
- A `.mmd` or `.mermaid` file (case-insensitive) is linted as a raw
  mermaid diagram.
- `--stdin` (alias `-`) reads stdin and sniffs the content: input with a
  mermaid code fence is treated as Markdown, input starting with a known
  diagram declaration or containing an arrow is treated as a raw diagram,
  anything else is treated as Markdown. `--stdin-filename <path>` names
  the input, which sets the displayed path and the base directory used to
  resolve relative links.
- With no path and no `--stdin`, the current directory is checked.
- `--ignore-pattern <glob>` skips matching files (repeatable). `*` and
  `?` match within a path segment, `**` matches across segments. Patterns
  are matched against the path as given and relative to the current
  directory.

Content inside fenced code blocks and inline code spans is never flagged,
so examples are safe to document.

## Rules

### md/broken-link (error)

Inline links, images, and reference definitions are resolved relative to
the file that contains them. A target is reported when the destination
does not exist:

```text
see [the guide](./docs/guide.md)
```

reports, when `docs/guide.md` is missing:

```text
readme.md
  1:5  error    broken link: ./docs/guide.md  md/broken-link
```

The following targets are always skipped:

- external URLs with a scheme (`https:`, `http:`, `mailto:`, and so on)
- protocol-relative URLs (`//example.com`)
- pure anchors (`#section`)
- absolute paths (`/docs/guide.md`)

Fragments and queries are stripped before resolving, so `guide.md#top`
checks the file `guide.md`.

### md/box-art (error)

Lines containing Unicode box-drawing characters (U+2500 to U+257F) or
ASCII boxes are reported:

```text
+---+---+
| a | b |
+---+---+
```

Replace them with a mermaid diagram.

### mermaid/missing-diagram-type (warning)

The first non-empty line of a block must declare a known diagram type.
This is valid:

```text
graph TD
  A --> B
```

while this reports a warning:

```text
A --> B
```

Recognized declarations: flowchart, graph, sequenceDiagram, classDiagram,
classDiagram-v2, stateDiagram, stateDiagram-v2, erDiagram, journey, gantt,
pie, quadrantChart, requirementDiagram, gitGraph, mindmap, timeline,
sankey-beta, xychart-beta, block-beta, packet-beta, kanban,
architecture-beta, radar-beta, treemap-beta, and the C4 diagrams
(C4Context, C4Container, C4Component, C4Dynamic, C4Deployment).

### mermaid/unbalanced-brackets (warning)

Brackets must balance across the block. Brackets inside double quotes are
ignored, so labels may contain them:

```mermaid
flowchart TD
    A["input (raw)"] --> B{valid?}
    B -->|yes| C["done [ok]"]
```

The warning points at the offending bracket: the mismatched closer, or the
last unclosed opener.

### mermaid/empty-diagram (warning)

A block with no content reports an empty diagram warning.

## Output formats

`--format <fmt>` (alias `-f`) selects the report format:

- `stylish` (default): findings grouped by file, as shown above.
- `json`: an ESLint-shaped array of per-file results, including clean
  files, with `filePath`, `messages` (`ruleId`, `severity`, `message`,
  `line`, `column`), `errorCount`, and `warningCount`. Severity is 2 for
  errors and 1 for warnings, following the ESLint convention.
- `unix`: one line per finding, `path:line:column: message [Error/rule]`,
  grep-friendly.

`--output-file <path>` (alias `-o`) writes the report to a file instead
of stdout. `--quiet` reports errors only: warnings are removed from the
output, the counts, and the exit code computation.

## Output format

Findings are printed ESLint-style, grouped by file:

```text
docs/guide.md
  3:5  error    broken link: ./missing.md  md/broken-link
  9:1  warning  missing diagram type: no diagram type declaration found  mermaid/missing-diagram-type

2 problem(s) (1 error(s), 1 warning(s))
```

- The first line of a group is the file path, without leading whitespace.
- Each finding line is indented: `line:column`, severity (`error` or
  `warning`), message, then the rule id.
- The summary line counts problems, errors, and warnings.
- A clean run prints nothing.

## Exit codes

- 0: no errors, warnings within `--max-warnings`, or `--report` was passed
- 1: at least one error, warnings above `--max-warnings <N>`, or an I/O
  error
- 2: usage error

Errors always fail the run. Warnings fail only above `--max-warnings <N>`
(default: no limit). `--report` prints findings but always exits 0.

## GitHub Actions annotations

Register the bundled problem matcher before running mdxgate:

```yaml
- run: echo "::add-matcher::.github/problem-matchers.json"
- run: mdxgate --max-warnings 0 .
```

Findings then appear as annotations on pull requests and in the workflow
log. The matcher reads the file header lines and the indented
`line:column severity message rule` finding lines.

## Limitations

- The mermaid linter is heuristic, not a full parser: it catches missing
  declarations and unbalanced brackets, not every syntax error. Use the
  official mermaid tooling when you need full validation.
- External URLs are never fetched; only relative destinations are resolved
  on disk.
- Reference-style usages are checked where the definition lives, not at
  each usage site.
- stdin sniffing is a heuristic; pass explicit file paths when ambiguity
  matters.
