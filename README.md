# context-sieve

Give coding agents less noise and more signal by ranking and packing only the repo files that matter.

![context-sieve CLI walkthrough (placeholder)](./docs/context-sieve-demo.gif)

## Why

Most agent failures start with context overload: too many files, weak relevance, wasted tokens. `context-sieve` fixes that by scoring files against issue + diff intent, boosting with git signals, and packing the highest-value context into a strict token budget.

## Install

```bash
# from repo root
cargo install --path .
```

```bash
# or build a local binary
cargo build --release
./target/release/context-sieve --help
```

## Quickstart

Copy-paste from repo root:

```bash
cargo run -- rank --repo . --issue tests/fixtures/issue.txt --diff tests/fixtures/change.diff
cargo run -- pack --repo . --issue tests/fixtures/issue.txt --diff tests/fixtures/change.diff --provider openai --budget 8000
cargo run -- bundle --repo . --issue tests/fixtures/issue.txt --diff tests/fixtures/change.diff --provider anthropic --budget 12000 --out /tmp/context-bundle.json
cargo run -- preflight --repo . --issue tests/fixtures/issue.txt --diff tests/fixtures/change.diff --provider gemini --budget 9000
```

You get JSON output for each command, plus a bundle artifact at `/tmp/context-bundle.json`.

## Features

- Relevance ranking from issue text + diff text term overlap.
- Symbol-aware scoring to connect code entities mentioned in problem context.
- Git-signal boosts (changed files, recent churn, ownership distribution).
- Provider-aware packing for `openai`, `anthropic`, and `gemini`.
- Budgeted context packing with token estimates and truncation when needed.
- JSON-first CLI responses for easy piping into CI, hooks, and agent tooling.
- Preflight checks that fail fast on invalid provider/budget or empty packed output.

## Examples

`rank`:

```bash
cargo run -- rank --repo . --issue tests/fixtures/issue.txt --diff tests/fixtures/change.diff
```

Returns ranked files with component scores (`issue_score`, `diff_score`, `symbol_score`, `git_score`) and human-readable reasons.

`pack`:

```bash
cargo run -- pack --repo . --issue tests/fixtures/issue.txt --diff tests/fixtures/change.diff --provider openai --budget 8000
```

Returns packed file entries with estimated token usage, plus dropped-file reasons when budget runs out.

`bundle`:

```bash
cargo run -- bundle --repo . --issue tests/fixtures/issue.txt --diff tests/fixtures/change.diff --provider anthropic --budget 12000 --out /tmp/context-bundle.json
```

Writes one JSON artifact containing both rank and pack outputs for downstream automation.

`preflight`:

```bash
cargo run -- preflight --repo . --issue tests/fixtures/issue.txt --diff tests/fixtures/change.diff --provider gemini --budget 9000
```

Validates end-to-end rank+pack readiness and returns a compact JSON health signal (`ok`, tokens used, packed entry count).

## Roadmap

- Better structure-aware chunking so packed snippets preserve semantic boundaries.
- Optional include/exclude path filters for repo-specific context policies.
- Richer provider profiles with model-specific overhead defaults.
- Streaming output mode for long-running context builds in CI.

## Contributing

1. Fork and create a branch.
2. Make your change.
3. Run `cargo test`.
4. Open a PR with a clear before/after description.

## License

MIT. See [LICENSE](LICENSE).
