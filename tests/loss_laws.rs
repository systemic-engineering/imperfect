//! The loss laws, for every `Loss` impl terni ships (standing-002, rules 1 and 3).
//!
//! **T1, total is never zero.** `L::total()` means "everything is lost,
//! located or not". A total loss that reads `is_zero()` would let total loss
//! read as no loss. Every impl must also keep the monoid laws: `zero()` is
//! the identity and `total()` absorbs.
//!
//! The list below is checked against the source: every `impl … Loss for X`
//! in `src/`, and every `impl … Items for X` (each one is a `Located<X>`), must
//! be named in it. A new impl that skips the law fails the build's tests.
//!
//! **T2, losses are joined, never netted.** `Readings::combine` is the union of
//! readings; it never adds two values, not even under the same ruler. A sum
//! under one ruler is the explicit `sum_under`, `None` across rulers.

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::Path;

use terni::transparency::Transparency;
use terni::{
    join_with, ApertureLoss, ConvergenceLoss, Imperfect, Located, Loss, Outranks, Precedence,
    Readings, RoutingLoss,
};

fn law<L: Loss + PartialEq + std::fmt::Debug>(name: &str, sample: L) -> Vec<String> {
    let mut broken = Vec::new();
    if L::total().is_zero() {
        broken.push(format!("{name}: total() reads is_zero()"));
    }
    if L::total() == L::zero() {
        broken.push(format!("{name}: total() == zero()"));
    }
    if !L::zero().is_zero() {
        broken.push(format!("{name}: zero() is not is_zero()"));
    }
    if sample.is_zero() {
        broken.push(format!("{name}: the sample must be a loss"));
    }
    if L::zero().combine(sample.clone()) != sample || sample.clone().combine(L::zero()) != sample {
        broken.push(format!("{name}: zero() is not the identity"));
    }
    if sample.clone().combine(L::total()) != L::total()
        || L::total().combine(sample.clone()) != L::total()
    {
        broken.push(format!("{name}: total() does not absorb"));
    }
    broken
}

/// Every `Loss` impl, by the key the source scan finds it under, with a
/// sample that is a loss.
macro_rules! every_loss {
    ($( $test:ident [$($key:literal),+] : $ty:ty = $sample:expr ;)+) => {
        $(
            #[test]
            fn $test() {
                let broken = law::<$ty>(stringify!($ty), $sample);
                assert!(broken.is_empty(), "{broken:#?}");
            }
        )+

        /// The keys of every impl the law is run on.
        const LISTED: &[&str] = &[$($($key),+),+];
    };
}

every_loss! {
    located_vec ["Located", "Located<Vec>"]: Located<Vec<&'static str>> = Located::new(vec!["a"]);
    located_hash_set ["Located<HashSet>"]: Located<HashSet<u8>> = Located::new(HashSet::from([1]));
    located_btree_set ["Located<BTreeSet>"]: Located<BTreeSet<u8>> = Located::new(BTreeSet::from([1]));
    located_string ["Located<String>"]: Located<String> = Located::new(String::from("a"));
    readings ["Readings"]: Readings<u32, &'static str> = Readings::one(3, "ruler");
    convergence ["ConvergenceLoss"]: ConvergenceLoss = ConvergenceLoss::new(3, "fixed point");
    aperture ["ApertureLoss"]: ApertureLoss = ApertureLoss::new(vec![1], 4);
    routing ["RoutingLoss"]: RoutingLoss = RoutingLoss::new(1.0, 0.5, "router");
    transparency ["Transparency"]: Transparency<u8> = Transparency::opaque(
        1,
        terni::PropertyVerdict::Fail(terni::Diagnostic::new("x")),
    );
    pair ["(A, B)"]: (Located<Vec<u8>>, Readings<u8, char>) = (Located::new(vec![1]), Readings::zero());
}

