# Pipeline

The `.eh()` method is the terni-functor bind. It chains operations and accumulates loss through the middle state.

## The bind

```rust
pub fn eh<U>(self, f: impl FnOnce(T) -> Imperfect<U, E, L>) -> Imperfect<U, E, L>
```

Takes a function from `T` to `Imperfect<U, E, L>`. Returns a new `Imperfect<U, E, L>` with loss accumulated.

## How loss accumulates

Four rules. No exceptions.

### True x True = True

No loss on either side. The pipeline is perfect.

```rust
use terni::{Imperfect, ConvergenceLoss};

let result = Imperfect::<i32, String, ConvergenceLoss>::True(1)
    .eh(|x| Imperfect::True(x + 1));

assert_eq!(result, Imperfect::True(2));
```

### True x Maybe = Maybe

The function introduced loss. It carries forward.

```rust
use terni::{Imperfect, ConvergenceLoss};

let result = Imperfect::<i32, String, ConvergenceLoss>::True(1)
    .eh(|x| Imperfect::Maybe(x + 1, ConvergenceLoss::new(3, "fixed point")));

assert!(result.is_maybe());
assert_eq!(result.loss().steps_under("fixed point"), Some(3));
```

### Maybe x Maybe = Maybe (combined)

Both sides had loss. Losses combine.

```rust
use terni::{Imperfect, ConvergenceLoss};

let result = Imperfect::<i32, String, ConvergenceLoss>::Maybe(1, ConvergenceLoss::new(3, "fixed point"))
    .eh(|x| Imperfect::Maybe(x + 1, ConvergenceLoss::new(5, "fixed point")));

assert!(result.is_maybe());
assert_eq!(result.loss().steps_under("fixed point"), Some(5));  // readings 3 and 5 kept; the furthest is 5
```

### Anything x False = False (loss carried)

False short-circuits. If the input is `False(E, L)`, `f` is never called — the carried loss is preserved. If `f` returns `False`, prior loss is combined with the failure's loss — the value is gone, but the cost of getting here is measured.

```rust
use terni::{Imperfect, ConvergenceLoss};

// False input: f is never called, carried loss preserved
let result = Imperfect::<i32, String, ConvergenceLoss>::False("gone".into(), ConvergenceLoss::new(4, "fixed point"))
    .eh(|x| Imperfect::True(x + 1));

assert!(result.is_err());
assert_eq!(result.loss().steps_under("fixed point"), Some(4));  // carried loss, not total()

// Maybe then failure: losses combine
let result = Imperfect::<i32, String, ConvergenceLoss>::Maybe(1, ConvergenceLoss::new(3, "fixed point"))
    .eh(|_| Imperfect::<i32, String, ConvergenceLoss>::False("broke".into(), ConvergenceLoss::new(5, "fixed point")));

assert!(result.is_err());
assert_eq!(result.loss().steps_under("fixed point"), Some(5));  // readings 3 and 5 kept; the furthest is 5
```

## Chaining

`.eh()` composes naturally. Each step sees the value from the previous step. Loss accumulates across the entire chain.

```rust
use terni::{Imperfect, ConvergenceLoss};

fn validate(input: &str) -> Imperfect<i32, String, ConvergenceLoss> {
    match input.parse::<i32>() {
        Ok(n) if n > 0 => Imperfect::True(n),
        Ok(n) => Imperfect::Maybe(n.abs(), ConvergenceLoss::new(1, "fixed point")),  // corrected sign
        Err(_) => Imperfect::False(format!("not a number: {}", input), ConvergenceLoss::zero()),
    }
}

fn normalize(n: i32) -> Imperfect<i32, String, ConvergenceLoss> {
    if n > 100 {
        Imperfect::Maybe(100, ConvergenceLoss::new(1, "fixed point"))  // clamped
    } else {
        Imperfect::True(n)
    }
}

fn score(n: i32) -> Imperfect<f64, String, ConvergenceLoss> {
    Imperfect::True(n as f64 / 100.0)
}

// Full pipeline
let result = validate("-150")
    .eh(normalize)
    .eh(score);

assert!(result.is_maybe());
assert_eq!(result.ok(), Some(1.0));
assert_eq!(result.loss().steps_under("fixed point"), Some(1));  // readings 1 and 1 kept; the furthest is 1 — sign corrected + clamped
```

## Recovery

`.recover()` attempts to salvage a value from `False`. Recovery from `False` always produces `Maybe` — the failure happened, and that cost is carried forward.

