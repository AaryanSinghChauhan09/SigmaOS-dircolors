# AGENTS.md — SigmaOS-dircolors

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code (`#![forbid(unsafe_code)]`).
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.
- Fidelity target: byte-identical observable behaviour vs the reference
  tool where applicable.

## Component notes

- dircolors(1)-compatible LS_COLORS database generator — faithful port of
  GNU coreutils 9.4 dircolors.c (543 lines): getopt_long("bcp") glibc
  permutation engine, SHELL-syntax guessing (csh/tcsh basename),
  TERM/COLORTERM fnmatch(3) state machine (ST_GLOBAL/TERMNO/TERMSURE/
  TERMYES), slack→ls code table, shell-escape LS_COLORS quoting
  (append_quoted/append_entry), compiled-in G_line database (dcgen
  output, 236 entries), --print-ls-colors ESC output, mutual-exclusion
  and extra-operand diagnostics, GNU 9.4 help/version text.
  Differential-verified vs GNU 9.4: ~140-case matrix (options,
  permutations, env/filter fuzz, file/stdin/error paths) — zero diffs.

## Repository Skill

- Read `.agents/skills/sigmaos-dircolors-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
