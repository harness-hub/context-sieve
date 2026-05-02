# context-sieve

`context-sieve` ranks and packs repository context for coding agents.

Core workflows:
- `rank`: score files from issue text, diff text, symbol graph, then apply git diff/blame/churn boosts.
- `pack`: greedy provider-aware packing (`openai`, `anthropic`, `gemini`) under token budget.
- `bundle`: write a single JSON artifact with rank + pack output.
- `preflight`: run rank+pack validations for IDE/CI checks.

Examples:

```bash
cargo run -- rank --repo . --issue tests/fixtures/issue.txt --diff tests/fixtures/change.diff

cargo run -- pack --repo . --issue tests/fixtures/issue.txt --diff tests/fixtures/change.diff --provider openai --budget 8000

cargo run -- bundle --repo . --issue tests/fixtures/issue.txt --diff tests/fixtures/change.diff --provider anthropic --budget 12000 --out /tmp/context-bundle.json

cargo run -- preflight --repo . --issue tests/fixtures/issue.txt --diff tests/fixtures/change.diff --provider gemini --budget 9000
```