```rust
use terni::{Imperfect, ConvergenceLoss};

let result = Imperfect::<i32, String, ConvergenceLoss>::True(1)
    .eh(|_| Imperfect::<i32, String, ConvergenceLoss>::False("broke".into(), ConvergenceLoss::new(3, "fixed point")))
    .recover(|_e| Imperfect::True(0));

assert!(result.is_maybe());  // never True — the failure was real
assert_eq!(result.ok(), Some(0));
assert_eq!(result.loss().steps_under("fixed point"), Some(3));  // cost survives
```

`.unwrap_or()` and `.unwrap_or_else()` are shorthand for recovery with a default:

```rust
use terni::{Imperfect, ConvergenceLoss};

let failed: Imperfect<i32, String, ConvergenceLoss> =
    Imperfect::False("gone".into(), ConvergenceLoss::new(5, "fixed point"));

let recovered = failed.unwrap_or(0);
assert!(recovered.is_maybe());
assert_eq!(recovered.ok(), Some(0));
assert_eq!(recovered.loss().steps_under("fixed point"), Some(5));
```

True and Maybe pass through `.recover()`, `.unwrap_or()`, and `.unwrap_or_else()` unchanged.

## Aliases

`.imp()` and `.tri()` are identical to `.eh()`. Same function, different name.

- **`.eh()`** — the shrug. Short, informal, gets the point across.
- **`.imp()`** — the word. Self-documenting in code that reads like prose.
- **`.tri()`** — the math. For code where "terni-functor" is the right frame.

Use whichever makes your code clearest. They compile to the same thing.

```rust
use terni::{Imperfect, ConvergenceLoss};

// All three are identical
let a = Imperfect::<i32, String, ConvergenceLoss>::True(1)
    .eh(|x| Imperfect::True(x + 1));
let b = Imperfect::<i32, String, ConvergenceLoss>::True(1)
    .imp(|x| Imperfect::True(x + 1));
let c = Imperfect::<i32, String, ConvergenceLoss>::True(1)
    .tri(|x| Imperfect::True(x + 1));

assert_eq!(a, b);
assert_eq!(b, c);
```

## Real-world: prism-core

prism-core's `Beam` trait uses `Imperfect` as its value carrier. Every beam carries an `Imperfect<Out, E, L>` internally, and the semifunctor `smap` maps over it using `.eh()`-style closures that return `Imperfect`.

From [`core/src/beam.rs`](https://github.com/systemic-engineering/prism/blob/main/core/src/beam.rs) — the `smap` method on the `Beam` trait:

```rust
fn smap<T>(
    self,
    f: impl FnOnce(&Self::Out) -> Imperfect<T, Self::Error, Self::Loss>,
) -> Self::Tick<T, Self::Error> {
    let imp = match self.result() {
        Imperfect::True(v) | Imperfect::Maybe(v, _) => f(v),
        Imperfect::False(_, _) => panic!("smap on Err beam"),
    };
    self.tick(imp)
}
```

And how it's used in practice — Traversal's split operation collapses a multi-element result:

```rust
let focused = traversal.focus(seed(vec![1, 2, 3]));
let first = focused.smap(|v| Imperfect::r#true(v.first().cloned().unwrap_or(0)));
assert_eq!(first.result().ok(), Some(&2));
```

The `PureBeam` constructors use terni's constructor methods directly:

```rust
pub fn ok(input: In, output: Out) -> Self {
    Self { input, imperfect: Imperfect::r#true(output) }
}
pub fn maybe(input: In, output: Out, loss: L) -> Self {
    Self { input, imperfect: Imperfect::maybe(output, loss) }
}
pub fn err(input: In, error: E) -> Self {
    Self { input, imperfect: Imperfect::r#false(error) }
}
```

Loss propagation through the beam pipeline uses the same accumulation rules as `.eh()`:

```rust
fn propagate<T, E, L: Loss>(loss: L, next: Imperfect<T, E, L>) -> Imperfect<T, E, L> {
    match next {
        Imperfect::True(v) => Imperfect::maybe(v, loss),
        Imperfect::Maybe(v, loss2) => Imperfect::maybe(v, loss.combine(loss2)),
        Imperfect::False(e, loss2) => Imperfect::false_with_loss(e, loss.combine(loss2)),
    }
}
```

[Back to README](../README.md) · [Context →](context.md)
