# Loss Types

The `Loss` trait is what makes `Imperfect` more than a three-variant enum. It measures what didn't survive a transformation and accumulates that measurement through a pipeline.

## The `Loss` trait

```rust
pub trait Loss: Clone + Default {
    fn zero() -> Self;
    fn total() -> Self;
    fn is_zero(&self) -> bool;
    fn combine(self, other: Self) -> Self;
}
```

`Loss` is a monoid with an absorbing element:

- **`zero()`** — the identity. No loss occurred. `combine(zero(), x) == x`.
- **`total()`** — the annihilator. The transformation destroyed everything. `total()` is **never** `is_zero()`: a total loss never reads as no loss. Callers can check `is_err()` to distinguish failure from partial.
- **`is_zero()`** — test whether this loss is lossless.
- **`combine()`** — accumulate two losses. Must be associative: `a.combine(b).combine(c) == a.combine(b.combine(c))`.

`tests/loss_laws.rs` runs these laws on every `Loss` impl terni ships, and a source scan fails the tests if an impl in `src/` is not on its list.

**Important:** `.loss()` on a `Failure(E, L)` returns the *carried* loss — the cost accumulated before the failure — not `L::total()`. If you need total loss, call `L::total()` directly. The carried loss is information you can't reconstruct from the type alone.

## No number without its ruler

Since 0.8, a loss never carries a bare number (standing order 002: no number without its ruler; no number as a gate). There are two shapes:

