# Check reference

## md check

Usage: `mdxgate md check <PATH>...`

Files are checked line by line. Content inside fenced code blocks and
inline code spans is never flagged, so examples are safe to document.

### Broken relative links

Inline links, images, and reference definitions are resolved relative to
the file that contains them. A target is reported when the destination
does not exist:

```text
see [the guide](./docs/guide.md)
```

reports, when `docs/guide.md` is missing:

```text
readme.md: line 1: broken link: ./docs/guide.md
```

The following targets are always skipped:

- external URLs with a scheme (`https:`, `http:`, `mailto:`, and so on)
- protocol-relative URLs (`//example.com`)
- pure anchors (`#section`)
- absolute paths (`/docs/guide.md`)

Fragments and queries are stripped before resolving, so `guide.md#top`
checks the file `guide.md`.

### Box-art diagrams

Lines containing Unicode box-drawing characters (U+2500 to U+257F) or
ASCII boxes are reported:

```text
+---+---+
| a | b |
+---+---+
```

```text
readme.md: line 1: box-art diagram: use a mermaid diagram instead
```

Replace them with a mermaid diagram.

### Directory recursion

Directories are searched recursively for `.md` files. Hidden files and
directories (names starting with a dot) are skipped. Results are sorted so
output is deterministic.

## mermaid validate

Usage: `mdxgate mermaid validate [OPTIONS] [FILE]`

Lints Mermaid diagrams from the two official ways of writing them:

- **Markdown**: every fenced `mermaid` code block in the file is linted.
  When no file is given, stdin is read; input containing code fences is
  treated as Markdown, so fenced mermaid blocks are linted and other
  content is ignored.
- **Standalone diagram files**: a file with the `.mmd` or `.mermaid`
  extension (case-insensitive) is linted as raw diagram text, as are
  stdin inputs without any code fence. The whole input is treated as a
  single diagram, with lines numbered from 1.

Warnings are advisory and exit 0; pass `--strict` to exit 1 on any
warning.

### Missing diagram type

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

```text
WARNING line 1: missing diagram type: no diagram type declaration found
  Fix: start with flowchart, sequenceDiagram, etc.
```

Recognized declarations: flowchart, graph, sequenceDiagram, classDiagram,
classDiagram-v2, stateDiagram, stateDiagram-v2, erDiagram, journey, gantt,
pie, quadrantChart, requirementDiagram, gitGraph, mindmap, timeline,
sankey-beta, xychart-beta, block-beta, packet-beta, kanban,
architecture-beta, radar-beta, treemap-beta, and the C4 diagrams
(C4Context, C4Container, C4Component, C4Dynamic, C4Deployment).

### Unbalanced brackets

Brackets must balance across the block. Brackets inside double quotes are
ignored, so labels may contain them:

```mermaid
flowchart TD
    A["input (raw)"] --> B{valid?}
    B -->|yes| C["done [ok]"]
```

An unclosed bracket reports:

```text
WARNING line 1: unbalanced brackets in diagram
  Fix: close every opened bracket, or wrap labels containing brackets in double quotes
```

### Empty blocks

A block with no content reports an `empty diagram` warning.

## Limitations

- The mermaid linter is heuristic, not a full parser: it catches missing
  declarations and unbalanced brackets, not every syntax error. Use the
  official mermaid tooling when you need full validation.
- `md check` does not fetch external URLs; only relative destinations are
  resolved on disk.
- Reference-style usages are checked where the definition lives, not at
  each usage site.
