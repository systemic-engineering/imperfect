# Coverage: every line, or a named skip

*terni, 2026-12-03. Check: `checks.coverage` (the gate), `checks.coverage-skips` (the filter on its fixtures). Filter: `nix/coverage-skips.sh`; its test: `nix/coverage-skips-test.sh`; fixtures: `nix/coverage-fixtures/`. Run both: `just coverage`.*

## The rule

Every line under `src/` is covered. A line no test reaches gets a new test, is made unrepresentable, or is skipped by a marker in the source that says **why** and in **which category**. Leaving it uncovered fails the check, by `file:line`.

No number gates this. The 99% that CI ran until 2026-12-03 (`cargo llvm-cov --fail-under-lines 99`, red since 2026-11-02 at about 97.4%) was a scalar gate: standing-002, rule 3 ("no number as a gate"), and a bound one could tune (rule 5, "a bound is never tuned to make a measurement pass"). The gate now is the list: every instrumented line either ran or is named in the ledger. The counts the check prints are labels ("by lcov DA records"), never thresholds.

## Markers

```rust
// coverage: skip(<category>: <reason>)
the_one_line_skipped();

// coverage: skip-start(<category>: <reason>)
fn every_line_up_to_the_end_marker() {}
// coverage: skip-end
```

- `<category>` is `unreachable` (the types or the construction exclude it), `environment` (only an environment the tests can't have reaches it) or `feature` (only a feature set the run doesn't build reaches it).
- `<reason>` says why no test reaches the code. It is required.
- A marker is a comment on its own line. Never put one inside a block no test enters: llvm-cov counts every line of a zero-count region, the comment too. Put it before a whole match arm, or around a whole `fn` reached from a line that runs.
- A skip over a line that ran, or over no instrumented line, is stale and fails.

## The run

`checks.coverage` runs every test once, instrumented, with `--all-features` (terni's features are additive, so every line compiles), through nixpkgs' rustPlatform and the committed `Cargo.lock`: `cargo llvm-cov --offline --locked --all-features --remap-path-prefix --lcov`. `nix/coverage-skips.sh` reads that lcov over `src/`. `$out/skips.txt` is the ledger (one line per skip: `file:lines`, the count, the category, the reason); `$out/summary.txt` is the verdict.

The filter is a copy of prism's (`nix/coverage-skips.sh`, prism `f5d3c74`; prism's `docs/spec/coverage.md` has the full rules). terni depends on nothing of prism's; a fix to one belongs in both.

## Where terni stands

At `aea7681` (0.8.0), 52 of the run's lines under `src/` were neither executed nor skipped (MEASURED, `nix build .#checks.aarch64-darwin.coverage`, all features; the 59 counted earlier were CI's default-feature run). All 52 closed without a skip:

- **Tests.** `expect`, `unwrap`, `expect_err`, `unwrap_err` (each arm, panics pinned by message); `RoutingLoss`'s `Display` passing a writer's error on; `accumulate` of Partial then Success; `OpacityMap`'s accessors and `Index`; `opacities` and `is_opaque_at` on `Clear`; Mandelbrot precision running out inside the step (an exact simulation found the `c`); the law helpers refusing orders that are not transitive (rock, paper, scissors kinds; address orders with one pair bent), for the round trip, the view and associativity, and the twist law's mismatched arms.
- **Test code no passing run reaches, rewritten.** Four `eh!` tests carried `recover` bodies that must never run. Each now calls one of two shared `eh!` helpers, whose `recover` body runs in a sibling test on a Partial, so the never-run branch is code that runs.
- **Merged.** `darkness_laws` checked "the kept parts depend on order or grouping" and "what shows depends on order or grouping" separately, though the docs name them as one view law. No deterministic impl reached the first check alone (an exhaustive search over non-transitive address orders: 4 addresses with sequences up to 6 long, 5 distinct addresses in every order; each broke an earlier law first). The two are one check now, named "view: depends only on the parts". The Ok/Err split is unchanged.

Skips: none.
