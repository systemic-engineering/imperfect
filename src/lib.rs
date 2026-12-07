#![deny(missing_docs)]

//! I wanna thank Brené Brown for her work.
//!
//!
//! Result extended with partial success. Three states, `True(T)`,
//! `Maybe(T, L)` and `False(E, L)`; what each one means is said once, on
//! [`Imperfect`]'s arms.
//!
//! The middle state is the point. Most real transformations are not perfect
//! and not failed. They are partial: a value exists, and it cost something.
//! Collapsing that into `Ok` or `Err` destroys the information about what
//! was lost.
//!
//! [`Loss`] is the trait that measures what didn't survive. A loss never
//! carries a bare number: a number is a reading under its ruler
//! ([`Readings`]), and a list of what was lost is [`Located`], whose total
//! is "everything", never the empty list. Losses are joined (`combine` is a
//! union), never netted. Each domain carries its own loss type:
//! [`ConvergenceLoss`] for iterative refinement (under its criterion),
//! [`ApertureLoss`] for partial observation (under its dimension count),
//! [`RoutingLoss`] for decision uncertainty (under its distribution's source).
//!
//! ## Constructors
//!
//! ```rust
//! use terni::{Imperfect, ConvergenceLoss};
//!
//! // The four ways to construct an Imperfect:
//! let perfect: Imperfect<i32, String, ConvergenceLoss> = Imperfect::True(42);
//! let lossy: Imperfect<i32, String, ConvergenceLoss> = Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"));
//! let failed: Imperfect<i32, String, ConvergenceLoss> = Imperfect::False("gone".into(), ConvergenceLoss::new(0, "fixed point"));
//! let failed_with_cost: Imperfect<i32, String, ConvergenceLoss> = Imperfect::False("gone".into(), ConvergenceLoss::new(5, "fixed point"));
//!
//! assert!(perfect.is_ok());
//! assert!(lossy.is_maybe());
//! assert!(failed.is_err());
//! // False carries accumulated loss — the cost of getting here:
//! assert_eq!(failed_with_cost.loss().steps_under("fixed point"), Some(5));
//! ```
//!
//! ## The Terni-Functor
//!
//! `Imperfect` is a terni-functor — a three-state composition that accumulates
//! loss through the middle state. The bind operator comes in three flavors:
//!
//! - `.eh()` — the shrug. For engineers who get it.
//! - `.imp()` — the name. For the mischievous ones.
//! - `.tri()` — the math. For engineers who know what a terni-functor is.
//!
//! ### Pipeline
//!
//! ```rust
//! use terni::{Imperfect, ConvergenceLoss};
//!
//! let result = Imperfect::<i32, String, ConvergenceLoss>::True(1)
//!     .eh(|x| Imperfect::True(x * 2))
//!     .eh(|x| Imperfect::Maybe(x + 1, ConvergenceLoss::new(3, "fixed point")));
//!
//! assert!(result.is_maybe());
//! assert_eq!(result.ok(), Some(3));
//! ```
//!
//! ### Recovery
//!
//! ```rust
//! use terni::{Imperfect, ConvergenceLoss};
//!
//! // Recovery from failure always produces Maybe — the failure happened,
//! // and that cost is carried forward.
//! let failed: Imperfect<i32, String, ConvergenceLoss> =
//!     Imperfect::False("gone".into(), ConvergenceLoss::new(3, "fixed point"));
//!
//! let recovered = failed.recover(|_e| Imperfect::True(0));
//!
//! assert!(recovered.is_maybe());  // never True — the failure was real
//! assert_eq!(recovered.loss().steps_under("fixed point"), Some(3));  // cost survives
//! assert_eq!(recovered.ok(), Some(0));
//! ```
//!
//! ### Explicit Context
//!
//! ```rust
//! use terni::{Imperfect, Eh, ConvergenceLoss};
//!
//! let mut eh = Eh::new();
//! let a = eh.imp(Imperfect::<i32, String, ConvergenceLoss>::True(1)).unwrap();
//! let b = eh.imp(Imperfect::<_, String, _>::Maybe(a + 1, ConvergenceLoss::new(5, "fixed point"))).unwrap();
//! let result: Imperfect<i32, String, ConvergenceLoss> = eh.finish(b);
//!
//! assert!(result.is_maybe());
//! ```

#[cfg(feature = "macros")]
pub use terni_macros::eh;

// Allow the proc macro's generated code to use `::terni::` paths even
// when expanded inside this crate's own tests.
extern crate self as terni;

pub mod precedence;
pub use precedence::{join_with, Outranks, Precedence};

#[cfg(feature = "fractal")]
pub mod fractal;

pub mod ruler;
pub use ruler::{Items, Located, Measured, Readings};

pub mod transparency;
pub use transparency::{verdict_union, Diagnostic, OpacityMap, PropertyVerdict, Transparency};

/// A measure of what didn't survive a transformation.
///
/// Loss forms a monoid: `zero()` is the identity element, `combine` is
/// associative, and `total()` is the absorbing element (annihilator).
///
/// The laws every impl keeps (`tests/loss_laws.rs` runs them on every impl
/// in this crate, and fails on an impl it does not list):
///
/// - **`total()` is never zero.** `!L::total().is_zero()`: a total loss never
///   reads as no loss.
/// - **No number without its ruler.** A value in a loss names the ruler it
///   was taken under ([`Readings`], [`Measured`]); terni ships no `Loss` for
///   a bare `usize`, `u64` or `f64`.
/// - **Joined, never netted.** `combine` keeps what both sides lost (a
///   union). It never adds two values, not even under one ruler: a sum
///   under one ruler is an explicit, derived read ([`Readings::sum_under`]).
pub trait Loss: Clone + Default {
    /// The identity: no loss occurred. `combine(zero(), x) == x`.
    fn zero() -> Self;

    /// Total loss: the transformation destroyed everything.
    /// Acts as an absorbing element under `combine`.
    fn total() -> Self;

    /// Whether this loss is zero (lossless).
    fn is_zero(&self) -> bool;

    /// Accumulate two losses. Associative: `a.combine(b).combine(c) == a.combine(b.combine(c))`.
    fn combine(self, other: Self) -> Self;
}

/// A `Loss` with metric properties, whose distances name their ruler.
///
/// Where `Loss` is a monoid (associative accumulation with identity), `Metric`
/// is the stronger structure required by Connes' bounded-commutator condition
/// on spectral triples: the residual `‖[D, a]‖` must be a norm-like quantity,
/// not merely a monoid element.
///
/// A distance is a number, and a number names its ruler (standing order
/// 002, rule 1): [`distance_to`](Metric::distance_to) returns a
/// [`Measured`] value under [`Ruler`](Metric::Ruler), never a bare number
/// and never a loss. The ruler is the inner product or comparison the
/// distance was taken in, its zero band, and who chose them.
///
/// A `Metric` additionally satisfies:
///
/// - **Non-negativity** — `is_non_negative()` returns true for every inhabitant
///   the type admits. The trait provides a method (not just a law) so impls
///   can certify the invariant at run time.
/// - **Symmetry** — `a.distance_to(b) == b.distance_to(a)` for all a, b,
///   value and ruler.
/// - **Triangle inequality** — `a.triangle(b, c)` returns true iff the three
///   distances are under one ruler and `d(a, c) <= d(a, b) + d(b, c)` under
///   it. Distances under different rulers are not comparable: the triangle
///   does not hold for them.
///
/// Located losses ([`Located`]) and [`Readings`] do not implement `Metric`:
/// their `combine` is a union, not a metric addition. A carrier that needs a
/// distance (a holonomy, a transport) implements `Metric` on its own type and
/// names the ruler; nothing here recommends a numeric loss.
pub trait Metric: Loss {
    /// The type of a distance's value.
    type Value;

    /// The identity of the ruler a distance is taken under.
    type Ruler;

    /// Whether this value satisfies the non-negativity invariant of a metric.
    /// Used by property tests, not by the propagation machinery.
    fn is_non_negative(&self) -> bool;

    /// The metric distance between `self` and `other`, under its ruler.
    ///
    /// Must be symmetric: `a.distance_to(b) == b.distance_to(a)`.
    fn distance_to(&self, other: &Self) -> Measured<Self::Value, Self::Ruler>;

    /// Whether the triangle inequality holds for the triple `(self, b, c)`,
    /// all three distances under one ruler.
    ///
    /// Returning a verdict (rather than panicking) lets property tests
    /// sample inhabitants and accumulate failures.
    fn triangle(&self, b: &Self, c: &Self) -> bool;
}

/// Result extended with partial success.
///
/// Three states, `True`, `Maybe` and `False`; each arm's doc below says what
/// it means, and those three sentences are the only place it is said.
///
/// # "I don't know yet"
///
/// A coincidence detector can tell you *whether*. `Imperfect` also tells you
/// *how much* — and *not yet*. When a computation has not stopped moving,
/// the honest answer is neither `True` (claiming to know) nor `False`
/// (giving up). It is `Maybe`: the value so far, plus a loss that says what
/// was lost behind and what is still open ahead. `Maybe` promises nothing
/// about the future — it may settle, it may not. It reports its motion and its
/// cost, and it can be picked up again.
///
/// The design descends from PbtA (Powered by the Apocalypse) tabletop games,
/// which use three outcome tiers: 10+ is full success, 7-9 is success with
/// complications, 6- is failure. The middle tier — success with cost — is the
/// design innovation that PbtA contributed to game design. This crate encodes
/// that structure in types.
///
/// Follows `Result` conventions: `is_ok()` means "has a value" (True or Maybe).
/// The `.ok()` and `.err()` extractor methods follow `Result` naming conventions.
#[must_use = "this `Imperfect` may carry loss information that should not be silently discarded"]
#[derive(Clone, Debug, PartialEq)]
pub enum Imperfect<T, E, L: Loss> {
    /// The value holds and carries its witness. A proved negative (`Out`, a
    /// found drift) is `True`.
    True(T),
    /// A value whose standing rests on a ruler, not a proof: true as far as
    /// this ruler reaches. The loss says where the reach stops and what
    /// getting here cost.
    Maybe(T, L),
    /// No value. The input was nonsense, the question was refused, or it
    /// couldn't be computed. `E` says which, `L` what was spent. Never
    /// 'refuted': a refutation is a value.
    False(E, L),
}

// --- Serde support (feature-gated) ---
//
// Custom Serialize/Deserialize to preserve three-state semantics.
// Tuple variants with primitive inner types can't use serde's tag attributes,
// so we implement the wire format by hand:
//
//   True(T)    → {"status": "true", "value": T}
//   Maybe(T, L) → {"status": "maybe", "value": T, "loss": L}
//   False(E, L) → {"status": "false", "error": E, "loss": L}

#[cfg(feature = "serde")]
impl<T, E, L> serde::Serialize for Imperfect<T, E, L>
where
    T: serde::Serialize,
    E: serde::Serialize,
    L: Loss + serde::Serialize,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeMap;
        match self {
            Imperfect::True(value) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("status", "true")?;
                map.serialize_entry("value", value)?;
                map.end()
            }
            Imperfect::Maybe(value, loss) => {
                let mut map = serializer.serialize_map(Some(3))?;
                map.serialize_entry("status", "maybe")?;
                map.serialize_entry("value", value)?;
                map.serialize_entry("loss", loss)?;
                map.end()
            }
            Imperfect::False(error, loss) => {
                let mut map = serializer.serialize_map(Some(3))?;
                map.serialize_entry("status", "false")?;
                map.serialize_entry("error", error)?;
                map.serialize_entry("loss", loss)?;
                map.end()
            }
        }
    }
}

#[cfg(feature = "serde")]
impl<'de, T, E, L> serde::Deserialize<'de> for Imperfect<T, E, L>
where
    T: serde::Deserialize<'de>,
    E: serde::Deserialize<'de>,
    L: Loss + serde::Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        // Helper enum that serde can derive-deserialize with tag = "status".
        // Uses #[serde(untagged)] on the inner variants to try each shape.
        #[derive(serde::Deserialize)]
        #[serde(tag = "status", rename_all = "snake_case")]
        enum Helper<T, E, L> {
            True { value: T },
            Maybe { value: T, loss: L },
            False { error: E, loss: L },
        }

        let helper = Helper::<T, E, L>::deserialize(deserializer)?;
        match helper {
            Helper::True { value } => Ok(Imperfect::True(value)),
            Helper::Maybe { value, loss } => Ok(Imperfect::Maybe(value, loss)),
            Helper::False { error, loss } => Ok(Imperfect::False(error, loss)),
        }
    }
}

/// Propagate accumulated loss through the next step's result.
///
/// Extracted as a standalone function so that LLVM creates a single
/// monomorphization per `(T, E, L)` triple, rather than one per closure.
/// This avoids phantom "missed lines" in coverage from closure-specific
/// monomorphizations that never exercise certain match arms.
fn propagate_loss<T, E, L: Loss>(loss: L, next: Imperfect<T, E, L>) -> Imperfect<T, E, L> {
    match next {
        Imperfect::True(u) => Imperfect::Maybe(u, loss),
        Imperfect::Maybe(u, loss2) => Imperfect::Maybe(u, loss.combine(loss2)),
        Imperfect::False(e, loss2) => Imperfect::False(e, loss.combine(loss2)),
    }
}

impl<T, E, L: Loss> Imperfect<T, E, L> {
    // --- Constructors ---

