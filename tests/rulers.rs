//! T3 and T4 (standing-002, rule 1: no number without its ruler).
//!
//! - No bare numeric `Loss`: `usize`, `u64` and `f64` are not losses.
//! - `ConvergenceLoss` carries its criterion, `RoutingLoss` its distribution's
//!   source, `ApertureLoss` its `total_dims`; `aperture` is derived per ruler,
//!   never stored and never maxed across dimension counts.
//! - `Metric::distance_to` returns a value under its ruler.

use terni::{ApertureLoss, ConvergenceLoss, Loss, Measured, Metric, Readings, RoutingLoss};

/// Compiles only if `$ty` does not implement `Loss` (an ambiguous impl
/// otherwise: the `static_assertions` trick).
macro_rules! assert_not_loss {
    ($ty:ty) => {{
        trait AmbiguousIfLoss<A> {
            fn some_item() {}
        }
        impl<T: ?Sized> AmbiguousIfLoss<()> for T {}
        #[allow(dead_code)]
        struct Invalid;
        impl<T: ?Sized + Loss> AmbiguousIfLoss<Invalid> for T {}
        let _ = <$ty as AmbiguousIfLoss<_>>::some_item;
    }};
}

#[test]
fn no_bare_number_is_a_loss() {
    assert_not_loss!(usize);
    assert_not_loss!(u64);
    assert_not_loss!(f64);
}

// --- ConvergenceLoss: the criterion is the ruler ---

#[test]
fn convergence_carries_its_criterion() {
    let loss = ConvergenceLoss::new(3, "fixed point");
    assert_eq!(
        loss.readings().iter().cloned().collect::<Vec<_>>(),
        vec![(3, String::from("fixed point"))]
    );
    assert_eq!(loss.steps_under("fixed point"), Some(3));
}

#[test]
fn convergence_never_adds_steps() {
    let loss =
        ConvergenceLoss::new(3, "fixed point").combine(ConvergenceLoss::new(3, "fixed point"));
    // Two readings; the furthest under one criterion is 3, never 6.
    assert_eq!(loss.readings().len(), 2);
    assert_eq!(loss.steps_under("fixed point"), Some(3));
}

#[test]
fn convergence_furthest_under_one_criterion() {
    let loss = ConvergenceLoss::new(3, "c").combine(ConvergenceLoss::new(5, "c"));
    assert_eq!(loss.steps_under("c"), Some(5));
}

#[test]
fn convergence_steps_across_criteria_is_none() {
    let loss =
        ConvergenceLoss::new(3, "fixed point").combine(ConvergenceLoss::new(5, "delta < 1e-9"));
    assert_eq!(loss.steps_under("fixed point"), None);
    assert_eq!(loss.steps_under("delta < 1e-9"), None);
    assert_eq!(ConvergenceLoss::new(3, "a").steps_under("b"), None);
}

#[test]
fn convergence_zero_steps_is_no_loss_but_keeps_its_criterion() {
    let loss = ConvergenceLoss::new(0, "fixed point");
    assert!(loss.is_zero());
    assert_eq!(loss.steps_under("fixed point"), Some(0));
    assert!(!ConvergenceLoss::total().is_zero());
    assert_eq!(ConvergenceLoss::total().steps_under("fixed point"), None);
}

// --- RoutingLoss: the distribution's source is the ruler ---

#[test]
fn routing_carries_its_source() {
    let loss = RoutingLoss::new(1.5, 0.25, "router-v2");
    assert_eq!(loss.readings().len(), 1);
    assert_eq!(loss.entropy_under("router-v2"), Some(1.5));
    assert_eq!(loss.runner_up_gap_under("router-v2"), Some(0.25));
}

#[test]
fn routing_across_sources_is_none() {
    let loss = RoutingLoss::new(1.5, 0.25, "a").combine(RoutingLoss::new(0.5, 0.75, "b"));
    assert_eq!(loss.readings().len(), 2);
    assert_eq!(loss.entropy_under("a"), None);
    assert_eq!(loss.runner_up_gap_under("b"), None);
}

