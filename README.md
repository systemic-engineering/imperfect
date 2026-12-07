# terni

> I wanna thank Brene Brown for her work.

Ternary error handling for Rust. Because computation is not binary.

[![crates.io](https://img.shields.io/crates/v/terni.svg)](https://crates.io/crates/terni)
[![docs.rs](https://docs.rs/terni/badge.svg)](https://docs.rs/terni)
[![license](https://img.shields.io/crates/l/terni.svg)](https://github.com/systemic-engineering/prism/blob/main/imperfect/LICENSE)

**The cost of honesty is 0.65 nanoseconds per step, only when there's something to be honest about. Otherwise: zero.**

## `eh`

The type. Three states instead of two.

```rust
use terni::{Imperfect, ConvergenceLoss};

let perfect: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(42);
let lossy = Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"));
let failed: Imperfect<u32, String, ConvergenceLoss> = Imperfect::False("gone".into(), ConvergenceLoss::new(0, "fixed point"));
let costly_failure: Imperfect<u32, String, ConvergenceLoss> = Imperfect::False("gone".into(), ConvergenceLoss::new(5, "fixed point"));

assert!(perfect.is_ok());
assert!(lossy.is_maybe());
assert!(failed.is_err());
// False carries accumulated loss — the cost of getting here:
assert_eq!(costly_failure.loss().steps_under("fixed point"), Some(5));
```

`False(E, L)` carries the accumulated loss from before the failure. The loss tells you what it cost to arrive here. If you need to distinguish "failed immediately" from "failed after expensive work," the carried loss is that information.

[`Loss`](https://docs.rs/terni/latest/terni/trait.Loss.html) measures what didn't survive. It's a monoid: `zero()` identity, `combine` associative, `total()` absorbing, and `total()` is never `is_zero()`.

No number without its ruler: a loss never carries a bare number. Losses are joined (`combine` is a union), never netted.
- **`Readings<V, R>`** — values, each under its ruler `R`. `sum_under(&ruler)` is an explicit sum, `None` across rulers.
- **`Located<C>`** — the items that locate what was lost (`Vec`, `HashSet`, `BTreeSet`, `String`), plus "everything" as `total()`.
- **`ConvergenceLoss`** — distance to crystal, under its criterion. `steps_under(criterion)`.
- **`ApertureLoss`** — dark dimensions, under their dimension count. `aperture()` derived from the union.
- **`RoutingLoss`** — decision entropy, under the distribution's source. `entropy_under(source)`.

### Migration from `Result`

| Result           | terni                       |                |
|------------------|-----------------------------|----------------|
| `Ok(v)`          | `Imperfect::True(v)`     | same           |
| `Err(e)`         | `Imperfect::False(e, l)`  | same           |
|                  | `Imperfect::Maybe(v, l)`  | **new**        |
|                  | `Imperfect::False(e, l)`  | **honest**     |

The two empty cells on the left are the argument. `Result` doesn't have a row for partial success or honest failure. That's why terni exists.

### Constructors

Four ways to build an `Imperfect`:

```rust
use terni::{Imperfect, ConvergenceLoss};

let a = Imperfect::<i32, String, ConvergenceLoss>::r#true(42);
let b = Imperfect::<i32, String, ConvergenceLoss>::maybe(42, ConvergenceLoss::new(3, "fixed point"));
let c = Imperfect::<i32, String, ConvergenceLoss>::r#false("gone".into());
let d = Imperfect::<i32, String, ConvergenceLoss>::false_with_loss("gone".into(), ConvergenceLoss::new(5, "fixed point"));
```

`.failure()` carries zero loss. `.failure_with_loss()` carries accumulated loss from prior steps.

[Loss types in depth →](docs/loss-types.md) · [Full migration guide →](docs/migration.md)

## `eh!`

The bind. Chain operations, accumulate loss.

```rust
use terni::{Imperfect, ConvergenceLoss};

let result = Imperfect::<i32, String, ConvergenceLoss>::True(1)
    .eh(|x| Imperfect::True(x * 2))
    .eh(|x| Imperfect::Maybe(x + 1, ConvergenceLoss::new(3, "fixed point")));

assert_eq!(result.ok(), Some(3));
assert!(result.is_maybe());
```

Recovery from failure carries the cost:

```rust
use terni::{Imperfect, ConvergenceLoss};

let result = Imperfect::<i32, String, ConvergenceLoss>::True(1)
    .eh(|x| Imperfect::Maybe(x * 2, ConvergenceLoss::new(3, "fixed point")))
    .eh(|_| Imperfect::<i32, String, ConvergenceLoss>::False("broke".into(), ConvergenceLoss::new(2, "fixed point")))
    .recover(|_e| Imperfect::True(0));

// Recovery from False always produces Maybe — the failure was real
assert!(result.is_maybe());
assert_eq!(result.ok(), Some(0));
```

For explicit context with loss accumulation:

```rust
use terni::{Imperfect, Eh, ConvergenceLoss};

let mut eh = Eh::new();
let a = eh.eh(Imperfect::<i32, String, ConvergenceLoss>::True(1)).unwrap();
let b = eh.eh(Imperfect::<_, String, _>::Maybe(a + 1, ConvergenceLoss::new(5, "fixed point"))).unwrap();
let result: Imperfect<i32, String, ConvergenceLoss> = eh.finish(b);

assert!(result.is_maybe());
```

`.imp()` and `.tri()` are aliases for `.eh()` — same bind, different name. Use whichever reads best in your code.

[Pipeline guide →](docs/pipeline.md) · [Context guide →](docs/context.md)

## `eh?`

The `eh!` macro tries extra hard to recover meaning at the boundary. Roll+Loss.

10+ **True.** 7-9 **Maybe** with a cost. 6- **False.**

For real this time.

```rust
use terni::{eh, Imperfect, ConvergenceLoss};

fn process(input: i32) -> Imperfect<i32, String, ConvergenceLoss> {
    eh! {
        let a = step_one(input)?;
        let b = step_two(a)?;
        b + 1
    }
}

fn step_one(x: i32) -> Imperfect<i32, String, ConvergenceLoss> {
    Imperfect::Maybe(x * 2, ConvergenceLoss::new(1, "fixed point"))
}

fn step_two(x: i32) -> Imperfect<i32, String, ConvergenceLoss> {
    Imperfect::True(x + 10)
}

let result = process(5);
assert!(result.is_maybe());
assert_eq!(result.loss().steps_under("fixed point"), Some(1));
assert_eq!(result.ok(), Some(21));
```

Plain `?` on `Imperfect`. Loss accumulates implicitly. No context variable. No `.eh()` calls.

The macro rewrites `expr?` to route through an `IntoEh` trait, which handles both `Imperfect` (accumulates loss) and `Result` (passes through). Mix them freely inside an `eh!` block.

Add `recover` and `rescue` branches for the full PbtA model:

```rust
use terni::{eh, Imperfect, ConvergenceLoss};

fn full_pbta(input: i32) -> Imperfect<i32, String, ConvergenceLoss> {
    eh! {
        let a = step_one(input)?;
        step_two(a)

        // 7-9: you got it, it cost something
        recover |value, loss| {
            adjust(value, &loss)
        }

        // 6-: the MC makes a move
        rescue |error| {
            fallback(error)
        }
    }
}

// 10+: clean hit. no handler needed.
# fn step_one(x: i32) -> Imperfect<i32, String, ConvergenceLoss> { Imperfect::True(x) }
# fn step_two(x: i32) -> Imperfect<i32, String, ConvergenceLoss> { Imperfect::True(x) }
# fn adjust(v: i32, _l: &ConvergenceLoss) -> i32 { v }
# fn fallback(_e: String) -> i32 { 0 }
```

Both branches are optional and independent. `recover` handles Maybe (value came through, something was lost — transforms the value, loss stays). `rescue` handles False (nothing survived — brings back a value, accumulated loss carries). Without either, behavior is unchanged.

`return` inside `eh!` returns from the block, not the enclosing function. Use `?` for early exit.

[Macro guide ->](docs/macro.md)

## Precedence

`eh!` short-circuits: a `False` hides any later `Maybe`, even one carrying something the caller knows about. When several results already exist and you need to choose which one is visible, `join_with` collects all of them under an order **you** supply. terni has no default order.

```rust
use terni::{join_with, Imperfect, Located, Outranks, Precedence};

type Marks = Located<Vec<&'static str>>;

/// Signed: a known twist outranks received darkness.
struct TwistFirst;
impl Precedence<&'static str, Marks> for TwistFirst {
    fn known_twist(&self, loss: &Marks) -> bool { loss.items().contains(&"twist") }
    fn outranks(&self, _darkness: &&'static str) -> Outranks { Outranks::Twist }
}

let parts: Vec<Imperfect<i32, &'static str, Marks>> = vec![
    Imperfect::False("dark", Located::new(vec!["dark"])),
    Imperfect::Maybe(7, Located::new(vec!["twist"])),
];

// The twist shows. The darkness stays in the loss.
assert_eq!(join_with(&TwistFirst, parts), Imperfect::Maybe(vec![7], Located::new(vec!["dark", "twist"])));
```

The order decides only what's visible. Under any order, the combined loss is the `combine` of every part's loss. terni ships no `Precedence` implementation, no `Default`, and no blanket impl, so a join without a signed order doesn't compile.

[Precedence guide →](docs/precedence.md)

## More

- [Macro](docs/macro.md) — `eh!` block macro, `IntoEh` trait, how it works
- [Loss types](docs/loss-types.md) — the `Loss` trait, shipped types, stdlib impls, custom implementations
- [Pipeline](docs/pipeline.md) — `.eh()` bind in depth, loss accumulation rules
- [Context](docs/context.md) — `Eh` struct, mixing `Imperfect` and `Result`
- [Terni-functor](docs/terni-functor.md) — the math behind `.eh()`
- [Migration](docs/migration.md) — moving from `Result<T, E>` to `Imperfect<T, E, L>`
- [Precedence](docs/precedence.md) — `join_with`: collect results under a signed order, no default
- [Flight recorder](docs/flight-recorder.md) — `False(E, L)` as production telemetry, not stack traces
- [Benchmarks](docs/benchmarks.md) — 0.65 ns per honest step, zero on the success path

## See it in action

- **[prism-core](https://github.com/systemic-engineering/prism/tree/main/core)** — spectral optics pipeline. Uses `Imperfect` as the value carrier inside `Beam`, with a custom `ScalarLoss` type for eigenvalue decomposition (a bare `f64`; it moves to a loss that names its ruler with terni 0.8). 182 tests.

## License

Apache-2.0