    /// Construct a success. Alias for `True(value)`.
    pub fn r#true(value: T) -> Self {
        Imperfect::True(value)
    }

    /// Construct a partial result with measured loss. Alias for `Maybe(value, loss)`.
    pub fn maybe(value: T, loss: L) -> Self {
        Imperfect::Maybe(value, loss)
    }

    /// Construct a failure with zero accumulated loss.
    pub fn r#false(error: E) -> Self {
        Imperfect::False(error, L::zero())
    }

    /// Construct a failure carrying accumulated loss from prior steps.
    pub fn false_with_loss(error: E, loss: L) -> Self {
        Imperfect::False(error, loss)
    }

    // --- Queries ---

    /// Returns `true` if the result has a value (True or Maybe).
    pub fn is_ok(&self) -> bool {
        !self.is_err()
    }

    /// Returns `true` if this is a Maybe result.
    pub fn is_maybe(&self) -> bool {
        matches!(self, Imperfect::Maybe(_, _))
    }

    /// Returns `true` if this is a False.
    pub fn is_err(&self) -> bool {
        matches!(self, Imperfect::False(_, _))
    }

    /// Extract the value, discarding loss information. Returns `None` on False.
    pub fn ok(self) -> Option<T> {
        match self {
            Imperfect::True(v) | Imperfect::Maybe(v, _) => Some(v),
            Imperfect::False(_, _) => None,
        }
    }

    /// Extract the error. Returns `None` on True or Maybe.
    pub fn err(self) -> Option<E> {
        match self {
            Imperfect::False(e, _) => Some(e),
            _ => None,
        }
    }

    /// Extract the value, panicking on False with the given message.
    ///
    /// Consistent with `Result::expect` semantics adapted to ternary functor:
    /// returns `T` from `True` OR `Maybe` (both carry value — Yellow is
    /// value-present-with-loss, not value-absent). Panics on `False` (Red)
    /// with the given message + Debug representation of the error carrier.
    ///
    /// # Naming per Alex 2026-09-02
    ///
    /// Added as substrate-honest primitive-parity fix after Reed used
    /// `.ok().expect(msg)` workaround at call-site. Alex verbatim: "If Imperfect
    /// wants an `expect` then Imperfect gets an `expect`, Reed. You really are a
    /// little workaround whore, aren't you? 🤣" Result-parity methods belong on the
    /// ternary functor at substrate altitude per feedback-reed-workaround-whore-
    /// reflex-instead-of-substrate-fix HARD RULE.
    pub fn expect(self, msg: &str) -> T
    where
        E: std::fmt::Debug,
    {
        match self {
            Imperfect::True(t) | Imperfect::Maybe(t, _) => t,
            Imperfect::False(e, _loss) => panic!("{}: Red = {:?}", msg, e),
        }
    }

    /// Extract the value, panicking on False with a default message.
    ///
    /// Consistent with `Result::unwrap` semantics adapted to ternary functor:
    /// returns `T` from `True` or `Maybe`; panics on `False`.
    pub fn unwrap(self) -> T
    where
        E: std::fmt::Debug,
    {
        self.expect("called `Imperfect::unwrap()` on a Red value")
    }

    /// Extract the error, panicking on True/Maybe with the given message.
    ///
    /// Ternary-functor analog of `Result::expect_err`: panics on Green
    /// (True) OR Yellow (Maybe) since both carry value not error; returns
    /// `E` from Red (False).
    pub fn expect_err(self, msg: &str) -> E
    where
        T: std::fmt::Debug,
    {
        match self {
            Imperfect::True(t) => panic!("{}: Green = {:?}", msg, t),
            Imperfect::Maybe(t, _) => panic!("{}: Yellow = {:?}", msg, t),
            Imperfect::False(e, _) => e,
        }
    }

    /// Extract the error, panicking on True/Maybe with a default message.
    pub fn unwrap_err(self) -> E
    where
        T: std::fmt::Debug,
    {
        self.expect_err("called `Imperfect::unwrap_err()` on a Green/Yellow value")
    }

    /// Extract the error and accumulated loss. Returns `None` on True or Maybe.
    ///
    /// Unlike `.err()` which drops the loss, this returns both the error and the
    /// loss that accumulated before the failure. This is information you can't
    /// recover any other way — `L::total()` can always be reconstructed from the
    /// type, but the pre-failure loss cannot.
    pub fn err_with_loss(self) -> Option<(E, L)> {
        match self {
            Imperfect::False(e, l) => Some((e, l)),
            _ => None,
        }
    }

    /// The loss incurred. Zero for True, carried for Maybe and False.
    ///
    /// False carries the accumulated loss from before the failure — the cost
    /// of getting here. If you need `L::total()`, check `is_err()`.
    pub fn loss(&self) -> L {
        match self {
            Imperfect::True(_) => L::zero(),
            Imperfect::Maybe(_, l) => l.clone(),
            Imperfect::False(_, l) => l.clone(),
        }
    }

    /// Borrow the inner value and error without consuming `self`.
    pub fn as_ref(&self) -> Imperfect<&T, &E, L> {
        match self {
            Imperfect::True(t) => Imperfect::True(t),
            Imperfect::Maybe(t, l) => Imperfect::Maybe(t, l.clone()),
            Imperfect::False(e, l) => Imperfect::False(e, l.clone()),
        }
    }

    /// Transform the value, preserving loss and failure.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Imperfect<U, E, L> {
        match self {
            Imperfect::True(t) => Imperfect::True(f(t)),
            Imperfect::Maybe(t, l) => Imperfect::Maybe(f(t), l),
            Imperfect::False(e, l) => Imperfect::False(e, l),
        }
    }

    /// Transform the error, preserving value and loss.
    pub fn map_err<F>(self, f: impl FnOnce(E) -> F) -> Imperfect<T, F, L> {
        match self {
            Imperfect::True(t) => Imperfect::True(t),
            Imperfect::Maybe(t, l) => Imperfect::Maybe(t, l),
            Imperfect::False(e, l) => Imperfect::False(f(e), l),
        }
    }

    /// Terni-functor bind. Chain an operation, accumulating loss.
    ///
    /// - True: apply f, return its result
    /// - Maybe: apply f, combine losses
    /// - False: short-circuit, f never called
    pub fn eh<U>(self, f: impl FnOnce(T) -> Imperfect<U, E, L>) -> Imperfect<U, E, L> {
        match self {
            Imperfect::True(t) => f(t),
            Imperfect::Maybe(t, loss) => propagate_loss(loss, f(t)),
            Imperfect::False(e, loss) => Imperfect::False(e, loss),
        }
    }

    /// Alias for [`eh`](Self::eh). The name. For the mischievous ones.
    pub fn imp<U>(self, f: impl FnOnce(T) -> Imperfect<U, E, L>) -> Imperfect<U, E, L> {
        self.eh(f)
    }

    /// Alias for [`eh`](Self::eh). Mathematical form — the terni-functor bind.
    pub fn tri<U>(self, f: impl FnOnce(T) -> Imperfect<U, E, L>) -> Imperfect<U, E, L> {
        self.eh(f)
    }

    /// Attempt recovery from False. The loss carries forward.
    ///
    /// True and Maybe pass through unchanged.
    /// False → recovery function → result carries the failure's accumulated loss.
    ///
    /// Recovery from False never produces True — because the failure happened.
    /// The loss is real. The best you can do is recover a value and carry the cost.
    pub fn recover(self, f: impl FnOnce(E) -> Imperfect<T, E, L>) -> Imperfect<T, E, L> {
        match self {
            Imperfect::True(v) => Imperfect::True(v),
            Imperfect::Maybe(v, l) => Imperfect::Maybe(v, l),
            Imperfect::False(e, loss) => match f(e) {
                Imperfect::True(v) => Imperfect::Maybe(v, loss),
                Imperfect::Maybe(v, l2) => Imperfect::Maybe(v, loss.combine(l2)),
                Imperfect::False(e2, l2) => Imperfect::False(e2, loss.combine(l2)),
            },
        }
    }

    /// Recover a default value from False. Always produces Maybe.
    /// You can't un-fail. But you can get something back. The loss survives.
    pub fn unwrap_or_else(self, f: impl FnOnce(E) -> T) -> Imperfect<T, E, L> {
        match self {
            Imperfect::True(v) => Imperfect::True(v),
            Imperfect::Maybe(v, l) => Imperfect::Maybe(v, l),
            Imperfect::False(e, loss) => Imperfect::Maybe(f(e), loss),
        }
    }

    /// Recover with a static default. Always produces Maybe on False.
    pub fn unwrap_or(self, default: T) -> Imperfect<T, E, L> {
        self.unwrap_or_else(|_| default)
    }

    /// Propagate accumulated loss from `self` through `next`.
    ///
    /// Deprecated in favor of [`eh`](Self::eh) / [`imp`](Self::imp) / [`tri`](Self::tri).
    /// Kept for backward compatibility.
    ///
    /// - True + next → next (no loss to propagate)
    /// - Maybe(_, loss) + True(v) → Maybe(v, loss)
    /// - Maybe(_, loss1) + Maybe(v, loss2) → Maybe(v, loss1.combine(loss2))
    /// - Maybe(_, loss1) + False(e, loss2) → False(e, loss1.combine(loss2))
    /// - False(e, loss) + anything → False(e, loss) (short-circuits, `next` is discarded)
    pub fn compose<T2, E2>(self, next: Imperfect<T2, E2, L>) -> Imperfect<T2, E2, L>
    where
        E: Into<E2>,
    {
        match self {
            Imperfect::False(e, loss) => Imperfect::False(e.into(), loss),
            Imperfect::True(_) => next,
            Imperfect::Maybe(_, loss) => propagate_loss(loss, next),
        }
    }
}

/// Terni-functor composition context.
///
/// Accumulates loss across a sequence of `Imperfect` operations,
/// converting each to `Result` for use with `?`.
///
/// Call `.finish()` to wrap the final value with accumulated loss.
#[must_use = "call .finish() to collect accumulated loss — dropping Eh discards loss"]
pub struct Eh<L: Loss> {
    accumulated: Option<L>,
}

impl<L: Loss> Eh<L> {
    /// Create a new composition context with zero accumulated loss.
    pub fn new() -> Self {
        Eh { accumulated: None }
    }

    /// Extract value from Imperfect, accumulating loss.
    /// Returns `Result<T, E>` for use with `?`.
    pub fn eh<T, E>(&mut self, imp: Imperfect<T, E, L>) -> Result<T, E> {
        match imp {
            Imperfect::True(t) => Ok(t),
            Imperfect::Maybe(t, loss) => {
                self.accumulated = Some(match self.accumulated.take() {
                    Some(existing) => existing.combine(loss),
                    None => loss,
                });
                Ok(t)
            }
            Imperfect::False(e, loss) => {
                self.accumulated = Some(match self.accumulated.take() {
                    Some(existing) => existing.combine(loss),
                    None => loss,
                });
                Err(e)
            }
        }
    }

    /// Alias for [`eh`](Self::eh). The name. For the mischievous ones.
    pub fn imp<T, E>(&mut self, imp: Imperfect<T, E, L>) -> Result<T, E> {
        self.eh(imp)
    }

    /// Alias for [`eh`](Self::eh).
    pub fn tri<T, E>(&mut self, imp: Imperfect<T, E, L>) -> Result<T, E> {
        self.eh(imp)
    }

    /// Wrap a final value with accumulated loss.
    /// True if no loss accumulated. Maybe if any did.
    pub fn finish<T, E>(self, value: T) -> Imperfect<T, E, L> {
        match self.accumulated {
            Some(loss) => Imperfect::Maybe(value, loss),
            None => Imperfect::True(value),
        }
    }

    /// Inspect accumulated loss without consuming the context.
    pub fn loss(&self) -> Option<&L> {
        self.accumulated.as_ref()
    }

    /// Consume the context and return accumulated loss, if any.
    pub fn into_loss(self) -> Option<L> {
        self.accumulated
    }
}

impl<L: Loss> Default for Eh<L> {
    fn default() -> Self {
        Self::new()
    }
}

// --- IntoEh trait: type-dispatched extraction for eh! macro ---

/// Trait for types that can be extracted through an [`Eh`] context.
///
/// Implemented for [`Imperfect`] (accumulates loss) and [`Result`](core::result::Result)
/// (passes through). Used by the `eh!` macro to handle both types with `?`.
pub trait IntoEh<T, E, L: Loss> {
    /// Extract the value, accumulating loss if applicable.
    fn into_eh(self, ctx: &mut Eh<L>) -> Result<T, E>;
}

impl<T, E, L: Loss> IntoEh<T, E, L> for Imperfect<T, E, L> {
    fn into_eh(self, ctx: &mut Eh<L>) -> Result<T, E> {
        ctx.eh(self)
    }
}

impl<T, E, L: Loss> IntoEh<T, E, L> for Result<T, E> {
    fn into_eh(self, _ctx: &mut Eh<L>) -> Result<T, E> {
        self
    }
}

// --- std interop ---

impl<T, E, L: Loss> From<Result<T, E>> for Imperfect<T, E, L> {
    fn from(r: Result<T, E>) -> Self {
        match r {
            Ok(v) => Imperfect::True(v),
            Err(e) => Imperfect::False(e, L::zero()),
        }
    }
}

impl<T, E, L: Loss> From<Imperfect<T, E, L>> for Result<T, E> {
    fn from(i: Imperfect<T, E, L>) -> Self {
        match i {
            Imperfect::True(v) | Imperfect::Maybe(v, _) => Ok(v),
            Imperfect::False(e, _) => Err(e),
        }
    }
}

/// `None` maps to `False(())` because absence is total loss — there is no
/// value and no meaningful error to report. `Some(v)` maps to `True(v)`.
impl<T, L: Loss> From<Option<T>> for Imperfect<T, (), L> {
    fn from(o: Option<T>) -> Self {
        match o {
            Some(v) => Imperfect::True(v),
            None => Imperfect::False((), L::zero()),
        }
    }
}

// --- Loss implementations ---
//
// Standing order 002: no number without its ruler (rule 1), no number as a
// gate (rule 3). terni ships no bare numeric loss: `usize`, `u64` and `f64`
// are not `Loss` (a count or a magnitude added across rulers is Beer's sum).
// A number is a reading under its ruler ([`Readings`]); a list of what was
// lost is a [`Located`] collection, whose `total()` is "everything", never
// the empty collection.
//
// **Tuple combinator** (`(A, B)`): compose two loss dimensions independently.
// `total()` is `(A::total(), B::total())`, which absorbs because both do.

use std::collections::{BTreeMap, BTreeSet};

// --- Tuple combinator: compose two independent loss dimensions ---

impl<A: Loss, B: Loss> Loss for (A, B) {
    fn zero() -> Self {
        (A::zero(), B::zero())
    }

    fn total() -> Self {
        (A::total(), B::total())
    }

    fn is_zero(&self) -> bool {
        self.0.is_zero() && self.1.is_zero()
    }

    fn combine(self, other: Self) -> Self {
        (self.0.combine(other.0), self.1.combine(other.1))
    }
}

// --- Domain-specific loss types ---

/// Distance to crystal, under the criterion that says what "crystal" is.
///
/// Each reading is `(steps, criterion)`: how many steps remained, and the
/// criterion (fixed point, a tolerance, a horizon, and who chose it) they
/// were counted against. `combine` is the union of readings; it never adds
/// or maxes steps. [`steps_under`](Self::steps_under) is the furthest from
/// crystal under one criterion, `None` across criteria.
///
/// A reading of 0 steps is crystallized under its criterion: no loss
/// (`is_zero()`), with the criterion kept. `total()` never crystallizes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ConvergenceLoss(Readings<usize, String>);