- **Read:** [`Readings<V, R>`](https://docs.rs/terni/latest/terni/struct.Readings.html) keeps each value with the ruler `R` it was taken in (the metric, the threshold, the horizon, and who chose them). terni keeps `R` generic.
- **Located:** [`Located<C>`](https://docs.rs/terni/latest/terni/struct.Located.html) keeps the items that locate what was lost, plus a flag for "everything".

**Losses are joined, never netted.** `combine` is a union. It never adds two values, not even under one ruler: an event is not a gauge. A sum under one ruler is a derived read you ask for by name, and it is `None` when the readings mix rulers:

```rust
use terni::{Loss, Readings};

let r = Readings::one(2, "bits").combine(Readings::one(3, "bits"));
assert_eq!(r.len(), 2);                      // joined, not netted
assert_eq!(r.sum_under(&"bits"), Some(5));   // a sum only when asked

let mixed = r.combine(Readings::one(1, "nats"));
assert_eq!(mixed.sum_under(&"bits"), None);  // never across rulers
```

## `ConvergenceLoss`

Distance to crystal, under the criterion that says what "crystal" is.

**Domain:** Iterative refinement — optimization loops, numerical solvers, consensus protocols.

**Combine semantics:** union of `(steps, criterion)` readings. The furthest from crystal under one criterion is derived by `steps_under(criterion)`; it is `None` when the readings name different criteria (7 steps to a fixed point and 3 steps to `delta < 1e-9` are not one distance).

```rust
use terni::{Imperfect, ConvergenceLoss};

// Solver ran but didn't fully converge
let step1 = Imperfect::<f64, String, ConvergenceLoss>::Partial(3.14, ConvergenceLoss::new(5, "fixed point"));

// Another step, closer to convergence
let result = step1.eh(|v| Imperfect::Partial(v * 2.0, ConvergenceLoss::new(2, "fixed point")));

// Both readings are kept; the furthest under "fixed point" is 5
assert_eq!(result.loss().readings().len(), 2);
assert_eq!(result.loss().steps_under("fixed point"), Some(5));
```

**`zero()`** — no reading. A reading of 0 steps is also `is_zero()`, and keeps its criterion.
**`total()`** — never crystallizes, under any criterion.

## `ApertureLoss`

Which dimensions were dark during observation, under the dimension count they were observed in.

**Domain:** Partial observation — sensor arrays, feature extraction, dimensionality reduction.

**Combine semantics:** union of dark dimensions under each `total_dims`; observations under different counts stay apart. `aperture()` is derived from the union (never stored, never maxed) and is `None` across counts.

```rust
use terni::{Imperfect, ApertureLoss};

// Observed 8 of 10 dimensions — dims 2 and 7 were dark
let step1 = Imperfect::<Vec<f64>, String, ApertureLoss>::Partial(
    vec![1.0; 8],
    ApertureLoss::new(vec![2, 7], 10),
);

// Another observation missed dim 4
let result = step1.eh(|v| Imperfect::Partial(v, ApertureLoss::new(vec![4], 10)));

// Union: dims [2, 4, 7] of 10 now dark
assert_eq!(result.loss().dark_dims_under(10), Some(vec![2, 4, 7]));
assert_eq!(result.loss().aperture(), Some(0.3));
```

**`zero()`** — nothing observed dark; `aperture()` is `Some(0.0)`.
**`total()`** — everything dark; `aperture()` is `Some(1.0)`.

## `RoutingLoss`

Decision uncertainty at a routing point, under the source of the routing distribution. Each reading is a `Route { entropy, runner_up_gap }`.

**Domain:** Model routing, classifier ensembles, A/B decisions — anywhere a choice was made under uncertainty.

**Combine semantics:** union of readings. The most uncertain under one source is derived: `entropy_under(source)` (the highest entropy) and `runner_up_gap_under(source)` (the tightest race), `None` across sources.

```rust
use terni::{Imperfect, RoutingLoss};

// Routed to model A with moderate confidence
let step1 = Imperfect::<String, String, RoutingLoss>::Partial(
    "response_a".into(),
    RoutingLoss::new(0.8, 0.3, "router-v2"),  // 0.8 bits entropy, 30% gap
);

// Second routing, higher confidence
let result = step1.eh(|v| Imperfect::Partial(v, RoutingLoss::new(0.2, 0.7, "router-v2")));

assert_eq!(result.loss().entropy_under("router-v2"), Some(0.8));
assert_eq!(result.loss().runner_up_gap_under("router-v2"), Some(0.3));
```

**`zero()`** — no reading. A reading of one model at 100% (entropy 0, gap 1) is also `is_zero()`.
**`total()`** — undecidable, under any source.

## Located losses

Track *what* was lost, not just *how much*. `Located<C>` works for any `C: Items`:

| `C` | `combine` | `zero()` | `total()` |
|-----|-----------|----------|-----------|
| `Vec<T: Clone>` | append | no item | everything (`is_all()`) |
| `HashSet<T: Eq + Hash + Clone>` | union | no item | everything |
| `BTreeSet<T: Ord + Clone>` | union | no item | everything |
| `String` | join with `"; "` | no item | everything |

`total()` absorbs: anything combined with "everything" is everything. Implement `Items` for your own collection to use it in `Located`.

```rust
use terni::{Imperfect, Located, Loss};

let i: Imperfect<i32, &str, Located<Vec<&str>>> =
    Imperfect::Partial(1, Located::new(vec!["dim_3 dark"]));
assert_eq!(i.loss().items(), &vec!["dim_3 dark"]);
assert!(!Located::<Vec<&str>>::total().is_zero());
```

terni ships no `Loss` for `usize`, `u64` or `f64`, nor for a bare `Vec`, `HashSet`, `BTreeSet` or `String` (their `total()` was their `zero()`).

### Tuple combinator

`(A, B)` where both `A: Loss` and `B: Loss` composes two loss dimensions independently. Each component combines, zeros, and totals on its own.

```rust
use terni::{Imperfect, ConvergenceLoss, RoutingLoss};

type PipelineLoss = (ConvergenceLoss, RoutingLoss);

let result: Imperfect<i32, String, PipelineLoss> = Imperfect::Partial(
    42,
    (ConvergenceLoss::new(3, "fixed point"), RoutingLoss::new(0.5, 0.2, "router-v2")),
);
```

See the [flight recorder guide](flight-recorder.md) for more composition patterns.

## Implementing your own Loss type

Implement `Loss` for any domain-specific measurement. The requirements: `Clone + Default`, the four trait methods, `combine` associative, and `total()` never `is_zero()`. Keep the ruler with every number; the simplest way is to wrap `Readings`.

```rust
use std::time::Duration;
use terni::{Imperfect, Loss, Readings};

/// Latency, each reading under the clock that took it.
#[derive(Clone, Debug, PartialEq, Default)]
struct LatencyLoss(Readings<Duration, &'static str>);

impl Loss for LatencyLoss {
    fn zero() -> Self { LatencyLoss(Readings::zero()) }
    fn total() -> Self { LatencyLoss(Readings::total()) }
    fn is_zero(&self) -> bool { self.0.is_zero() }
    fn combine(self, other: Self) -> Self { LatencyLoss(self.0.combine(other.0)) }
}

let result = Imperfect::<String, String, LatencyLoss>::Partial(
    "data".into(),
    LatencyLoss(Readings::one(Duration::from_millis(50), "monotonic")),
).eh(|v| Imperfect::Partial(
    v,
    LatencyLoss(Readings::one(Duration::from_millis(30), "monotonic")),
));

// Two readings; their sum is asked for by name, under one clock.
assert_eq!(result.loss().0.sum_under(&"monotonic"), Some(Duration::from_millis(80)));
```

Choose what `combine` keeps carefully, and keep it a union. Derived magnitudes (a sum, a max, a fraction) are reads under one ruler, asked for by name.

[Back to README](../README.md) · [Pipeline →](pipeline.md)
