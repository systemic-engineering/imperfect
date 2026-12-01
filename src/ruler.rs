//! Losses that carry their ruler, and located losses with an absorbing total.
//!
//! Stub (🔴): the shapes exist so the laws can name them; the values are
//! wrong on purpose. `Located::total()` is its `zero()` (as `Vec`'s was), and
//! `Readings::combine` nets two readings under one ruler.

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
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
        Located::new(C::default())
    }

    fn is_zero(&self) -> bool {
        !self.all && self.items.is_empty()
    }

    fn combine(mut self, other: Self) -> Self {
        self.items.unite(other.items);
        self.all = self.all || other.all;
        self
    }
}

/// One value taken under a named ruler.
#[derive(Clone, Debug, PartialEq, Eq)]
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
#[derive(Clone, Debug, PartialEq, Eq)]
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

    /// The sum of the readings under `ruler`.
    pub fn sum_under(&self, _ruler: &R) -> Option<V>
    where
        V: Clone + Add<Output = V>,
    {
        let mut it = self.readings.iter().map(|(v, _)| v.clone());
        let first = it.next()?;
        Some(it.fold(first, |a, b| a + b))
    }
}

impl<V: Clone + Add<Output = V>, R: Clone + PartialEq> Loss for Readings<V, R> {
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
        for (v, r) in other.readings {
            match self.readings.iter_mut().find(|(_, s)| *s == r) {
                Some(slot) => slot.0 = slot.0.clone() + v,
                None => self.readings.push((v, r)),
            }
        }
        self.all = self.all || other.all;
        self
    }
}