impl ConvergenceLoss {
    /// `steps` from crystal, counted against `criterion`.
    pub fn new(steps: usize, criterion: impl Into<String>) -> Self {
        ConvergenceLoss(Readings::one(steps, criterion.into()))
    }

    /// Every reading, `(steps, criterion)`, in the order taken.
    pub fn readings(&self) -> &Readings<usize, String> {
        &self.0
    }

    /// The furthest from crystal under `criterion`: the most steps of any
    /// reading. `None` when a reading names another criterion, when there is
    /// no reading, and for `total()`.
    pub fn steps_under(&self, criterion: &str) -> Option<usize> {
        if self.0.is_all() || self.0.iter().any(|(_, c)| c != criterion) {
            return None;
        }
        self.0.iter().map(|(s, _)| *s).max()
    }
}

impl Loss for ConvergenceLoss {
    fn zero() -> Self {
        ConvergenceLoss(Readings::zero())
    }

    fn total() -> Self {
        ConvergenceLoss(Readings::total())
    }

    fn is_zero(&self) -> bool {
        !self.0.is_all() && self.0.iter().all(|(s, _)| *s == 0)
    }

    fn combine(self, other: Self) -> Self {
        ConvergenceLoss(self.0.combine(other.0))
    }
}

impl std::fmt::Display for ConvergenceLoss {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0.is_all() {
            return write!(f, "never crystallizes, under any criterion");
        }
        let mut sep = "";
        for (steps, criterion) in self.0.iter() {
            write!(f, "{sep}{steps} steps from crystal under {criterion}")?;
            sep = "; ";
        }
        Ok(())
    }
}

/// Which dimensions were dark during observation, under the dimension count
/// they were observed in.
///
/// The ruler is `total_dims`: dimension 3 of a 5-dimensional observation and
/// dimension 3 of a 10-dimensional one are not the same dimension. `combine`
/// unites the dark dimensions under each count and keeps counts apart.
/// [`aperture`](Self::aperture) is derived from the union, never stored and
/// never maxed across counts: `None` when the counts are mixed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ApertureLoss {
    dark: BTreeMap<usize, BTreeSet<usize>>,
    all: bool,
}

impl ApertureLoss {
    /// `dark_dims` were unobserved, out of `total_dims` dimensions.
    pub fn new(dark_dims: Vec<usize>, total_dims: usize) -> Self {
        ApertureLoss {
            dark: BTreeMap::from([(total_dims, dark_dims.into_iter().collect())]),
            all: false,
        }
    }

    /// The dimension counts (rulers) the observations were taken under.
    pub fn total_dims(&self) -> Vec<usize> {
        self.dark.keys().copied().collect()
    }

    /// The dark dimensions observed under `total_dims`, sorted; `None` if no
    /// observation was taken under that count.
    pub fn dark_dims_under(&self, total_dims: usize) -> Option<Vec<usize>> {
        self.dark
            .get(&total_dims)
            .map(|d| d.iter().copied().collect())
    }

    /// The fraction of dimensions that were dark, derived from the union.
    ///
    /// `Some(1.0)` for `total()` (everything dark), `Some(0.0)` when nothing
    /// was observed dark under no count, `Some(dark / total_dims)` under one
    /// count, and `None` when observations under different counts are mixed.
    pub fn aperture(&self) -> Option<f64> {
        if self.all {
            return Some(1.0);
        }
        let mut counts = self.dark.iter();
        match (counts.next(), counts.next()) {
            (None, _) => Some(0.0),
            (Some((0, _)), None) => Some(0.0),
            (Some((total, dark)), None) => Some(dark.len() as f64 / *total as f64),
            (Some(_), Some(_)) => None,
        }
    }

    /// Whether everything was dark, observed or not.
    pub fn is_all(&self) -> bool {
        self.all
    }
}

impl Loss for ApertureLoss {
    fn zero() -> Self {
        ApertureLoss::default()
    }

    fn total() -> Self {
        ApertureLoss {
            dark: BTreeMap::new(),
            all: true,
        }
    }

    fn is_zero(&self) -> bool {
        !self.all && self.dark.values().all(BTreeSet::is_empty)
    }

    fn combine(mut self, other: Self) -> Self {
        if self.all || other.all {
            return Self::total();
        }
        for (total, dims) in other.dark {
            self.dark.entry(total).or_default().extend(dims);
        }
        self
    }
}

impl std::fmt::Display for ApertureLoss {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.all {
            return write!(f, "all dark");
        }
        let mut sep = "";
        for (total, dims) in &self.dark {
            write!(f, "{sep}{} of {total} dark (dims: {:?})", dims.len(), dims)?;
            sep = "; ";
        }
        Ok(())
    }
}

/// One routing decision's uncertainty.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Route {
    /// Shannon entropy of the routing distribution (bits).
    pub entropy: f64,
    /// Probability gap between top pick and runner-up (0.0 to 1.0).
    pub runner_up_gap: f64,
}

/// Decision uncertainty at a routing point, under the distribution's source.
///
/// Each reading is a [`Route`] under the source of the distribution it was
/// read from (the router, its version, who chose it). `combine` is the union
/// of readings. The most uncertain under one source is derived on request
/// ([`entropy_under`](Self::entropy_under),
/// [`runner_up_gap_under`](Self::runner_up_gap_under)), `None` across
/// sources. A reading of one model at 100% (entropy 0, gap 1) is no loss.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RoutingLoss(Readings<Route, String>);

impl RoutingLoss {
    /// A routing reading from the distribution `source`.
    /// - `entropy`: Shannon entropy of the routing distribution (bits).
    /// - `runner_up_gap`: probability gap between top pick and runner-up (0.0 to 1.0).
    pub fn new(entropy: f64, runner_up_gap: f64, source: impl Into<String>) -> Self {
        debug_assert!(entropy >= 0.0, "entropy must be non-negative");
        debug_assert!(
            (0.0..=1.0).contains(&runner_up_gap),
            "runner_up_gap must be in [0.0, 1.0]"
        );
        RoutingLoss(Readings::one(
            Route {
                entropy,
                runner_up_gap,
            },
            source.into(),
        ))
    }

    /// Every reading, `(route, source)`, in the order taken.
    pub fn readings(&self) -> &Readings<Route, String> {
        &self.0
    }

    fn under(&self, source: &str) -> Option<impl Iterator<Item = &Route>> {
        if self.0.is_all() || self.0.is_empty() || self.0.iter().any(|(_, s)| s != source) {
            return None;
        }
        Some(self.0.iter().map(|(r, _)| r))
    }

    /// The highest entropy under `source`; `None` across sources, with no
    /// reading, and for `total()`.
    pub fn entropy_under(&self, source: &str) -> Option<f64> {
        self.under(source)?.map(|r| r.entropy).reduce(f64::max)
    }

    /// The smallest runner-up gap under `source`; `None` across sources,
    /// with no reading, and for `total()`.
    pub fn runner_up_gap_under(&self, source: &str) -> Option<f64> {
        self.under(source)?
            .map(|r| r.runner_up_gap)
            .reduce(f64::min)
    }
}

impl Loss for RoutingLoss {
    fn zero() -> Self {
        RoutingLoss(Readings::zero())
    }

    fn total() -> Self {
        RoutingLoss(Readings::total())
    }

    fn is_zero(&self) -> bool {
        !self.0.is_all()
            && self
                .0
                .iter()
                .all(|(r, _)| r.entropy == 0.0 && r.runner_up_gap == 1.0)
    }

    fn combine(self, other: Self) -> Self {
        RoutingLoss(self.0.combine(other.0))
    }
}

impl std::fmt::Display for RoutingLoss {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0.is_all() {
            return write!(f, "undecidable, under any source");
        }
        let mut sep = "";
        for (r, source) in self.0.iter() {
            write!(
                f,
                "{sep}{:.4} bits entropy, {:.1}% gap under {source}",
                r.entropy,
                r.runner_up_gap * 100.0
            )?;
            sep = "; ";
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Measurement — Imperfect<(), E, L>
// ---------------------------------------------------------------------------

/// A measurement of change. No value carried — just the cost.
///
/// - `Settled` = the geometry didn't move. Zero cost.
/// - `Measured(loss)` = the geometry moved. Here's how much.
/// - `Failed(error, loss)` = the measurement broke.
///
/// Type alias over `Imperfect<(), E, L>`. Implements domain-specific
/// methods for cascade tracking, distribution pulses, and settle proofs.
pub type Measurement<E, L> = Imperfect<(), E, L>;

impl<E, L: Loss> Measurement<E, L> {
    /// The geometry didn't move.
    pub fn settled() -> Self {
        Imperfect::True(())
    }

    /// The geometry moved. Here's the cost.
    pub fn measured(loss: L) -> Self {
        if loss.is_zero() {
            Imperfect::True(())
        } else {
            Imperfect::Maybe((), loss)
        }
    }

    /// The measurement broke.
    pub fn failed(error: E, loss: L) -> Self {
        Imperfect::False(error, loss)
    }

    /// Did the geometry move?
    pub fn is_settled(&self) -> bool {
        matches!(self, Imperfect::True(_))
    }

    /// Did the geometry move? (inverse of is_settled)
    pub fn is_dirty(&self) -> bool {
        !self.is_settled()
    }

    /// Accumulate another measurement. If either moved, the result moved.
    /// Loss combines, `self` then `other`, in every case, including False:
    /// a False keeps its error (the first one, if both failed) and carries
    /// the loss of both sides.
    pub fn accumulate(self, other: Self) -> Self {
        match (self, other) {
            (Imperfect::True(_), Imperfect::True(_)) => Imperfect::True(()),
            (Imperfect::True(_), Imperfect::Maybe(_, l)) => Imperfect::Maybe((), l),
            (Imperfect::Maybe(_, l), Imperfect::True(_)) => Imperfect::Maybe((), l),
            (Imperfect::Maybe(_, l1), Imperfect::Maybe(_, l2)) => {
                Imperfect::Maybe((), l1.combine(l2))
            }
            (Imperfect::False(e, l1), other) => Imperfect::False(e, l1.combine(other.loss())),
            (this, Imperfect::False(e, l2)) => Imperfect::False(e, this.loss().combine(l2)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, HashSet};

    /// Readings under "fixed point", joined in order.
    fn conv(steps: &[usize]) -> ConvergenceLoss {
        steps.iter().fold(ConvergenceLoss::zero(), |acc, &n| {
            acc.combine(ConvergenceLoss::new(n, "fixed point"))
        })
    }

    fn double_u32(v: u32) -> u32 {
        v * 2
    }

    // --- Measurement ---

    /// Test error type — no stringly errors.
    #[derive(Clone, Debug, PartialEq)]
    enum MeasureError {
        Disconnected,
    }

    #[test]
    fn measurement_settled_is_success() {
        let m: Measurement<MeasureError, ConvergenceLoss> = Measurement::settled();
        assert!(m.is_settled());
        assert!(!m.is_dirty());
        assert!(m.loss().is_zero());
    }

    #[test]
    fn measurement_measured_is_partial() {
        let m: Measurement<MeasureError, ConvergenceLoss> =
            Measurement::measured(ConvergenceLoss::new(5, "fixed point"));
        assert!(m.is_dirty());
        assert!(!m.is_settled());
    }

    #[test]
    fn measurement_zero_loss_is_settled() {
        let m: Measurement<MeasureError, ConvergenceLoss> =
            Measurement::measured(ConvergenceLoss::zero());
        assert!(m.is_settled());
    }

    #[test]
    fn measurement_accumulate_both_settled() {
        let a: Measurement<MeasureError, ConvergenceLoss> = Measurement::settled();
        let b: Measurement<MeasureError, ConvergenceLoss> = Measurement::settled();
        assert!(a.accumulate(b).is_settled());
    }

    #[test]
    fn measurement_accumulate_one_dirty() {
        let a: Measurement<MeasureError, ConvergenceLoss> = Measurement::settled();
        let b: Measurement<MeasureError, ConvergenceLoss> =
            Measurement::measured(ConvergenceLoss::new(3, "fixed point"));
        let result = a.accumulate(b);
        assert!(result.is_dirty());
    }

    #[test]
    fn measurement_accumulate_both_dirty_combines_loss() {
        let a: Measurement<MeasureError, ConvergenceLoss> =
            Measurement::measured(ConvergenceLoss::new(3, "fixed point"));
        let b: Measurement<MeasureError, ConvergenceLoss> =
            Measurement::measured(ConvergenceLoss::new(5, "fixed point"));
        let result = a.accumulate(b);
        assert!(result.is_dirty());
        // ConvergenceLoss::combine takes max (furthest from crystal)
        assert_eq!(result.loss().steps_under("fixed point"), Some(5));
    }

    #[test]
    fn measurement_failure_propagates() {
        let a: Measurement<MeasureError, ConvergenceLoss> = Measurement::settled();
        let b: Measurement<MeasureError, ConvergenceLoss> = Measurement::failed(
            MeasureError::Disconnected,
            ConvergenceLoss::new(1, "fixed point"),
        );
        let result = a.accumulate(b);
        assert!(result.is_err());
    }

    // --- accumulate never drops loss across a False ---
    //
    // Order is `self` then `other`: `self_loss.combine(other_loss)`, the same
    // order the Maybe+Maybe arm uses. A located Vec appends, so the order
    // is visible in the result.

    type VLoss = Located<Vec<String>>;

    fn vloss(xs: &[&str]) -> VLoss {
        Located::new(xs.iter().map(|s| s.to_string()).collect())
    }

    type Counted = Readings<u64, &'static str>;

    #[test]
    fn measurement_accumulate_partial_then_failure_keeps_both_losses() {
        let a: Measurement<MeasureError, VLoss> = Measurement::measured(vloss(&["l1"]));
        let b: Measurement<MeasureError, VLoss> =
            Measurement::failed(MeasureError::Disconnected, vloss(&["l2"]));
        assert_eq!(
            a.accumulate(b),
            Imperfect::False(MeasureError::Disconnected, vloss(&["l1", "l2"]))
        );
    }

    #[test]
    fn measurement_accumulate_failure_then_partial_keeps_both_losses() {
        let a: Measurement<MeasureError, VLoss> =
            Measurement::failed(MeasureError::Disconnected, vloss(&["l2"]));
        let b: Measurement<MeasureError, VLoss> = Measurement::measured(vloss(&["l1"]));
        assert_eq!(
            a.accumulate(b),
            Imperfect::False(MeasureError::Disconnected, vloss(&["l2", "l1"]))
        );
    }

    #[test]
    fn measurement_accumulate_partial_then_settled_keeps_the_loss() {
        let a: Measurement<&str, VLoss> = Measurement::measured(vloss(&["l"]));
        let b: Measurement<&str, VLoss> = Measurement::settled();
        assert_eq!(a.accumulate(b), Imperfect::Maybe((), vloss(&["l"])));
    }

    #[test]
    fn measurement_accumulate_failure_failure_first_error_wins_losses_combine() {
        let a: Measurement<&str, VLoss> = Measurement::failed("first", vloss(&["l1"]));
        let b: Measurement<&str, VLoss> = Measurement::failed("second", vloss(&["l2"]));
        assert_eq!(
            a.accumulate(b),
            Imperfect::False("first", vloss(&["l1", "l2"]))
        );
    }

    #[test]
    fn measurement_accumulate_failure_settled_keeps_loss_either_order() {
        let f = || -> Measurement<&str, VLoss> { Measurement::failed("e", vloss(&["l"])) };
        let s = || -> Measurement<&str, VLoss> { Measurement::settled() };
        assert_eq!(f().accumulate(s()), Imperfect::False("e", vloss(&["l"])));
        assert_eq!(s().accumulate(f()), Imperfect::False("e", vloss(&["l"])));
    }

    #[test]
    fn measurement_accumulate_failure_total_stays_absorbing() {
        let p: Measurement<&str, Counted> = Measurement::measured(Readings::one(7, "count"));
        let f: Measurement<&str, Counted> = Measurement::failed("e", Counted::total());
        assert_eq!(
            p.clone().accumulate(f.clone()),
            Imperfect::False("e", Counted::total())
        );
        assert_eq!(f.accumulate(p), Imperfect::False("e", Counted::total()));

        let p: Measurement<&str, Counted> = Measurement::measured(Counted::total());
        let f: Measurement<&str, Counted> = Measurement::failed("e", Readings::one(3, "count"));
        assert_eq!(
            p.clone().accumulate(f.clone()),
            Imperfect::False("e", Counted::total())
        );
        assert_eq!(f.accumulate(p), Imperfect::False("e", Counted::total()));
    }

    /// Property: for every pair of losses and every case pairing that
    /// involves a False, the accumulated loss is `self.combine(other)`.
    fn accumulate_keeps_loss_law<L: Loss + PartialEq + std::fmt::Debug>(samples: &[L]) {
        for l1 in samples {
            for l2 in samples {
                let p1: Measurement<&str, L> = Imperfect::Maybe((), l1.clone());
                let f1: Measurement<&str, L> = Imperfect::False("a", l1.clone());
                let f2: Measurement<&str, L> = Imperfect::False("b", l2.clone());
                let p2: Measurement<&str, L> = Imperfect::Maybe((), l2.clone());
                let both = l1.clone().combine(l2.clone());
                assert_eq!(
                    p1.accumulate(f2.clone()),
                    Imperfect::False("b", both.clone())
                );
                assert_eq!(
                    f1.clone().accumulate(p2),
                    Imperfect::False("a", both.clone())
                );
                assert_eq!(f1.accumulate(f2), Imperfect::False("a", both));
            }
        }
    }

    #[test]
    fn measurement_accumulate_keeps_loss_across_loss_impls() {
        accumulate_keeps_loss_law::<Counted>(&[
            Counted::zero(),
            Readings::one(1, "count"),
            Readings::one(5, "other"),
            Counted::total(),
        ]);
        accumulate_keeps_loss_law::<VLoss>(&[
            VLoss::zero(),
            vloss(&["x"]),
            vloss(&["y", "z"]),
            VLoss::total(),
        ]);
        accumulate_keeps_loss_law::<Located<String>>(&[
            Located::zero(),
            Located::new("a".into()),
            Located::new("bc".into()),
        ]);
        accumulate_keeps_loss_law::<ConvergenceLoss>(&[
            ConvergenceLoss::zero(),
            ConvergenceLoss::new(3, "fixed point"),
            ConvergenceLoss::new(9, "fixed point"),
            ConvergenceLoss::total(),
        ]);
        accumulate_keeps_loss_law::<(Counted, VLoss)>(&[
            (Counted::zero(), VLoss::zero()),
            (Readings::one(1, "count"), vloss(&["x"])),
            (Counted::total(), vloss(&["y"])),
        ]);
    }

    // --- Imperfect with ConvergenceLoss ---

    #[test]
    fn ok_is_ok() {
        let i: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(42);
        assert!(i.is_ok());
        assert!(!i.is_maybe());
        assert!(!i.is_err());
    }

    #[test]
    fn partial_is_partial() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"));
        assert!(i.is_ok());
        assert!(i.is_maybe());
        assert!(!i.is_err());
    }

    #[test]
    fn err_is_err() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(0, "fixed point"));
        assert!(!i.is_ok());
        assert!(!i.is_maybe());
        assert!(i.is_err());
    }

    #[test]
    fn ok_returns_value() {
        let i: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(42);
        assert_eq!(i.ok(), Some(42));
    }

    #[test]
    fn partial_ok_returns_value() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(42, ConvergenceLoss::new(1, "fixed point"));
        assert_eq!(i.ok(), Some(42));
    }

