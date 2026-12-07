//! The three arms by their names: `True`, `Maybe`, `False` (prism-034).
//!
//! `True` holds and carries its value. `Maybe` is a value with what it cost.
//! `False` is nonsense, refused, or couldn't be computed: never "refuted".

use terni::{ConvergenceLoss, Imperfect, Loss};

type I = Imperfect<i32, &'static str, ConvergenceLoss>;

fn cost(steps: usize) -> ConvergenceLoss {
    ConvergenceLoss::new(steps, "fixed point")
}

#[test]
fn true_holds_and_carries_its_value() {
    let t: I = Imperfect::True(1);
    assert!(t.is_ok());
    assert!(!t.is_maybe());
    assert!(!t.is_err());
    assert_eq!(t, I::r#true(1));
    assert_eq!(t.ok(), Some(1));
}

#[test]
fn maybe_is_a_value_with_what_it_cost() {
    let m: I = Imperfect::Maybe(1, cost(3));
    assert!(m.is_ok());
    assert!(m.is_maybe());
    assert_eq!(m, I::maybe(1, cost(3)));
    assert_eq!(m.loss().steps_under("fixed point"), Some(3));
    assert_eq!(m.ok(), Some(1));
}

#[test]
fn false_carries_no_value_but_its_cost() {
    let f: I = Imperfect::False("nonsense", cost(2));
    assert!(f.is_err());
    assert!(!f.is_maybe());
    assert_eq!(f, I::false_with_loss("nonsense", cost(2)));
    assert_eq!(
        I::r#false("refused"),
        Imperfect::False("refused", ConvergenceLoss::zero())
    );
    assert_eq!(f.err(), Some("nonsense"));
}

#[test]
fn true_then_maybe_is_maybe_and_false_short_circuits() {
    let out = I::True(1)
        .eh(|x| Imperfect::True(x * 2))
        .eh(|x| Imperfect::Maybe(x + 1, cost(1)));
    assert_eq!(out, Imperfect::Maybe(3, cost(1)));

    let stopped = I::Maybe(1, cost(1)).eh(|_| I::False("refused", cost(2)));
    assert!(matches!(stopped, Imperfect::False("refused", _)));
}

#[test]
fn recovering_a_false_is_never_true() {
    let recovered = I::False("refused", cost(3)).recover(|_| Imperfect::True(0));
    assert_eq!(recovered, Imperfect::Maybe(0, cost(3)));
}
