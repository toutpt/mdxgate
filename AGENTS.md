# AGENTS.md

Rules for everyone (humans and agents) working in this repository:

- **No comments in the code.** Do not write `//`, `///`, or `//!` comments in
  source or test files. Code must be self-explanatory through naming and
  structure.
- **No file over 300 LOC.** No file in the repository may exceed 300 lines.
  Split large files into smaller modules instead of letting them grow.
- **Unit tests with every feature and fix.** Every feature and every fix must
  come with unit tests in the same change.
- **Over 80% coverage on modified files.** Unit test coverage must stay above
  80% on every modified file. Measure with `make coverage` (per-file table,
  fails below 80% overall) and add tests for any modified file that falls
  below the threshold.