#[test]
fn routing_under_one_source_takes_the_most_uncertain() {
    let loss = RoutingLoss::new(1.5, 0.25, "a").combine(RoutingLoss::new(0.5, 0.75, "a"));
    assert_eq!(loss.entropy_under("a"), Some(1.5));
    assert_eq!(loss.runner_up_gap_under("a"), Some(0.25));
}

#[test]
fn routing_certain_is_no_loss() {
    assert!(RoutingLoss::new(0.0, 1.0, "a").is_zero());
    assert!(!RoutingLoss::new(0.1, 1.0, "a").is_zero());
}

// --- ApertureLoss: total_dims is the ruler, aperture is derived ---

#[test]
fn aperture_carries_total_dims() {
    let loss = ApertureLoss::new(vec![1, 3], 4);
    assert_eq!(loss.total_dims(), vec![4]);
    assert_eq!(loss.dark_dims_under(4), Some(vec![1, 3]));
    assert_eq!(loss.dark_dims_under(5), None);
    assert_eq!(loss.aperture(), Some(0.5));
}

#[test]
fn aperture_is_derived_from_the_union_never_maxed() {
    // Union {0, 1} of 4 dims: 0.5. A max of the two fractions would read 0.25.
    let loss = ApertureLoss::new(vec![0], 4).combine(ApertureLoss::new(vec![1], 4));
    assert_eq!(loss.aperture(), Some(0.5));
    assert_eq!(loss.dark_dims_under(4), Some(vec![0, 1]));
}

#[test]
fn aperture_across_dimension_counts_is_none() {
    // dim 0 of 2 and dim 1 of 4 are not one space: no fraction, no max.
    let loss = ApertureLoss::new(vec![0], 2).combine(ApertureLoss::new(vec![1], 4));
    assert_eq!(loss.aperture(), None);
    assert_eq!(loss.total_dims(), vec![2, 4]);
    assert_eq!(loss.dark_dims_under(2), Some(vec![0]));
    assert_eq!(loss.dark_dims_under(4), Some(vec![1]));
}

#[test]
fn aperture_nothing_and_everything() {
    assert_eq!(ApertureLoss::zero().aperture(), Some(0.0));
    assert_eq!(ApertureLoss::total().aperture(), Some(1.0));
    assert!(ApertureLoss::new(vec![], 4).is_zero());
    assert_eq!(ApertureLoss::new(vec![], 4).total_dims(), vec![4]);
}

// --- T4: Metric names its ruler ---

/// A point on a line, with its distance taken in whole cells.
#[derive(Clone, Debug, Default, PartialEq)]
struct Cell(Readings<u32, &'static str>, i64);

impl Loss for Cell {
    fn zero() -> Self {
        Cell(Readings::zero(), 0)
    }
    fn total() -> Self {
        Cell(Readings::total(), 0)
    }
    fn is_zero(&self) -> bool {
        self.0.is_zero()
    }
    fn combine(self, other: Self) -> Self {
        Cell(self.0.combine(other.0), self.1)
    }
}

impl Metric for Cell {
    type Value = u64;
    type Ruler = &'static str;

    fn is_non_negative(&self) -> bool {
        true
    }

    fn distance_to(&self, other: &Self) -> Measured<u64, &'static str> {
        Measured::new(self.1.abs_diff(other.1), "cells")
    }

    fn triangle(&self, b: &Self, c: &Self) -> bool {
        let (ab, bc, ac) = (self.distance_to(b), b.distance_to(c), self.distance_to(c));
        ab.ruler == bc.ruler && bc.ruler == ac.ruler && ac.value <= ab.value + bc.value
    }
}

#[test]
fn a_metric_distance_names_its_ruler() {
    let (a, b) = (Cell(Readings::zero(), 1), Cell(Readings::zero(), 4));
    let d = a.distance_to(&b);
    assert_eq!(d, Measured::new(3, "cells"));
    assert_eq!(d.ruler, "cells");
    assert!(a.triangle(&b, &Cell(Readings::zero(), -2)));
}
