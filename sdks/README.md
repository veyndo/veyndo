# Generated Veyndo clients

TypeScript (`typescript/`), Python (`python/`) and Rust (`rust/`) clients generated
from the component contracts in `../contracts/http`. Do not edit generated files;
run `python3 scripts/sdks/generate.py` from the repository root. Each folder has a
hand-written example (`examples/`) and smoke test.

Two folders are hand-written: `cli/` holds the [`veyndo` command-line client](../docs/cli.md) on top of the Rust
client, and `headless/` a small browser client for the operations of the business kernel.

Usage, coverage and limits: [docs/sdks.md](../docs/sdks.md).