    #[test]
    fn err_ok_returns_none() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(0, "fixed point"));
        assert_eq!(i.ok(), None);
    }

    #[test]
    fn err_returns_error() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(0, "fixed point"));
        assert_eq!(i.err(), Some("oops".into()));
    }

    #[test]
    fn ok_err_returns_none() {
        let i: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(42);
        assert_eq!(i.err(), None);
    }

    #[test]
    fn loss_ok_is_zero() {
        let i: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(42);
        assert!(i.loss().is_zero());
    }

    #[test]
    fn loss_partial() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"));
        assert_eq!(i.loss().steps_under("fixed point"), Some(3));
    }

    #[test]
    fn loss_err_carries_loss() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(7, "fixed point"));
        assert_eq!(i.loss().steps_under("fixed point"), Some(7));
    }

    #[test]
    fn as_ref_ok() {
        let i: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(42);
        let r = i.as_ref();
        assert_eq!(r.ok(), Some(&42));
    }

    #[test]
    fn as_ref_partial() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(42, ConvergenceLoss::new(1, "fixed point"));
        let r = i.as_ref();
        assert!(r.is_maybe());
        assert_eq!(r.ok(), Some(&42));
    }

    #[test]
    fn as_ref_err() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(0, "fixed point"));
        let r = i.as_ref();
        assert_eq!(r.err(), Some(&"oops".to_string()));
    }

    #[test]
    fn map_ok() {
        let i: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(42);
        let m = i.map(double_u32);
        assert_eq!(m.ok(), Some(84));
    }

    #[test]
    fn map_partial_preserves_loss() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(42, ConvergenceLoss::new(2, "fixed point"));
        let m = i.map(double_u32);
        assert!(m.is_maybe());
        assert_eq!(m.ok(), Some(84));
    }

    #[test]
    fn map_err_is_noop() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(0, "fixed point"));
        let m = i.map(double_u32);
        assert!(m.is_err());
    }

    #[test]
    fn map_err_transforms_error() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(0, "fixed point"));
        let m = i.map_err(|e| e.len());
        assert_eq!(m.err(), Some(4));
    }

    #[test]
    fn map_err_success_passes_through() {
        let i: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(7);
        let m = i.map_err(|_e| 99usize);
        assert_eq!(m.ok(), Some(7));
    }

    #[test]
    fn map_err_partial_passes_through() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"));
        let m = i.map_err(|_e| 99usize);
        assert!(m.is_maybe());
        assert_eq!(m.loss().steps_under("fixed point"), Some(3));
        assert_eq!(m.ok(), Some(42));
    }

    // --- PartialEq ---

    #[test]
    fn partial_eq_success_equal() {
        let a: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(1);
        let b: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(1);
        assert_eq!(a, b);
    }

    #[test]
    fn partial_eq_success_not_equal() {
        let a: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(1);
        let b: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(2);
        assert_ne!(a, b);
    }

    #[test]
    fn partial_eq_partial_equal() {
        let a: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(5, ConvergenceLoss::new(1, "fixed point"));
        let b: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(5, ConvergenceLoss::new(1, "fixed point"));
        assert_eq!(a, b);
    }

    #[test]
    fn partial_eq_partial_not_equal_value() {
        let a: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(5, ConvergenceLoss::new(1, "fixed point"));
        let b: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(6, ConvergenceLoss::new(1, "fixed point"));
        assert_ne!(a, b);
    }

    #[test]
    fn partial_eq_failure_equal() {
        let a: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("err".into(), ConvergenceLoss::new(0, "fixed point"));
        let b: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("err".into(), ConvergenceLoss::new(0, "fixed point"));
        assert_eq!(a, b);
    }

    #[test]
    fn partial_eq_different_variants_not_equal() {
        let a: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(1);
        let b: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("err".into(), ConvergenceLoss::new(0, "fixed point"));
        assert_ne!(a, b);
    }

    // --- compose ---

    #[test]
    fn compose_ok_ok() {
        let a: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(1);
        let b: Imperfect<&str, String, ConvergenceLoss> = Imperfect::True("hi");
        let c = a.compose(b);
        assert!(matches!(c, Imperfect::True("hi")));
    }

    #[test]
    fn compose_ok_partial() {
        let a: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(1);
        let b: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(2, ConvergenceLoss::new(3, "fixed point"));
        let c = a.compose(b);
        assert!(c.is_maybe());
        assert_eq!(c.loss().steps_under("fixed point"), Some(3));
        assert_eq!(c.ok(), Some(2));
    }

    #[test]
    fn compose_ok_err() {
        let a: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(1);
        let b: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("fail".into(), ConvergenceLoss::new(0, "fixed point"));
        let c = a.compose(b);
        assert!(c.is_err());
    }

    #[test]
    fn compose_partial_ok_carries_loss() {
        let a: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(1, ConvergenceLoss::new(3, "fixed point"));
        let b: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(2);
        let c = a.compose(b);
        assert!(c.is_maybe());
        assert_eq!(c.loss().steps_under("fixed point"), Some(3));
        assert_eq!(c.ok(), Some(2));
    }

    #[test]
    fn compose_partial_partial_accumulates() {
        let a: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(1, ConvergenceLoss::new(3, "fixed point"));
        let b: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(2, ConvergenceLoss::new(5, "fixed point"));
        let c = a.compose(b);
        assert!(c.is_maybe());
        // ConvergenceLoss::combine takes max
        assert_eq!(c.loss().steps_under("fixed point"), Some(5));
        assert_eq!(c.ok(), Some(2));
    }

    #[test]
    fn compose_partial_err() {
        let a: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(1, ConvergenceLoss::new(3, "fixed point"));
        let b: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("fail".into(), ConvergenceLoss::new(0, "fixed point"));
        let c = a.compose(b);
        assert!(c.is_err());
    }

    #[test]
    fn compose_err_shortcircuits() {
        let a: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("fail".into(), ConvergenceLoss::new(0, "fixed point"));
        let b: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(2);
        let c = a.compose(b);
        assert!(c.is_err());
        assert_eq!(c.err(), Some("fail".into()));
    }

    // --- std interop ---

    #[test]
    fn from_result_ok() {
        let r: Result<u32, String> = Ok(42);
        let i: Imperfect<u32, String, ConvergenceLoss> = r.into();
        assert_eq!(i.ok(), Some(42));
    }

    #[test]
    fn from_result_err() {
        let r: Result<u32, String> = Err("oops".into());
        let i: Imperfect<u32, String, ConvergenceLoss> = r.into();
        assert!(i.is_err());
    }

    #[test]
    fn into_result_ok() {
        let i: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(42);
        let r: Result<u32, String> = i.into();
        assert_eq!(r, Ok(42));
    }

    #[test]
    fn into_result_partial_keeps_value() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(42, ConvergenceLoss::new(1, "fixed point"));
        let r: Result<u32, String> = i.into();
        assert_eq!(r, Ok(42));
    }

    #[test]
    fn into_result_err() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(0, "fixed point"));
        let r: Result<u32, String> = i.into();
        assert_eq!(r, Err("oops".into()));
    }

    #[test]
    fn from_option_some() {
        let o: Option<u32> = Some(42);
        let i: Imperfect<u32, (), ConvergenceLoss> = o.into();
        assert_eq!(i.ok(), Some(42));
    }

    #[test]
    fn from_option_none() {
        let o: Option<u32> = None;
        let i: Imperfect<u32, (), ConvergenceLoss> = o.into();
        assert!(i.is_err());
    }

    // --- ConvergenceLoss ---

    #[test]
    fn convergence_zero() {
        let l = ConvergenceLoss::zero();
        assert!(l.is_zero());
        assert!(l.readings().is_empty());
        assert_eq!(l.steps_under("fixed point"), None);
    }

    #[test]
    fn convergence_total() {
        let l = ConvergenceLoss::total();
        assert!(!l.is_zero());
        assert_eq!(l.steps_under("fixed point"), None);
    }

    #[test]
    fn convergence_new() {
        let l = ConvergenceLoss::new(5, "fixed point");
        assert_eq!(l.steps_under("fixed point"), Some(5));
        assert!(!l.is_zero());
    }

    #[test]
    fn convergence_combine_keeps_both_furthest_derived() {
        let a = ConvergenceLoss::new(3, "fixed point");
        let b = ConvergenceLoss::new(7, "fixed point");
        let c = a.combine(b);
        assert_eq!(c.readings().len(), 2);
        assert_eq!(c.steps_under("fixed point"), Some(7));
    }

    #[test]
    fn convergence_combine_zero_is_identity() {
        let a = ConvergenceLoss::new(5, "fixed point");
        let b = a.clone().combine(ConvergenceLoss::zero());
        assert_eq!(a, b);
    }

    #[test]
    fn convergence_total_is_absorbing() {
        let t = ConvergenceLoss::total();
        let x = ConvergenceLoss::new(42, "fixed point");
        assert_eq!(t.clone().combine(x.clone()), t);
        assert_eq!(x.combine(t.clone()), t);
    }

    #[test]
    fn convergence_default_is_zero() {
        let l = ConvergenceLoss::default();
        assert!(l.is_zero());
    }

    #[test]
    fn convergence_display() {
        let l = ConvergenceLoss::new(3, "fixed point");
        assert_eq!(format!("{}", l), "3 steps from crystal under fixed point");
        let two = l.combine(ConvergenceLoss::new(1, "delta < 1e-9"));
        assert_eq!(
            format!("{}", two),
            "3 steps from crystal under fixed point; 1 steps from crystal under delta < 1e-9"
        );
        assert_eq!(
            format!("{}", ConvergenceLoss::total()),
            "never crystallizes, under any criterion"
        );
    }

    #[test]
    fn imperfect_with_convergence_loss() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"));
        assert!(i.is_maybe());
        assert_eq!(i.loss().steps_under("fixed point"), Some(3));
        assert_eq!(i.ok(), Some(42));
    }

    #[test]
    fn imperfect_convergence_map() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(10, ConvergenceLoss::new(2, "fixed point"));
        let m = i.map(|v| v * 3);
        assert_eq!(m.loss().steps_under("fixed point"), Some(2));
        assert_eq!(m.ok(), Some(30));
    }

    #[test]
    fn imperfect_convergence_compose() {
        let a: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(1, ConvergenceLoss::new(3, "fixed point"));
        let b: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(2, ConvergenceLoss::new(5, "fixed point"));
        let c = a.compose(b);
        assert!(c.is_maybe());
        assert_eq!(c.loss().steps_under("fixed point"), Some(5));
        assert_eq!(c.ok(), Some(2));
    }

    // --- ApertureLoss ---

    #[test]
    fn aperture_zero() {
        let l = ApertureLoss::zero();
        assert!(l.is_zero());
        assert!(l.total_dims().is_empty());
        assert_eq!(l.aperture(), Some(0.0));
    }

    #[test]
    fn aperture_total() {
        let l = ApertureLoss::total();
        assert!(!l.is_zero());
        assert!(l.is_all());
        assert_eq!(l.aperture(), Some(1.0));
    }

    #[test]
    fn aperture_new() {
        let l = ApertureLoss::new(vec![0, 2], 4);
        assert_eq!(l.dark_dims_under(4), Some(vec![0, 2]));
        assert_eq!(l.aperture(), Some(0.5));
        assert!(!l.is_zero());
        assert!(!l.is_all());
    }

    #[test]
    fn aperture_new_zero_total_dims() {
        let l = ApertureLoss::new(vec![], 0);
        assert!(l.is_zero());
        assert_eq!(l.aperture(), Some(0.0));
    }

    #[test]
    fn aperture_combine_unions_dims() {
        let a = ApertureLoss::new(vec![0, 2], 4);
        let b = ApertureLoss::new(vec![1, 2], 4);
        let c = a.combine(b);
        assert_eq!(c.dark_dims_under(4), Some(vec![0, 1, 2]));
        assert_eq!(c.aperture(), Some(0.75));
    }

    #[test]
    fn aperture_combine_zero_is_identity() {
        let a = ApertureLoss::new(vec![1, 3], 4);
        let b = a.clone().combine(ApertureLoss::zero());
        assert_eq!(a, b);
    }

    #[test]
    fn aperture_total_is_absorbing() {
        let t = ApertureLoss::total();
        let x = ApertureLoss::new(vec![0], 4);
        assert_eq!(x.clone().combine(t.clone()), t);
        assert_eq!(t.clone().combine(x), t);
    }

    #[test]
    fn aperture_default_is_zero() {
        let l = ApertureLoss::default();
        assert!(l.is_zero());
    }

    #[test]
    fn aperture_display() {
        let l = ApertureLoss::new(vec![0, 2], 4);
        assert_eq!(format!("{}", l), "2 of 4 dark (dims: {0, 2})");
        let two = l.combine(ApertureLoss::new(vec![1], 3));
        assert_eq!(
            format!("{}", two),
            "1 of 3 dark (dims: {1}); 2 of 4 dark (dims: {0, 2})"
        );
        assert_eq!(format!("{}", ApertureLoss::total()), "all dark");
    }

    #[test]
    fn imperfect_with_aperture_loss() {
        let i: Imperfect<Vec<f64>, String, ApertureLoss> =
            Imperfect::Maybe(vec![1.0, 0.0, 3.0, 0.0], ApertureLoss::new(vec![1, 3], 4));
        assert!(i.is_maybe());
        assert_eq!(i.loss().dark_dims_under(4), Some(vec![1, 3]));
        assert_eq!(i.loss().aperture(), Some(0.5));
    }

    #[test]
    fn imperfect_aperture_map() {
        let i: Imperfect<u32, String, ApertureLoss> =
            Imperfect::Maybe(10, ApertureLoss::new(vec![0], 3));
        let m = i.map(|v| v + 1);
        assert_eq!(m.loss().dark_dims_under(3), Some(vec![0]));
        assert_eq!(m.ok(), Some(11));
    }

    #[test]
    fn imperfect_aperture_compose() {
        let a: Imperfect<u32, String, ApertureLoss> =
            Imperfect::Maybe(1, ApertureLoss::new(vec![0], 4));
        let b: Imperfect<u32, String, ApertureLoss> =
            Imperfect::Maybe(2, ApertureLoss::new(vec![2], 4));
        let c = a.compose(b);
        assert!(c.is_maybe());
        assert_eq!(c.loss().dark_dims_under(4), Some(vec![0, 2]));
        assert_eq!(c.ok(), Some(2));
    }

    // --- RoutingLoss ---

    const ROUTER: &str = "router";

    #[test]
    fn routing_zero() {
        let l = RoutingLoss::zero();
        assert!(l.is_zero());
        assert!(l.readings().is_empty());
        assert_eq!(l.entropy_under(ROUTER), None);
    }

    #[test]
    fn routing_total() {
        let l = RoutingLoss::total();
        assert!(!l.is_zero());
        assert!(l.readings().is_all());
        assert_eq!(l.entropy_under(ROUTER), None);
        assert_eq!(l.runner_up_gap_under(ROUTER), None);
    }

    #[test]
    fn routing_new() {
        let l = RoutingLoss::new(1.5, 0.3, ROUTER);
        assert_eq!(l.entropy_under(ROUTER), Some(1.5));
        assert_eq!(l.runner_up_gap_under(ROUTER), Some(0.3));
        assert!(!l.is_zero());
    }

    #[test]
    fn routing_combine_keeps_both_most_uncertain_derived() {
        let a = RoutingLoss::new(1.0, 0.5, ROUTER);
        let b = RoutingLoss::new(2.0, 0.8, ROUTER);
        let c = a.combine(b);
        assert_eq!(c.readings().len(), 2);
        assert_eq!(c.entropy_under(ROUTER), Some(2.0));
        assert_eq!(c.runner_up_gap_under(ROUTER), Some(0.5));
    }

    #[test]
    fn routing_combine_zero_is_identity() {
        let a = RoutingLoss::new(1.5, 0.4, ROUTER);
        let c = a.clone().combine(RoutingLoss::zero());
        assert_eq!(a, c);
    }

    #[test]
    fn routing_total_is_absorbing() {
        let t = RoutingLoss::total();
        let x = RoutingLoss::new(1.0, 0.5, ROUTER);
        assert_eq!(x.clone().combine(t.clone()), t);
        assert_eq!(t.clone().combine(x), t);
    }

    #[test]
    fn routing_default_is_zero() {
        let l = RoutingLoss::default();
        assert!(l.is_zero());
    }

    #[test]
    fn routing_display() {
        let l = RoutingLoss::new(1.5, 0.3, ROUTER);
        assert_eq!(
            format!("{}", l),
            "1.5000 bits entropy, 30.0% gap under router"
        );
        let two = l.combine(RoutingLoss::new(0.5, 0.5, "other"));
        assert_eq!(
            format!("{}", two),
            "1.5000 bits entropy, 30.0% gap under router; 0.5000 bits entropy, 50.0% gap under other"
        );
        assert_eq!(
            format!("{}", RoutingLoss::total()),
            "undecidable, under any source"
        );
    }

    #[test]
    fn routing_display_passes_a_writer_failure_on() {
        struct Refuses;
        impl std::fmt::Write for Refuses {
            fn write_str(&mut self, _: &str) -> std::fmt::Result {
                Err(std::fmt::Error)
            }
        }
        let l = RoutingLoss::new(1.5, 0.3, ROUTER);
        assert_eq!(
            std::fmt::write(&mut Refuses, format_args!("{l}")),
            Err(std::fmt::Error)
        );
    }

    // --- expect, unwrap, expect_err, unwrap_err ---

    #[test]
    fn expect_and_unwrap_return_the_value_of_success_and_partial() {
        let s: Imperfect<i32, &str, VLoss> = Imperfect::True(1);
        let p: Imperfect<i32, &str, VLoss> = Imperfect::Maybe(2, vloss(&["l"]));
        assert_eq!(s.clone().expect("green"), 1);
        assert_eq!(p.clone().expect("yellow"), 2);
        assert_eq!(s.unwrap(), 1);
        assert_eq!(p.unwrap(), 2);
    }

    #[test]
    #[should_panic(expected = "needed it: Red = \"boom\"")]
    fn expect_panics_on_failure_with_the_message_and_the_error() {
        let f: Imperfect<i32, &str, VLoss> = Imperfect::False("boom", vloss(&["l"]));
        f.expect("needed it");
    }

    #[test]
    #[should_panic(expected = "called `Imperfect::unwrap()` on a Red value: Red = \"boom\"")]
    fn unwrap_panics_on_failure() {
        let f: Imperfect<i32, &str, VLoss> = Imperfect::False("boom", VLoss::zero());
        f.unwrap();
    }

    #[test]
    fn expect_err_and_unwrap_err_return_the_error_of_failure() {
        let f: Imperfect<i32, &str, VLoss> = Imperfect::False("boom", vloss(&["l"]));
        assert_eq!(f.clone().expect_err("red"), "boom");
        assert_eq!(f.unwrap_err(), "boom");
    }

    #[test]
    #[should_panic(expected = "wanted red: Green = 1")]
    fn expect_err_panics_on_success() {
        let s: Imperfect<i32, &str, VLoss> = Imperfect::True(1);
        s.expect_err("wanted red");
    }

    #[test]
    #[should_panic(expected = "wanted red: Yellow = 2")]
    fn expect_err_panics_on_partial() {
        let p: Imperfect<i32, &str, VLoss> = Imperfect::Maybe(2, vloss(&["l"]));
        p.expect_err("wanted red");
    }

    #[test]
    #[should_panic(
        expected = "called `Imperfect::unwrap_err()` on a Green/Yellow value: Green = 1"
    )]
    fn unwrap_err_panics_on_success() {
        let s: Imperfect<i32, &str, VLoss> = Imperfect::True(1);
        s.unwrap_err();
    }

    #[test]
    fn imperfect_with_routing_loss() {
        let i: Imperfect<String, String, RoutingLoss> =
            Imperfect::Maybe("gpt-4".into(), RoutingLoss::new(0.8, 0.15, ROUTER));
        assert!(i.is_maybe());
        assert_eq!(i.loss().entropy_under(ROUTER), Some(0.8));
        assert_eq!(i.loss().runner_up_gap_under(ROUTER), Some(0.15));
    }

    #[test]
    fn imperfect_routing_map() {
        let i: Imperfect<u32, String, RoutingLoss> =
            Imperfect::Maybe(10, RoutingLoss::new(0.5, 0.9, ROUTER));
        let m = i.map(|v| v * 2);
        assert_eq!(m.loss().entropy_under(ROUTER), Some(0.5));
        assert_eq!(m.ok(), Some(20));
    }

    #[test]
    fn imperfect_routing_compose() {
        let a: Imperfect<u32, String, RoutingLoss> =
            Imperfect::Maybe(1, RoutingLoss::new(0.5, 0.8, ROUTER));
        let b: Imperfect<u32, String, RoutingLoss> =
            Imperfect::Maybe(2, RoutingLoss::new(1.2, 0.3, ROUTER));
        let c = a.compose(b);
        assert!(c.is_maybe());
        assert_eq!(c.loss().entropy_under(ROUTER), Some(1.2));
        assert_eq!(c.loss().runner_up_gap_under(ROUTER), Some(0.3));
        assert_eq!(c.ok(), Some(2));
    }

    // --- eh: terni-functor bind ---

    #[test]
    fn eh_chains_success() {
        let result: Imperfect<i32, String, ConvergenceLoss> = Imperfect::True(1)
            .eh(convergence_add_one)
            .eh(convergence_add_one);
        assert_eq!(result, Imperfect::True(3));
    }

    #[test]
    fn eh_accumulates_loss() {
        let result = Imperfect::<i32, String, ConvergenceLoss>::Maybe(
            1,
            ConvergenceLoss::new(3, "fixed point"),
        )
        .eh(convergence_add_one_partial);
        assert!(result.is_maybe());
        // Joined, never collapsed: both readings are kept.
        assert_eq!(result.loss(), conv(&[3, 5]));
        assert_eq!(result.loss().steps_under("fixed point"), Some(5));
    }

    fn convergence_add_one(x: i32) -> Imperfect<i32, String, ConvergenceLoss> {
        Imperfect::True(x + 1)
    }

    fn convergence_add_one_partial(x: i32) -> Imperfect<i32, String, ConvergenceLoss> {
        Imperfect::Maybe(x + 1, ConvergenceLoss::new(5, "fixed point"))
    }

    fn convergence_fail(_: i32) -> Imperfect<i32, String, ConvergenceLoss> {
        Imperfect::False("broke".into(), ConvergenceLoss::new(0, "fixed point"))
    }

    #[test]
    fn eh_shortcircuits_on_failure() {
        let result = Imperfect::<i32, String, ConvergenceLoss>::False(
            "boom".into(),
            ConvergenceLoss::new(0, "fixed point"),
        )
        .eh(convergence_add_one);
        assert!(result.is_err());
    }

    #[test]
    fn eh_partial_then_success_stays_partial() {
        let result = Imperfect::<i32, String, ConvergenceLoss>::Maybe(
            1,
            ConvergenceLoss::new(3, "fixed point"),
        )
        .eh(convergence_add_one);
        assert!(result.is_maybe());
        assert_eq!(result.clone().ok(), Some(2));
        assert_eq!(result.loss(), ConvergenceLoss::new(3, "fixed point"));
    }

    #[test]
    fn eh_success_then_partial_becomes_partial() {
        let result =
            Imperfect::<i32, String, ConvergenceLoss>::True(1).eh(convergence_add_one_partial);
        assert!(result.is_maybe());
        assert_eq!(result.ok(), Some(2));
    }

    #[test]
    fn imp_alias_works() {
        let result = Imperfect::<i32, String, ConvergenceLoss>::True(1).imp(convergence_add_one);
        assert_eq!(result, Imperfect::True(2));
    }

    #[test]
    fn tri_alias_works() {
        let result = Imperfect::<i32, String, ConvergenceLoss>::True(1).tri(convergence_add_one);
        assert_eq!(result, Imperfect::True(2));
    }

    // --- Eh context struct ---

    #[test]
    fn eh_context_accumulates_loss() {
        let mut eh = Eh::new();
        let a: Result<i32, String> = eh.eh(Imperfect::<i32, String, ConvergenceLoss>::Maybe(
            1,
            ConvergenceLoss::new(3, "fixed point"),
        ));
        assert_eq!(a, Ok(1));
        assert_eq!(eh.loss(), Some(&ConvergenceLoss::new(3, "fixed point")));
    }

    #[test]
    fn eh_context_success_no_loss() {
        let mut eh: Eh<ConvergenceLoss> = Eh::new();
        let a = eh.eh(Imperfect::<i32, String, ConvergenceLoss>::True(1));
        assert_eq!(a, Ok(1));
        assert_eq!(eh.loss(), None);
    }

    #[test]
    fn eh_context_failure_returns_err() {
        let mut eh: Eh<ConvergenceLoss> = Eh::new();
        let a: Result<i32, String> = eh.eh(Imperfect::<i32, String, ConvergenceLoss>::False(
            "boom".into(),
            ConvergenceLoss::new(0, "fixed point"),
        ));
        assert_eq!(a, Err("boom".into()));
    }

    #[test]
    fn eh_context_combines_losses() {
        let mut eh = Eh::new();
        let _ = eh.eh(Imperfect::<i32, String, ConvergenceLoss>::Maybe(
            1,
            ConvergenceLoss::new(3, "fixed point"),
        ));
        let _ = eh.eh(Imperfect::<i32, String, ConvergenceLoss>::Maybe(
            2,
            ConvergenceLoss::new(7, "fixed point"),
        ));
        assert_eq!(eh.loss(), Some(&conv(&[3, 7])));
    }

    #[test]
    fn eh_context_finish_success_when_no_loss() {
        let eh: Eh<ConvergenceLoss> = Eh::new();
        let result: Imperfect<i32, String, ConvergenceLoss> = eh.finish(42);
        assert_eq!(result, Imperfect::True(42));
    }

    #[test]
    fn eh_context_finish_partial_when_loss() {
        let mut eh = Eh::new();
        let _ = eh.eh(Imperfect::<i32, String, ConvergenceLoss>::Maybe(
            1,
            ConvergenceLoss::new(5, "fixed point"),
        ));
        let result: Imperfect<i32, String, ConvergenceLoss> = eh.finish(42);
        assert!(result.is_maybe());
        assert_eq!(result.clone().ok(), Some(42));
    }

    #[test]
    fn eh_context_imperfect_alias() {
        let mut eh = Eh::new();
        let a = eh.imp(Imperfect::<i32, String, ConvergenceLoss>::True(1));
        assert_eq!(a, Ok(1));
    }

    #[test]
    fn eh_context_tri_alias() {
        let mut eh = Eh::new();
        let a = eh.tri(Imperfect::<i32, String, ConvergenceLoss>::True(1));
        assert_eq!(a, Ok(1));
    }

    fn example_pipeline(input: i32) -> Imperfect<i32, String, ConvergenceLoss> {
        let mut eh = Eh::new();
        let a: Result<i32, String> = eh.eh(if input > 0 {
            Imperfect::True(input)
        } else {
            Imperfect::False("negative".into(), ConvergenceLoss::new(0, "fixed point"))
        });

        match a {
            Ok(val) => eh.finish(val * 2),
            Err(_) => Imperfect::False("negative".into(), ConvergenceLoss::new(0, "fixed point")),
        }
    }

    #[test]
    fn example_pipeline_success() {
        let result = example_pipeline(5);
        assert_eq!(result, Imperfect::True(10));
    }

    #[test]
    fn example_pipeline_failure() {
        let result = example_pipeline(-1);
        assert!(result.is_err());
    }

    #[test]
    fn eh_context_default() {
        let eh: Eh<ConvergenceLoss> = Eh::default();
        assert_eq!(eh.loss(), None);
    }

    // --- False(E, L): failure carries accumulated loss ---

    #[test]
    fn failure_carries_loss_through_eh_chain() {
        // Maybe(3) -> Maybe(5) -> False: both partial losses should combine into False
        let result = Imperfect::<i32, String, ConvergenceLoss>::Maybe(
            1,
            ConvergenceLoss::new(3, "fixed point"),
        )
        .eh(|x| Imperfect::Maybe(x + 1, ConvergenceLoss::new(5, "fixed point")))
        .eh(convergence_fail);
        assert!(result.is_err());
        // False should carry max(3, 5) = 5 from the partials, combined with the failure's own zero
        assert_eq!(result.loss().steps_under("fixed point"), Some(5));
    }

    #[test]
    fn partial_then_failure_combines_losses() {
        let result = Imperfect::<i32, String, ConvergenceLoss>::Maybe(
            1,
            ConvergenceLoss::new(3, "fixed point"),
        )
        .eh(|_| {
            Imperfect::<i32, String, ConvergenceLoss>::False(
                "broke".into(),
                ConvergenceLoss::new(7, "fixed point"),
            )
        });
        assert!(result.is_err());
        // max(3, 7) = 7
        assert_eq!(result.loss().steps_under("fixed point"), Some(7));
    }

    #[test]
    fn failure_loss_returns_carried_not_total() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(3, "fixed point"));
        // Should return 3, not usize::MAX
        assert_eq!(i.loss().steps_under("fixed point"), Some(3));
    }

    #[test]
    fn failure_with_zero_loss() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::zero());
        assert!(i.loss().is_zero());
    }

    #[test]
    fn err_with_loss_returns_both() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(5, "fixed point"));
        let (e, l) = i.err_with_loss().unwrap();
        assert_eq!(e, "oops");
        assert_eq!(l.steps_under("fixed point"), Some(5));
    }

    #[test]
    fn err_with_loss_none_on_success() {
        let i: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(42);
        assert!(i.err_with_loss().is_none());
    }

    #[test]
    fn err_with_loss_none_on_partial() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"));
        assert!(i.err_with_loss().is_none());
    }

    #[test]
    fn eh_context_failure_accumulates_loss() {
        let mut eh = Eh::new();
        let _ = eh.eh(Imperfect::<i32, String, ConvergenceLoss>::Maybe(
            1,
            ConvergenceLoss::new(3, "fixed point"),
        ));
        let _ = eh.eh(Imperfect::<i32, String, ConvergenceLoss>::False(
            "boom".into(),
            ConvergenceLoss::new(5, "fixed point"),
        ));
        // False's loss accumulates into context: both readings kept.
        assert_eq!(eh.loss(), Some(&conv(&[3, 5])));
    }

    #[test]
    fn eh_context_failure_alone_carries_loss() {
        let mut eh: Eh<ConvergenceLoss> = Eh::new();
        let _ = eh.eh(Imperfect::<i32, String, ConvergenceLoss>::False(
            "boom".into(),
            ConvergenceLoss::new(7, "fixed point"),
        ));
        assert_eq!(eh.loss(), Some(&ConvergenceLoss::new(7, "fixed point")));
    }

    #[test]
    fn compose_partial_failure_combines_loss() {
        let a: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::Maybe(1, ConvergenceLoss::new(3, "fixed point"));
        let b: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("fail".into(), ConvergenceLoss::new(5, "fixed point"));
        let c = a.compose(b);
        assert!(c.is_err());
        // max(3, 5) = 5
        assert_eq!(c.loss().steps_under("fixed point"), Some(5));
    }

    #[test]
    fn compose_failure_carries_loss_through() {
        let a: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("fail".into(), ConvergenceLoss::new(4, "fixed point"));
        let b: Imperfect<u32, String, ConvergenceLoss> = Imperfect::True(2);
        let c = a.compose(b);
        assert!(c.is_err());
        assert_eq!(c.loss().steps_under("fixed point"), Some(4));
    }

    #[test]
    fn success_then_failure_carries_failure_loss() {
        let result = Imperfect::<i32, String, ConvergenceLoss>::True(1).eh(|_| {
            Imperfect::<i32, String, ConvergenceLoss>::False(
                "broke".into(),
                ConvergenceLoss::new(9, "fixed point"),
            )
        });
        assert!(result.is_err());
        assert_eq!(result.loss().steps_under("fixed point"), Some(9));
    }

    #[test]
    fn failure_propagates_through_multiple_eh() {
        let result = Imperfect::<i32, String, ConvergenceLoss>::False(
            "early".into(),
            ConvergenceLoss::new(3, "fixed point"),
        )
        .eh(convergence_add_one)
        .eh(convergence_add_one);
        assert!(result.is_err());
        assert_eq!(result.loss().steps_under("fixed point"), Some(3));
        assert_eq!(result.err(), Some("early".into()));
    }

    #[test]
    fn map_err_preserves_failure_loss() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(4, "fixed point"));
        let m = i.map_err(|e| e.len());
        assert_eq!(m.loss().steps_under("fixed point"), Some(4));
        assert_eq!(m.err(), Some(4));
    }

    #[test]
    fn as_ref_failure_preserves_loss() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(6, "fixed point"));
        let r = i.as_ref();
        assert!(r.is_err());
        assert_eq!(r.loss().steps_under("fixed point"), Some(6));
    }

    #[test]
    fn from_result_err_has_zero_loss() {
        let r: Result<u32, String> = Err("oops".into());
        let i: Imperfect<u32, String, ConvergenceLoss> = r.into();
        assert!(i.is_err());
        assert!(i.loss().is_zero());
    }

    #[test]
    fn into_result_failure_drops_loss() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(5, "fixed point"));
        let r: Result<u32, String> = i.into();
        assert_eq!(r, Err("oops".into()));
    }

    #[test]
    fn from_option_none_has_zero_loss() {
        let o: Option<u32> = None;
        let i: Imperfect<u32, (), ConvergenceLoss> = o.into();
        assert!(i.is_err());
        assert!(i.loss().is_zero());
    }

    // --- recover ---

    #[test]
    fn recover_success_passes_through() {
        let i: Imperfect<i32, String, ConvergenceLoss> = Imperfect::True(42);
        let result = i.recover(|_| Imperfect::True(0));
        assert_eq!(result, Imperfect::True(42));
    }

    #[test]
    fn recover_partial_passes_through() {
        let i: Imperfect<i32, String, ConvergenceLoss> =
            Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"));
        let result = i.recover(|_| Imperfect::True(0));
        assert_eq!(
            result,
            Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"))
        );
    }

    #[test]
    fn recover_failure_to_success_becomes_partial() {
        let i: Imperfect<i32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(5, "fixed point"));
        let result = i.recover(|_| Imperfect::True(99));
        // Recovery from failure never produces True — the loss is real
        assert_eq!(
            result,
            Imperfect::Maybe(99, ConvergenceLoss::new(5, "fixed point"))
        );
    }

    #[test]
    fn recover_failure_to_partial_combines_losses() {
        let i: Imperfect<i32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(3, "fixed point"));
        let result = i.recover(|_| Imperfect::Maybe(99, ConvergenceLoss::new(7, "fixed point")));
        // Both readings kept; the furthest under one criterion is 7.
        assert_eq!(result, Imperfect::Maybe(99, conv(&[3, 7])));
    }

    #[test]
    fn recover_failure_to_failure_combines_losses() {
        let i: Imperfect<i32, String, ConvergenceLoss> =
            Imperfect::False("first".into(), ConvergenceLoss::new(3, "fixed point"));
        let result = i
            .recover(|_| Imperfect::False("second".into(), ConvergenceLoss::new(7, "fixed point")));
        assert_eq!(result, Imperfect::False("second".into(), conv(&[3, 7])));
    }

    #[test]
    fn recover_loss_accumulation_chain() {
        // Maybe(3) -> eh fails with loss(2) -> recover succeeds with loss(1)
        let result = Imperfect::<i32, String, ConvergenceLoss>::Maybe(
            1,
            ConvergenceLoss::new(3, "fixed point"),
        )
        .eh(|_| Imperfect::False("broke".into(), ConvergenceLoss::new(2, "fixed point")))
        .recover(|_| Imperfect::Maybe(42, ConvergenceLoss::new(1, "fixed point")));
        // After eh: False with readings [3, 2]
        // After recover: Maybe(42, [3, 2, 1]); the furthest is still 3.
        assert_eq!(result, Imperfect::Maybe(42, conv(&[3, 2, 1])));
        assert_eq!(result.loss().steps_under("fixed point"), Some(3));
    }

    // --- unwrap_or_else ---

    #[test]
    fn unwrap_or_else_success_passes_through() {
        let i: Imperfect<i32, String, ConvergenceLoss> = Imperfect::True(42);
        let result = i.unwrap_or_else(|_| 0);
        assert_eq!(result, Imperfect::True(42));
    }

    #[test]
    fn unwrap_or_else_partial_passes_through() {
        let i: Imperfect<i32, String, ConvergenceLoss> =
            Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"));
        let result = i.unwrap_or_else(|_| 0);
        assert_eq!(
            result,
            Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"))
        );
    }

    #[test]
    fn unwrap_or_else_failure_becomes_partial() {
        let i: Imperfect<i32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(5, "fixed point"));
        let result = i.unwrap_or_else(|e| e.len() as i32);
        // Maybe with the failure's loss
        assert_eq!(
            result,
            Imperfect::Maybe(4, ConvergenceLoss::new(5, "fixed point"))
        );
    }

    // --- unwrap_or ---

    #[test]
    fn unwrap_or_success_passes_through() {
        let i: Imperfect<i32, String, ConvergenceLoss> = Imperfect::True(42);
        let result = i.unwrap_or(0);
        assert_eq!(result, Imperfect::True(42));
    }

    #[test]
    fn unwrap_or_partial_passes_through() {
        let i: Imperfect<i32, String, ConvergenceLoss> =
            Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"));
        let result = i.unwrap_or(0);
        assert_eq!(
            result,
            Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"))
        );
    }

    #[test]
    fn unwrap_or_failure_becomes_partial() {
        let i: Imperfect<i32, String, ConvergenceLoss> =
            Imperfect::False("oops".into(), ConvergenceLoss::new(5, "fixed point"));
        let result = i.unwrap_or(-1);
        assert_eq!(
            result,
            Imperfect::Maybe(-1, ConvergenceLoss::new(5, "fixed point"))
        );
    }

    // --- pipeline integration ---

    fn fetch(url: &str) -> Imperfect<String, String, ConvergenceLoss> {
        if url == "good" {
            Imperfect::True("data".into())
        } else {
            Imperfect::False(
                format!("404: {}", url),
                ConvergenceLoss::new(2, "fixed point"),
            )
        }
    }

    fn fetch_fallback(_url: &str) -> Imperfect<String, String, ConvergenceLoss> {
        Imperfect::Maybe("cached".into(), ConvergenceLoss::new(5, "fixed point"))
    }

    fn process(data: String) -> Imperfect<String, String, ConvergenceLoss> {
        Imperfect::True(format!("processed:{}", data))
    }

    #[test]
    fn pipeline_recover_then_eh() {
        let result = fetch("bad").recover(|_| fetch_fallback("bad")).eh(process);
        // fetch fails with loss(2)
        // recover: fallback returns Maybe("cached", 5) → combined: Maybe("cached", max(2,5)=5)
        // eh(process): True wraps, but Maybe carries loss → Maybe("processed:cached", 5)
        assert!(result.is_maybe());
        assert_eq!(result.clone().ok(), Some("processed:cached".into()));
        assert_eq!(result.loss().steps_under("fixed point"), Some(5));
    }

    #[test]
    fn pipeline_success_skips_recover() {
        let result = fetch("good")
            .recover(|_| fetch_fallback("good"))
            .eh(process);
        assert_eq!(result, Imperfect::True("processed:data".into()));
    }

    // --- Located<C> as Loss ---

    #[test]
    fn located_vec_zero() {
        let l = Located::<Vec<String>>::zero();
        assert!(l.is_zero());
        assert!(l.items().is_empty());
        assert!(!l.is_all());
    }

    #[test]
    fn located_vec_total_is_everything_not_empty() {
        let l = Located::<Vec<String>>::total();
        assert!(l.is_all());
        assert!(!l.is_zero());
        assert_ne!(l, Located::zero());
    }

    #[test]
    fn located_vec_combine_appends() {
        let a = Located::new(vec!["field_x".to_string()]);
        let b = Located::new(vec!["field_y".to_string(), "field_z".to_string()]);
        let c = a.combine(b);
        assert_eq!(c.items(), &vec!["field_x", "field_y", "field_z"]);
    }

    #[test]
    fn located_vec_combine_zero_is_identity() {
        let a = Located::new(vec!["lost".to_string()]);
        let c = a.clone().combine(Located::zero());
        assert_eq!(a, c);
    }

    #[test]
    fn located_vec_total_absorbs() {
        let a = Located::new(vec![1u32]);
        assert_eq!(a.clone().combine(Located::total()), Located::total());
        assert_eq!(Located::total().combine(a), Located::total());
    }

    #[test]
    fn located_from_items() {
        let l: Located<Vec<u32>> = vec![1u32].into();
        assert!(!l.is_zero());
        assert_eq!(l.items(), &vec![1]);
    }

    #[test]
    fn located_in_imperfect() {
        let i: Imperfect<u32, &str, Located<Vec<String>>> =
            Imperfect::Maybe(42, Located::new(vec!["dim_3 dark".into()]));
        assert!(i.is_maybe());
        assert_eq!(i.loss().items(), &vec!["dim_3 dark".to_string()]);
    }

    #[test]
    fn located_hashset_combine_unions() {
        let a = Located::new(HashSet::from(["x".to_string()]));
        let b = Located::new(HashSet::from(["x".to_string(), "y".to_string()]));
        let c = a.combine(b);
        assert_eq!(c.items().len(), 2);
        assert!(c.items().contains("x"));
        assert!(c.items().contains("y"));
        assert!(Located::<HashSet<u8>>::zero().is_zero());
    }

    #[test]
    fn located_btreeset_combine_unions_ordered() {
        let a = Located::new(BTreeSet::from([3, 1]));
        let b = Located::new(BTreeSet::from([2, 1]));
        let c = a.combine(b);
        assert_eq!(c.items().iter().copied().collect::<Vec<_>>(), vec![1, 2, 3]);
        assert!(Located::<BTreeSet<u8>>::zero().is_zero());
    }

    #[test]
    fn located_string_combine_with_separator() {
        let c = Located::new("a".to_string()).combine(Located::new("b".to_string()));
        assert_eq!(c.items(), "a; b");
        let left = Located::new(String::new()).combine(Located::new("b".to_string()));
        assert_eq!(left.items(), "b");
        let right = Located::new("a".to_string()).combine(Located::new(String::new()));
        assert_eq!(right.items(), "a");
        assert!(Located::<String>::zero().is_zero());
        assert!(!Located::<String>::total().is_zero());
    }

    // --- Readings<V, R> as Loss ---

    #[test]
    fn readings_one_and_read() {
        let r = Readings::one(1u8, "a").read(2, "b");
        assert_eq!(
            r.iter().cloned().collect::<Vec<_>>(),
            vec![(1, "a"), (2, "b")]
        );
        assert_eq!(r.len(), 2);
        assert!(!r.is_empty());
        assert!(!r.is_all());
        assert!(Readings::<u8, &str>::new().is_empty());
    }

    #[test]
    fn readings_from_measured() {
        let r: Readings<u8, &str> = Measured::new(4, "cells").into();
        assert_eq!(r, Readings::one(4, "cells"));
    }

    #[test]
    fn readings_total_absorbs() {
        let x = Readings::one(1u8, "a");
        assert_eq!(x.clone().combine(Readings::total()), Readings::total());
        assert_eq!(Readings::total().combine(x), Readings::total());
    }

    // --- (A, B) tuple as Loss ---

    type Counts = Readings<u32, &'static str>;
    type Names = Located<Vec<&'static str>>;

    #[test]
    fn tuple_zero() {
        let l = <(Counts, Names)>::zero();
        assert!(l.is_zero());
    }

    #[test]
    fn tuple_total() {
        let l = <(Counts, Names)>::total();
        assert!(l.0.is_all());
        assert!(l.1.is_all());
        assert!(!l.is_zero());
    }

    #[test]
    fn tuple_is_zero_both_must_be_zero() {
        assert!(!(Readings::one(1, "a"), Names::zero()).is_zero());
        assert!(!(Counts::zero(), Located::new(vec!["x"])).is_zero());
        assert!((Counts::zero(), Names::zero()).is_zero());
    }

    #[test]
    fn tuple_combine_independent() {
        let a = (Readings::one(3, "a"), Located::new(vec!["x"]));
        let b = (Readings::one(4, "a"), Located::new(vec!["y"]));
        let c = a.combine(b);
        assert_eq!(c.0.len(), 2);
        assert_eq!(c.1.items(), &vec!["x", "y"]);
    }

    #[test]
    fn tuple_total_is_absorbing() {
        let a = (Readings::one(10, "a"), Located::new(vec!["x"]));
        let c = a.combine(<(Counts, Names)>::total());
        assert_eq!(c, <(Counts, Names)>::total());
    }

    #[test]
    fn tuple_nested() {
        let a = (
            Readings::one(1u32, "a"),
            (Located::new(vec!["x"]), ConvergenceLoss::zero()),
        );
        let b = (
            Readings::one(2u32, "a"),
            (
                Located::new(vec!["y"]),
                ConvergenceLoss::new(3, "fixed point"),
            ),
        );
        let c = a.combine(b);
        assert_eq!(c.0.len(), 2);
        assert_eq!(c.1 .0.items(), &vec!["x", "y"]);
        assert_eq!(c.1 .1.steps_under("fixed point"), Some(3));
    }

    // --- associativity checks ---

    #[test]
    fn readings_associative() {
        let (a, b, c) = (
            Readings::one(1, "r"),
            Readings::one(2, "r"),
            Readings::one(3, "s"),
        );
        assert_eq!(
            a.clone().combine(b.clone()).combine(c.clone()),
            a.combine(b.combine(c))
        );
    }

    #[test]
    fn located_string_associative() {
        let (a, b, c) = (
            Located::new("a".to_string()),
            Located::new("b".to_string()),
            Located::new("c".to_string()),
        );
        assert_eq!(
            a.clone().combine(b.clone()).combine(c.clone()),
            a.combine(b.combine(c))
        );
    }

    #[test]
    fn located_vec_associative() {
        let (a, b, c) = (
            Located::new(vec![1]),
            Located::new(vec![2]),
            Located::new(vec![3]),
        );
        assert_eq!(
            a.clone().combine(b.clone()).combine(c.clone()),
            a.combine(b.combine(c))
        );
    }

    // --- Constructor convenience methods ---

    #[test]
    fn constructor_success() {
        let i: Imperfect<u32, String, ConvergenceLoss> = Imperfect::r#true(42);
        assert_eq!(i, Imperfect::True(42));
        assert!(i.is_ok());
        assert!(!i.is_maybe());
    }

    #[test]
    fn constructor_partial() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::maybe(42, ConvergenceLoss::new(3, "fixed point"));
        assert_eq!(
            i,
            Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"))
        );
        assert!(i.is_maybe());
        assert_eq!(i.clone().ok(), Some(42));
        assert_eq!(i.loss().steps_under("fixed point"), Some(3));
    }

    #[test]
    fn constructor_failure() {
        let i: Imperfect<u32, String, ConvergenceLoss> = Imperfect::r#false("gone".into());
        assert_eq!(i, Imperfect::False("gone".into(), ConvergenceLoss::zero()));
        assert!(i.is_err());
        assert!(i.loss().is_zero());
    }

    #[test]
    fn constructor_failure_with_loss() {
        let i: Imperfect<u32, String, ConvergenceLoss> =
            Imperfect::false_with_loss("gone".into(), ConvergenceLoss::new(5, "fixed point"));
        assert_eq!(
            i,
            Imperfect::False("gone".into(), ConvergenceLoss::new(5, "fixed point"))
        );
        assert!(i.is_err());
        assert_eq!(i.loss().steps_under("fixed point"), Some(5));
    }

    // --- IntoEh trait ---

    #[test]
    fn into_eh_imperfect_success() {
        let mut ctx: Eh<ConvergenceLoss> = Eh::new();
        let imp: Imperfect<i32, String, ConvergenceLoss> = Imperfect::True(42);
        let result = imp.into_eh(&mut ctx);
        assert_eq!(result, Ok(42));
        assert!(ctx.loss().is_none());
    }

    #[test]
    fn into_eh_imperfect_partial_accumulates_loss() {
        let mut ctx: Eh<ConvergenceLoss> = Eh::new();
        let imp: Imperfect<i32, String, ConvergenceLoss> =
            Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"));
        let result = imp.into_eh(&mut ctx);
        assert_eq!(result, Ok(42));
        assert_eq!(ctx.loss().unwrap().steps_under("fixed point"), Some(3));
    }

    #[test]
    fn into_eh_imperfect_failure() {
        let mut ctx: Eh<ConvergenceLoss> = Eh::new();
        let imp: Imperfect<i32, String, ConvergenceLoss> =
            Imperfect::False("boom".into(), ConvergenceLoss::new(2, "fixed point"));
        let result = imp.into_eh(&mut ctx);
        assert_eq!(result, Err("boom".to_string()));
        assert_eq!(ctx.loss().unwrap().steps_under("fixed point"), Some(2));
    }

    #[test]
    fn into_eh_result_ok_passes_through() {
        let mut ctx: Eh<ConvergenceLoss> = Eh::new();
        let r: Result<i32, String> = Ok(42);
        let result = IntoEh::<i32, String, ConvergenceLoss>::into_eh(r, &mut ctx);
        assert_eq!(result, Ok(42));
        assert!(ctx.loss().is_none());
    }

    #[test]
    fn into_eh_result_err_passes_through() {
        let mut ctx: Eh<ConvergenceLoss> = Eh::new();
        let r: Result<i32, String> = Err("fail".into());
        let result = IntoEh::<i32, String, ConvergenceLoss>::into_eh(r, &mut ctx);
        assert_eq!(result, Err("fail".to_string()));
        assert!(ctx.loss().is_none());
    }

    #[test]
    fn into_eh_result_does_not_accumulate_loss() {
        let mut ctx: Eh<ConvergenceLoss> = Eh::new();
        // First accumulate some loss from an Imperfect
        let imp: Imperfect<i32, String, ConvergenceLoss> =
            Imperfect::Maybe(1, ConvergenceLoss::new(5, "fixed point"));
        let _ = imp.into_eh(&mut ctx);
        // Then pass a Result through — loss should not change
        let r: Result<i32, String> = Ok(2);
        let result = IntoEh::<i32, String, ConvergenceLoss>::into_eh(r, &mut ctx);
        assert_eq!(result, Ok(2));
        assert_eq!(ctx.loss().unwrap().steps_under("fixed point"), Some(5));
    }

    // --- Eh::into_loss ---

    #[test]
    fn eh_into_loss_none_when_no_loss() {
        let ctx: Eh<ConvergenceLoss> = Eh::new();
        assert!(ctx.into_loss().is_none());
    }

    #[test]
    fn eh_into_loss_some_when_loss_accumulated() {
        let mut ctx: Eh<ConvergenceLoss> = Eh::new();
        let _ = ctx.eh(Imperfect::<i32, String, ConvergenceLoss>::Maybe(
            1,
            ConvergenceLoss::new(7, "fixed point"),
        ));
        let loss = ctx.into_loss();
        assert!(loss.is_some());
        assert_eq!(loss.unwrap().steps_under("fixed point"), Some(7));
    }

    // --- eh! macro tests ---

    #[cfg(feature = "macros")]
    mod eh_macro {
        use crate::{eh, ConvergenceLoss, Imperfect};

        #[test]
        fn all_success_returns_success() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let a = Imperfect::<i32, String, ConvergenceLoss>::True(1)?;
                let b = Imperfect::<i32, String, ConvergenceLoss>::True(a + 1)?;
                b + 1
            };
            assert_eq!(result, Imperfect::True(3));
        }

        #[test]
        fn partial_accumulates_loss() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let a = Imperfect::<i32, String, ConvergenceLoss>::True(1)?;
                let b = Imperfect::<i32, String, ConvergenceLoss>::Maybe(a + 1, ConvergenceLoss::new(3, "fixed point"))?;
                b + 1
            };
            // a=1, b=a+1=2, tail=b+1=3
            assert!(result.is_maybe());
            assert_eq!(result.loss().steps_under("fixed point"), Some(3));
            assert_eq!(result.ok(), Some(3));
        }

        #[test]
        fn multiple_partials_combine_loss() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let a = Imperfect::<i32, String, ConvergenceLoss>::Maybe(1, ConvergenceLoss::new(2, "fixed point"))?;
                let b = Imperfect::<i32, String, ConvergenceLoss>::Maybe(a + 1, ConvergenceLoss::new(5, "fixed point"))?;
                b + 1
            };
            // a=1, b=a+1=2, tail=b+1=3
            assert!(result.is_maybe());
            // ConvergenceLoss combines with max
            assert_eq!(result.loss().steps_under("fixed point"), Some(5));
            assert_eq!(result.ok(), Some(3));
        }

        #[test]
        fn failure_short_circuits() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let _a = Imperfect::<i32, String, ConvergenceLoss>::False(
                    "boom".into(),
                    ConvergenceLoss::new(2, "fixed point"),
                )?;
                // Never reached: if it were, the result would be True(0).
                0
            };
            assert!(result.is_err());
            assert_eq!(result.err(), Some("boom".to_string()));
        }

        #[test]
        fn failure_after_partial_carries_accumulated_loss() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let a = Imperfect::<i32, String, ConvergenceLoss>::Maybe(1, ConvergenceLoss::new(3, "fixed point"))?;
                let _b = Imperfect::<i32, String, ConvergenceLoss>::False(
                    "fail".into(),
                    ConvergenceLoss::new(7, "fixed point"),
                )?;
                a
            };
            assert!(result.is_err());
            assert_eq!(result.err(), Some("fail".to_string()));
            // Loss = max(3, 7) = 7 (from Eh accumulation of partial + failure)
        }

        #[test]
        fn mixed_imperfect_and_result() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let a = Imperfect::<i32, String, ConvergenceLoss>::Maybe(10, ConvergenceLoss::new(2, "fixed point"))?;
                let b: i32 = Ok::<i32, String>(a + 5)?;
                Imperfect::<i32, String, ConvergenceLoss>::True(b)?
            };
            assert!(result.is_maybe());
            assert_eq!(result.loss().steps_under("fixed point"), Some(2));
            assert_eq!(result.ok(), Some(15));
        }

        #[test]
        fn result_err_short_circuits() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let _a: i32 = Err::<i32, String>("nope".into())?;
                // Never reached: if it were, the result would be True(0).
                0
            };
            assert!(result.is_err());
            assert_eq!(result.err(), Some("nope".to_string()));
        }

        #[test]
        fn single_expression_no_semicolons() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                Imperfect::<i32, String, ConvergenceLoss>::Maybe(42, ConvergenceLoss::new(1, "fixed point"))?
            };
            assert!(result.is_maybe());
            assert_eq!(result.loss().steps_under("fixed point"), Some(1));
            assert_eq!(result.ok(), Some(42));
        }

        #[test]
        fn nested_eh_blocks() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let inner: Imperfect<i32, String, ConvergenceLoss> = eh! {
                    let x = Imperfect::<i32, String, ConvergenceLoss>::Maybe(10, ConvergenceLoss::new(2, "fixed point"))?;
                    x + 1
                };
                // inner is Maybe(11, ConvergenceLoss::new(2, "fixed point"))
                let v = inner?;
                v + 5
            };
            assert!(result.is_maybe());
            assert_eq!(result.loss().steps_under("fixed point"), Some(2));
            assert_eq!(result.ok(), Some(16));
        }

        #[test]
        fn multiple_try_on_different_lines() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let a = Imperfect::<i32, String, ConvergenceLoss>::Maybe(1, ConvergenceLoss::new(1, "fixed point"))?;
                let b = Imperfect::<i32, String, ConvergenceLoss>::Maybe(2, ConvergenceLoss::new(3, "fixed point"))?;
                let c = Imperfect::<i32, String, ConvergenceLoss>::Maybe(3, ConvergenceLoss::new(7, "fixed point"))?;
                a + b + c
            };
            assert!(result.is_maybe());
            // ConvergenceLoss combines with max: max(1, 3, 7) = 7
            assert_eq!(result.loss().steps_under("fixed point"), Some(7));
            assert_eq!(result.ok(), Some(6));
        }

        #[test]
        fn failure_on_first_try_no_prior_loss() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let _a = Imperfect::<i32, String, ConvergenceLoss>::False(
                    "first".into(),
                    ConvergenceLoss::new(0, "fixed point"),
                )?;
                42
            };
            assert!(result.is_err());
            // No prior accumulated loss — failure's own loss (0) is used
            assert_eq!(result.loss().steps_under("fixed point"), Some(0));
            assert_eq!(result.err(), Some("first".to_string()));
        }

        #[test]
        fn try_inside_closure_within_eh() {
            let result: Imperfect<Vec<i32>, String, ConvergenceLoss> = eh! {
                let items = vec![1, 2, 3];
                let mapped: Result<Vec<i32>, String> = items
                    .into_iter()
                    .map(|x| {
                        let v = Imperfect::<i32, String, ConvergenceLoss>::Maybe(
                            x * 2,
                            ConvergenceLoss::new(1, "fixed point"),
                        )?;
                        Ok(v)
                    })
                    .collect();
                let vals = mapped?;
                vals
            };
            // The closure's ? operations accumulate loss into __eh_ctx
            assert!(result.is_maybe());
            assert_eq!(result.ok(), Some(vec![2, 4, 6]));
        }

        // --- rescue: the 6- move (renamed from recover) ---

        #[test]
        fn rescue_basic_from_failure() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let a = Imperfect::<i32, String, ConvergenceLoss>::False(
                    "boom".into(),
                    ConvergenceLoss::new(3, "fixed point"),
                )?;
                a + 1

                rescue |_e| {
                    42
                }
            };
            assert!(result.is_maybe());
            assert_eq!(result.loss().steps_under("fixed point"), Some(3));
            assert_eq!(result.ok(), Some(42));
        }

        #[test]
        fn rescue_accumulated_loss_carries() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let a = Imperfect::<i32, String, ConvergenceLoss>::Maybe(
                    1,
                    ConvergenceLoss::new(5, "fixed point"),
                )?;
                let _b = Imperfect::<i32, String, ConvergenceLoss>::False(
                    "boom".into(),
                    ConvergenceLoss::new(3, "fixed point"),
                )?;
                a

                rescue |_e| {
                    99
                }
            };
            assert!(result.is_maybe());
            // ConvergenceLoss combines with max: max(5, 3) = 5
            assert_eq!(result.loss().steps_under("fixed point"), Some(5));
            assert_eq!(result.ok(), Some(99));
        }

        #[test]
        fn rescue_uses_error() {
            let result: Imperfect<String, String, ConvergenceLoss> = eh! {
                Imperfect::<String, String, ConvergenceLoss>::False(
                    "the error".into(),
                    ConvergenceLoss::new(0, "fixed point"),
                )?

                rescue |e| {
                    format!("rescued from: {}", e)
                }
            };
            assert!(result.is_maybe());
            assert_eq!(result.loss().steps_under("fixed point"), Some(0));
            assert_eq!(result.ok(), Some("rescued from: the error".to_string()));
        }

        #[test]
        fn rescue_not_triggered_on_success() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let a = Imperfect::<i32, String, ConvergenceLoss>::True(42)?;
                a

                rescue |_e| {
                    0 // should never run
                }
            };
            assert_eq!(result, Imperfect::True(42));
        }

        // --- recover: the 7-9 move (Maybe handler) ---

        #[test]
        fn recover_transforms_partial_value() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let a = Imperfect::<i32, String, ConvergenceLoss>::Maybe(
                    10,
                    ConvergenceLoss::new(3, "fixed point"),
                )?;
                a + 5

                recover |value, _loss| {
                    value * 2
                }
            };
            assert!(result.is_maybe());
            assert_eq!(result.loss().steps_under("fixed point"), Some(3)); // loss unchanged
            assert_eq!(result.ok(), Some(30)); // (10 + 5) * 2
        }

        #[test]
        fn recover_receives_accumulated_loss() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let a = Imperfect::<i32, String, ConvergenceLoss>::Maybe(
                    1,
                    ConvergenceLoss::new(5, "fixed point"),
                )?;
                let b = Imperfect::<i32, String, ConvergenceLoss>::Maybe(
                    a + 1,
                    ConvergenceLoss::new(3, "fixed point"),
                )?;
                b

                recover |value, loss| {
                    value + loss.steps_under("fixed point").unwrap_or(0) as i32
                }
            };
            assert!(result.is_maybe());
            // ConvergenceLoss combines with max: max(5, 3) = 5
            assert_eq!(result.loss().steps_under("fixed point"), Some(5));
            assert_eq!(result.ok(), Some(2 + 5)); // value=2, steps under "fixed point" = 5
        }

        /// One `eh!` with a recover branch that adds 100: the tests below
        /// run it on every arm, so the branch that must not run on True
        /// or False is the same code that runs on Maybe.
        fn recovered(
            input: Imperfect<i32, String, ConvergenceLoss>,
        ) -> Imperfect<i32, String, ConvergenceLoss> {
            eh! {
                let a = input?;
                a

                recover |value, _loss| {
                    value + 100
                }
            }
        }

        /// The same, with a rescue branch that gives -1.
        fn recovered_or_rescued(
            input: Imperfect<i32, String, ConvergenceLoss>,
        ) -> Imperfect<i32, String, ConvergenceLoss> {
            eh! {
                let a = input?;
                a

                recover |value, _loss| {
                    value + 100
                }

                rescue |_error| {
                    -1
                }
            }
        }

        #[test]
        fn recover_runs_on_partial() {
            assert_eq!(
                recovered(Imperfect::Maybe(42, ConvergenceLoss::new(3, "fixed point"))),
                Imperfect::Maybe(142, ConvergenceLoss::new(3, "fixed point"))
            );
        }

        #[test]
        fn recover_not_triggered_on_success() {
            assert_eq!(recovered(Imperfect::True(42)), Imperfect::True(42));
        }

        #[test]
        fn recover_not_triggered_on_failure() {
            // When there's no rescue branch, failure propagates even with recover
            let result = recovered(Imperfect::False(
                "boom".into(),
                ConvergenceLoss::new(3, "fixed point"),
            ));
            assert!(result.is_err());
            assert_eq!(result.err(), Some("boom".into()));
        }

        // --- both: recover + rescue together ---

        #[test]
        fn both_recover_handles_partial_rescue_handles_failure() {
            // Maybe path: recover runs
            let partial_result =
                recovered_or_rescued(Imperfect::Maybe(10, ConvergenceLoss::new(2, "fixed point")));
            assert!(partial_result.is_maybe());
            assert_eq!(partial_result.loss().steps_under("fixed point"), Some(2));
            assert_eq!(partial_result.ok(), Some(110));

            // False path: rescue runs
            let failure_result = recovered_or_rescued(Imperfect::False(
                "boom".into(),
                ConvergenceLoss::new(5, "fixed point"),
            ));
            assert!(failure_result.is_maybe());
            assert_eq!(failure_result.loss().steps_under("fixed point"), Some(5));
            assert_eq!(failure_result.ok(), Some(-1));
        }

        #[test]
        fn both_success_passes_through_both() {
            assert_eq!(
                recovered_or_rescued(Imperfect::True(42)),
                Imperfect::True(42)
            );
        }

        // --- neither: unchanged behavior ---

        #[test]
        fn neither_unchanged_behavior() {
            let result: Imperfect<i32, String, ConvergenceLoss> = eh! {
                let a = Imperfect::<i32, String, ConvergenceLoss>::True(1)?;
                a + 1
            };
            assert_eq!(result, Imperfect::True(2));
        }
    }

    // --- Serde feature tests ---

    #[cfg(feature = "serde")]
    mod serde_tests {
        use super::*;

        #[test]
        fn success_serializes_as_status_success() {
            let v: Imperfect<i32, String, ConvergenceLoss> = Imperfect::True(42);
            let json = serde_json::to_value(&v).unwrap();
            assert_eq!(json["status"], "true");
        }

        #[test]
        fn partial_serializes_with_loss() {
            let v = Imperfect::<i32, String, ConvergenceLoss>::Maybe(
                42,
                ConvergenceLoss::new(3, "fixed point"),
            );
            let json = serde_json::to_value(&v).unwrap();
            assert_eq!(json["status"], "maybe");
            assert!(
                json.get("loss").is_some(),
                "loss must be present, got: {}",
                json
            );
        }

        #[test]
        fn failure_serializes_with_loss() {
            let v: Imperfect<i32, String, ConvergenceLoss> =
                Imperfect::False("gone".into(), ConvergenceLoss::new(5, "fixed point"));
            let json = serde_json::to_value(&v).unwrap();
            assert_eq!(json["status"], "false");
        }

        #[test]
        fn roundtrip_success() {
            let v: Imperfect<i32, String, ConvergenceLoss> = Imperfect::True(42);
            let json_str = serde_json::to_string(&v).unwrap();
            let deserialized: Imperfect<i32, String, ConvergenceLoss> =
                serde_json::from_str(&json_str).unwrap();
            assert_eq!(deserialized, v);
        }

        #[test]
        fn roundtrip_partial() {
            let v = Imperfect::<i32, String, ConvergenceLoss>::Maybe(
                42,
                ConvergenceLoss::new(3, "fixed point"),
            );
            let json_str = serde_json::to_string(&v).unwrap();
            let deserialized: Imperfect<i32, String, ConvergenceLoss> =
                serde_json::from_str(&json_str).unwrap();
            assert_eq!(deserialized, v);
        }

        #[test]
        fn roundtrip_failure() {
            let v: Imperfect<i32, String, ConvergenceLoss> =
                Imperfect::False("gone".into(), ConvergenceLoss::new(5, "fixed point"));
            let json_str = serde_json::to_string(&v).unwrap();
            let deserialized: Imperfect<i32, String, ConvergenceLoss> =
                serde_json::from_str(&json_str).unwrap();
            assert_eq!(deserialized, v);
        }

        #[test]
        fn partial_not_collapsed_to_success() {
            let v = Imperfect::<i32, String, ConvergenceLoss>::Maybe(
                42,
                ConvergenceLoss::new(3, "fixed point"),
            );
            let json = serde_json::to_value(&v).unwrap();
            // Three-state semantics: Maybe is NOT True
            assert_ne!(json["status"], "true");
            assert_eq!(json["status"], "maybe");
        }
    }
}