/// Every `impl … Loss for X` and `impl … Items for X` under `src/`, by key:
/// the head of `X` (`Located`, `(A, B)`), or `Located<X>` for an `Items` impl.
fn impls_in(dir: &Path, found: &mut BTreeSet<(String, String)>) {
    for entry in fs::read_dir(dir).expect("src/ is readable") {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            impls_in(&path, found);
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("a source file");
        for line in text.lines() {
            let line = line.trim();
            if !line.starts_with("impl") {
                continue;
            }
            for (trait_, wrap) in [(" Loss for ", false), (" Items for ", true)] {
                if let Some(at) = line.find(trait_) {
                    let ty = line[at + trait_.len()..]
                        .trim_end_matches('{')
                        .split(" where")
                        .next()
                        .unwrap_or("")
                        .trim();
                    let head = if ty.starts_with('(') {
                        ty.to_string()
                    } else {
                        ty.split('<').next().unwrap_or("").to_string()
                    };
                    let key = if wrap {
                        format!("Located<{head}>")
                    } else {
                        head
                    };
                    found.insert((key, path.display().to_string()));
                }
            }
        }
    }
}

#[test]
fn every_loss_impl_in_src_is_under_the_law() {
    let mut found = BTreeSet::new();
    impls_in(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    assert!(
        found.iter().any(|(k, _)| k == "Located"),
        "the scan finds no impl at all: {found:?}"
    );
    let unlisted: Vec<_> = found
        .iter()
        .filter(|(key, _)| !LISTED.contains(&key.as_str()))
        .collect();
    assert!(
        unlisted.is_empty(),
        "Loss impls the law does not cover: {unlisted:#?}"
    );
}

// --- T2: joined, never netted ---

#[test]
fn readings_combine_never_adds_under_one_ruler() {
    let joined = Readings::one(2u32, "r").combine(Readings::one(3, "r"));
    assert_eq!(
        joined.iter().cloned().collect::<Vec<_>>(),
        vec![(2, "r"), (3, "r")]
    );
    assert_eq!(joined.len(), 2);
}

#[test]
fn readings_combine_keeps_an_equal_reading_twice() {
    // Two events, not one gauge.
    let joined = Readings::one(2u32, "r").combine(Readings::one(2, "r"));
    assert_eq!(joined.len(), 2);
}

#[test]
fn sum_under_one_ruler_is_explicit() {
    let joined = Readings::one(2u32, "r").combine(Readings::one(3, "r"));
    assert_eq!(joined.sum_under(&"r"), Some(5));
}

#[test]
fn sum_under_is_none_across_rulers() {
    let joined = Readings::one(2u32, "a").combine(Readings::one(3, "b"));
    assert_eq!(joined.sum_under(&"a"), None);
    assert_eq!(joined.sum_under(&"b"), None);
}

#[test]
fn sum_under_another_ruler_is_none() {
    assert_eq!(Readings::one(2u32, "a").sum_under(&"b"), None);
}

#[test]
fn sum_under_nothing_or_everything_is_none() {
    assert_eq!(Readings::<u32, &str>::zero().sum_under(&"a"), None);
    assert_eq!(Readings::<u32, &str>::total().sum_under(&"a"), None);
}

type R = Readings<u32, &'static str>;

#[test]
fn eh_joins_losses_by_union() {
    let out = Imperfect::<i32, &str, R>::Partial(1, Readings::one(2, "r"))
        .eh(|x| Imperfect::Partial(x + 1, Readings::one(3, "r")));
    assert_eq!(out.loss().len(), 2);
}

#[test]
fn recover_joins_losses_by_union() {
    let out = Imperfect::<i32, &str, R>::Failure("e", Readings::one(2, "r"))
        .recover(|_| Imperfect::Partial(0, Readings::one(3, "r")));
    assert_eq!(out.loss().len(), 2);
}

struct NoTwist;

impl Precedence<&'static str, R> for NoTwist {
    fn known_twist(&self, _loss: &R) -> bool {
        false
    }

    fn outranks(&self, _darkness: &&'static str) -> Outranks {
        Outranks::Darkness
    }
}

#[test]
fn join_with_joins_losses_by_union() {
    let out = join_with(
        &NoTwist,
        [
            Imperfect::<i32, &str, R>::Partial(1, Readings::one(2, "r")),
            Imperfect::Partial(2, Readings::one(3, "r")),
        ],
    );
    assert_eq!(out.loss().len(), 2);
}

#[test]
fn a_total_located_loss_is_not_no_loss() {
    let everything = Located::<Vec<u8>>::total();
    assert!(everything.is_all());
    assert!(!everything.is_zero());
}
