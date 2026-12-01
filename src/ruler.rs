//! Losses that carry their ruler, and located losses with an absorbing total.
//!
//! Standing order 002, rule 1: no number without its ruler. Rule 3: no
//! number as a gate. A loss here is one of two shapes:
//!
//! - **Located** ([`Located`]): the items that locate what was lost (events,
//!   addresses, names), and a flag for "everything". `total()` is the flag,
//!   never the empty collection, so a total loss never reads as no loss.
//! - **Read** ([`Readings`]): values, each under the ruler it was taken in.
//!   `combine` is the union of readings. It never adds two values, not even
//!   under one ruler: an event is not a gauge. A sum under one ruler is a
//!   derived magnitude, asked for by name ([`Readings::sum_under`]), and it
//!   is `None` when the readings mix rulers.
//!
//! Both follow prism's precedent (`Tail { opaque }`, `Sampled { total }`):
//! the absorbing total is a flag, and a combine with it is total.

use crate::Loss;
use std::collections::{BTreeSet, HashSet};
use std::hash::Hash;
use std::ops::Add;

/// A collection whose items locate what was lost.
pub trait Items: Clone + Default {
    /// Whether no item is located.
    fn is_empty(&self) -> bool;

    /// Take every item of `other` into `self`.
    fn unite(&mut self, other: Self);
}

impl<T: Clone> Items for Vec<T> {
    fn is_empty(&self) -> bool {
        Vec::is_empty(self)
    }

    fn unite(&mut self, other: Self) {
        self.extend(other);
    }
}

impl<T: Eq + Hash + Clone> Items for HashSet<T> {
    fn is_empty(&self) -> bool {
        HashSet::is_empty(self)
    }

    fn unite(&mut self, other: Self) {
        self.extend(other);
    }
}

impl<T: Ord + Clone> Items for BTreeSet<T> {
    fn is_empty(&self) -> bool {
        BTreeSet::is_empty(self)
    }

    fn unite(&mut self, other: Self) {
        self.extend(other);
    }
}

impl Items for String {
    fn is_empty(&self) -> bool {
        String::is_empty(self)
    }

    fn unite(&mut self, other: Self) {
        if !self.is_empty() && !other.is_empty() {
            self.push_str("; ");
        }
        self.push_str(&other);
    }
}

/// A located loss: the items that locate what was lost, and whether
/// everything was.
///
/// `zero()` is no item and not everything. `total()` is everything, located
/// or not; it absorbs under `combine` (the located items are subsumed by
/// "everything"). `combine` otherwise unites the items ([`Items::unite`]).
///
/// ```rust
/// use terni::{Located, Loss};
///
/// let lost = Located::new(vec!["a"]).combine(Located::new(vec!["b"]));
/// assert_eq!(lost.items(), &vec!["a", "b"]);
/// assert!(!Located::<Vec<&str>>::total().is_zero());
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Located<C> {
    items: C,
    all: bool,
}

impl<C: Items> Located<C> {
    /// A located loss of exactly these items.
    pub fn new(items: C) -> Self {
        Located { items, all: false }
    }

    /// The located items.
    pub fn items(&self) -> &C {
        &self.items
    }

    /// Whether everything was lost, located or not.
    pub fn is_all(&self) -> bool {
        self.all
    }
}

impl<C: Items> From<C> for Located<C> {
    fn from(items: C) -> Self {
        Located::new(items)
    }
}

impl<C: Items> Loss for Located<C> {
    fn zero() -> Self {
        Located::new(C::default())
    }

    fn total() -> Self {
        Located {
            items: C::default(),
            all: true,
        }
    }

    fn is_zero(&self) -> bool {
        !self.all && self.items.is_empty()
    }

    fn combine(mut self, other: Self) -> Self {
        if self.all || other.all {
            return Self::total();
        }
        self.items.unite(other.items);
        self
    }
}

/// One value taken under a named ruler.
///
/// What [`Metric::distance_to`](crate::Metric::distance_to) returns: a
/// distance is a number, and a number names its ruler.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Measured<V, R> {
    /// The value.
    pub value: V,
    /// The ruler it was taken under.
    pub ruler: R,
}

impl<V, R> Measured<V, R> {
    /// A value under its ruler.
    pub fn new(value: V, ruler: R) -> Self {
        Measured { value, ruler }
    }
}

/// A located set of readings, each a value under its ruler, and whether
/// everything was lost.
///
/// `R` is the ruler's identity: the metric, threshold or horizon a value was
/// taken in, and who chose it. terni keeps it generic (prism uses its `Oid`).
///
/// `combine` is the union of readings, in order, and keeps an equal reading
/// twice (two events, not one gauge). It never adds two values. `total()`
/// is everything, read or not; it absorbs.
///
/// ```rust
/// use terni::{Loss, Readings};
///
/// let r = Readings::one(2, "bits").combine(Readings::one(3, "bits"));
/// assert_eq!(r.len(), 2);                 // joined, not netted
/// assert_eq!(r.sum_under(&"bits"), Some(5)); // a sum only when asked
///
/// let mixed = r.combine(Readings::one(1, "nats"));
/// assert_eq!(mixed.sum_under(&"bits"), None); // never across rulers
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Readings<V, R> {
    readings: Vec<(V, R)>,
    all: bool,
}

impl<V, R> Default for Readings<V, R> {
    fn default() -> Self {
        Readings {
            readings: Vec::new(),
            all: false,
        }
    }
}

impl<V, R> Readings<V, R> {
    /// No readings.
    pub fn new() -> Self {
        Self::default()
    }

    /// One reading.
    pub fn one(value: V, ruler: R) -> Self {
        Readings {
            readings: vec![(value, ruler)],
            all: false,
        }
    }

    /// The readings, in the order they were taken.
    pub fn iter(&self) -> std::slice::Iter<'_, (V, R)> {
        self.readings.iter()
    }

    /// How many readings are kept.
    pub fn len(&self) -> usize {
        self.readings.len()
    }

    /// Whether no reading is kept.
    pub fn is_empty(&self) -> bool {
        self.readings.is_empty()
    }

    /// Whether everything was lost, read or not.
    pub fn is_all(&self) -> bool {
        self.all
    }

    /// Add one more reading.
    pub fn read(mut self, value: V, ruler: R) -> Self {
        self.readings.push((value, ruler));
        self
    }

    /// The sum of the readings, if every one was taken under `ruler`.
    ///
    /// A derived magnitude, never what `combine` does. `None` when the
    /// readings mix rulers or name another one, when there is no reading,
    /// and when everything was lost (no finite sum names that).
    pub fn sum_under(&self, ruler: &R) -> Option<V>
    where
        V: Clone + Add<Output = V>,
        R: PartialEq,
    {
        if self.all || self.readings.iter().any(|(_, r)| r != ruler) {
            return None;
        }
        let mut values = self.readings.iter().map(|(v, _)| v.clone());
        let first = values.next()?;
        Some(values.fold(first, |a, b| a + b))
    }
}

impl<V, R> From<Measured<V, R>> for Readings<V, R> {
    fn from(m: Measured<V, R>) -> Self {
        Readings::one(m.value, m.ruler)
    }
}

impl<V: Clone, R: Clone> Loss for Readings<V, R> {
    fn zero() -> Self {
        Self::default()
    }

    fn total() -> Self {
        Readings {
            readings: Vec::new(),
            all: true,
        }
    }

    fn is_zero(&self) -> bool {
        !self.all && self.readings.is_empty()
    }

    fn combine(mut self, other: Self) -> Self {
        if self.all || other.all {
            return Self::total();
        }
        self.readings.extend(other.readings);
        self
    }
}
