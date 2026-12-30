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
- **Conventional Commits for every commit.** Commit messages must follow
  https://www.conventionalcommits.org: `type(scope): summary` in imperative
  mood, with `type` one of `feat`, `fix`, `docs`, `refactor`, `test`, `chore`,
  `ci`. Mark breaking changes with `!` (e.g. `feat!: ...`) or a
  `BREAKING CHANGE:` footer. Commit messages drive version bumps and the
  changelog: `feat` means a user-visible feature, `fix` a user-visible bug
  fix, anything else must not bump the version.
- **Pin GitHub Actions to full commit SHAs.** Every `uses:` step in workflow
  files must reference a full-length commit SHA, with the version kept in a
  trailing comment (e.g.
  `uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4.4.0`).
  Never use branch or tag refs like `@v4` or `@stable`. Update the SHA
  deliberately, as its own commit, when upgrading an action.
