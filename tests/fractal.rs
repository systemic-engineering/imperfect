//! The `fractal` feature: darknesses compose by union of content addresses,
//! the join keeps every part as data, and what shows is a projection under
//! the caller's signed kind order.
//!
//! Law (mirror-015, signed shape plus Mara's correction): the error side is
//! the free bounded join-semilattice of content-addressed darknesses, with
//! the empty set as identity. `zoom(join(A, B)) = A ∪ B`.
#![cfg(feature = "fractal")]

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::convert::Infallible;

use terni::fractal::{
    darkness_laws, join, twist_laws, Darkness, Darknesses, Joined, KindOrder, TwistOrder,
};
use terni::{Imperfect, Located};

// --- Darkness impls under test -------------------------------------------

/// A located hole: the location is part of the address.
#[derive(Clone, Debug, PartialEq)]
struct Hole {
    location: &'static str,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Received,
    Paradox,
}

impl Darkness for Hole {
    type Address = (&'static str, Kind);
    fn address(&self) -> Self::Address {
        (self.location, self.kind)
    }
}

fn hole(location: &'static str, kind: Kind) -> Hole {
    Hole { location, kind }
}

/// A darkness addressed by an integer id (a stand-in for a content hash).
#[derive(Clone, Debug, PartialEq)]
struct Hashed(u64);

impl Darkness for Hashed {
    type Address = u64;
    fn address(&self) -> u64 {
        self.0
    }
}

/// A darkness whose content is a string, addressed by the string itself.
#[derive(Clone, Debug, PartialEq)]
struct Named(String);

impl Darkness for Named {
    type Address = String;
    fn address(&self) -> String {
        self.0.clone()
    }
}

/// Not lawful: the address leaves the location out, so two distinct holes
/// of one kind read as one event.
#[derive(Clone, Debug, PartialEq)]
struct KindOnly(Hole);

impl Darkness for KindOnly {
    type Address = Kind;
    fn address(&self) -> Kind {
        self.0.kind
    }
}

// --- Signed orders (the caller's; terni ships none) ----------------------

/// Paradox above received darkness.
struct ParadoxFirst;
impl KindOrder<Hole> for ParadoxFirst {
    type Kind = Kind;
    fn kind(&self, d: &Hole) -> Kind {
        d.kind
    }
}

/// The reverse: received darkness above paradox.
struct ReceivedFirst;
impl KindOrder<Hole> for ReceivedFirst {
    type Kind = std::cmp::Reverse<Kind>;
    fn kind(&self, d: &Hole) -> Self::Kind {
        std::cmp::Reverse(d.kind)
    }
}

// Orders that name no twist say so explicitly: there is no default.
impl TwistOrder<i32, Hole, Marks> for ParadoxFirst {
    fn known_twist(&self, _part: &Lit) -> Option<Kind> {
        None
    }
}

impl TwistOrder<i32, Hole, Marks> for ReceivedFirst {
    fn known_twist(&self, _part: &Lit) -> Option<std::cmp::Reverse<Kind>> {
        None
    }
}

type Lit = Imperfect<i32, Infallible, Marks>;

fn twisted(part: &Lit) -> bool {
    match part {
        Imperfect::Partial(_, loss) => loss.items().contains(&"twist"),
        // A twist can also be read from a value: 42 is marked.
        Imperfect::Success(v) => *v == 42,
        Imperfect::Failure(never, _) => match *never {},
    }
}

/// Signed: a known twist outranks every darkness (prism-012).
/// Received 1, paradox 2, twist 3.
struct TwistOverDark;
impl KindOrder<Hole> for TwistOverDark {
    type Kind = u8;
    fn kind(&self, d: &Hole) -> u8 {
        match d.kind {
            Kind::Received => 1,
            Kind::Paradox => 2,
        }
    }
}
impl TwistOrder<i32, Hole, Marks> for TwistOverDark {
    fn known_twist(&self, part: &Lit) -> Option<u8> {
        twisted(part).then_some(3)
    }
}

/// The other signing: every darkness outranks a known twist.
struct DarkOverTwist;
impl KindOrder<Hole> for DarkOverTwist {
    type Kind = u8;
    fn kind(&self, d: &Hole) -> u8 {
        TwistOverDark.kind(d)
    }
}
impl TwistOrder<i32, Hole, Marks> for DarkOverTwist {
    fn known_twist(&self, part: &Lit) -> Option<u8> {
        twisted(part).then_some(0)
    }
}

struct KindOnlyOrder;
impl KindOrder<KindOnly> for KindOnlyOrder {
    type Kind = Kind;
    fn kind(&self, d: &KindOnly) -> Kind {
        d.0.kind
    }
}

/// Odd ids outrank even ones.
struct OddFirst;
impl KindOrder<Hashed> for OddFirst {
    type Kind = bool;
    fn kind(&self, d: &Hashed) -> bool {
        d.0 % 2 == 1
    }
}

/// Longer names outrank shorter ones.
struct Longest;
impl KindOrder<Named> for Longest {
    type Kind = usize;
    fn kind(&self, d: &Named) -> usize {
        d.0.len()
    }
}

fn holes() -> Vec<Hole> {
    vec![
        hole("a", Kind::Received),
        hole("b", Kind::Received),
        hole("a", Kind::Paradox),
        hole("c", Kind::Paradox),
    ]
}

fn set<E: Darkness>(items: impl IntoIterator<Item = E>) -> Darknesses<E> {
    items.into_iter().collect()
}

// --- The darkness algebra -------------------------------------------------

#[test]
fn round_trip_zoom_of_join_is_the_union() {
    let a = set([hole("a", Kind::Received), hole("b", Kind::Received)]);
    let b = set([hole("b", Kind::Received), hole("c", Kind::Paradox)]);
    let joined = a.clone().join(b.clone());

    let union: BTreeSet<_> = a.iter().chain(b.iter()).map(|d| d.address()).collect();
    let got: BTreeSet<_> = joined.iter().map(|d| d.address()).collect();
    assert_eq!(got, union);
    assert_eq!(joined.count(), 3);

    // Every darkness is recovered by its address.
    for d in a.iter().chain(b.iter()) {
        assert_eq!(joined.get(&d.address()), Some(d));
    }
    assert_eq!(joined.get(&("z", Kind::Paradox)), None);
}

#[test]
fn union_is_commutative_associative_idempotent_with_empty_identity() {
    let a = set([hole("a", Kind::Received)]);
    let b = set([hole("b", Kind::Received), hole("a", Kind::Paradox)]);
    let c = set([hole("c", Kind::Paradox), hole("a", Kind::Received)]);
    let empty = Darknesses::<Hole>::empty();

    assert_eq!(a.clone().join(b.clone()), b.clone().join(a.clone()));
    assert_eq!(
        a.clone().join(b.clone()).join(c.clone()),
        a.clone().join(b.clone().join(c.clone()))
    );
    assert_eq!(b.clone().join(b.clone()), b);
    assert_eq!(empty.clone().join(c.clone()), c);
    assert_eq!(c.clone().join(empty.clone()), c);
    assert!(empty.is_empty());
    assert_eq!(Darknesses::<Hole>::default(), empty);
}

#[test]
fn same_kind_different_location_are_two_events() {
    let joined =
        Darknesses::of(hole("a", Kind::Received)).join(Darknesses::of(hole("b", Kind::Received)));
    assert_eq!(joined.count(), 2);
}

#[test]
fn the_law_helper_accepts_lawful_impls() {
    assert_eq!(darkness_laws(&holes(), &ParadoxFirst), Ok(()));
    assert_eq!(darkness_laws(&holes(), &ReceivedFirst), Ok(()));
    assert_eq!(
        darkness_laws(&[Hashed(1), Hashed(2), Hashed(3), Hashed(8)], &OddFirst),
        Ok(())
    );
    assert_eq!(
        darkness_laws(
            &[
                Named("x".into()),
                Named("yy".into()),
                Named("zz".into()),
                Named(String::new())
            ],
            &Longest
        ),
        Ok(())
    );
    assert_eq!(darkness_laws::<Hashed, OddFirst>(&[], &OddFirst), Ok(()));
}

#[test]
fn the_law_helper_refuses_an_address_without_location() {
    let samples: Vec<KindOnly> = holes().into_iter().map(KindOnly).collect();
    assert_eq!(
        darkness_laws(&samples, &KindOnlyOrder),
        Err("address: equal addresses must mean equal darkness")
    );
}

#[test]
fn the_darkness_counter_never_falls_across_joins() {
    let samples = holes();
    let mut acc = Darknesses::<Hole>::empty();
    let mut last = 0;
    for d in samples.iter().chain(samples.iter()) {
        acc = acc.join(Darknesses::of(d.clone()));
        assert!(acc.count() >= last);
        last = acc.count();
    }
    assert_eq!(last, 4);
}

// --- The fractal join: nothing hidden is dropped -------------------------

type Marks = Located<Vec<&'static str>>;

fn m(xs: &[&'static str]) -> Marks {
    Located::new(xs.to_vec())
}
type Part = Imperfect<i32, Hole, Marks>;

fn mixed() -> Vec<Part> {
    vec![
        Imperfect::Success(1),
        Imperfect::Partial(2, m(&["l"])),
        Imperfect::Failure(hole("e1", Kind::Received), m(&[])),
        Imperfect::Failure(hole("e2", Kind::Paradox), m(&[])),
    ]
}

#[test]
fn join_keeps_every_value_every_darkness_and_the_loss() {
    let joined = join(mixed());

    assert_eq!(
        joined.values(),
        &[Imperfect::Success(1), Imperfect::Partial(2, m(&["l"]))]
    );
    assert_eq!(joined.zoom().count(), 2);
    assert_eq!(
        joined.zoom().get(&("e1", Kind::Received)),
        Some(&hole("e1", Kind::Received))
    );
    assert_eq!(
        joined.zoom().get(&("e2", Kind::Paradox)),
        Some(&hole("e2", Kind::Paradox))
    );
    assert_eq!(joined.loss(), &m(&["l"]));
    assert_eq!(joined.darkness_count(), 2);
}

#[test]
fn view_under_two_orders_shows_different_things_over_identical_data() {
    let joined = join(mixed());
    let kept = joined.clone();

    let paradox = joined.view(&ParadoxFirst);
    let received = joined.view(&ReceivedFirst);

    assert_eq!(
        paradox,
        Imperfect::Failure(vec![&hole("e2", Kind::Paradox)], m(&["l"]))
    );
    assert_eq!(
        received,
        Imperfect::Failure(vec![&hole("e1", Kind::Received)], m(&["l"]))
    );
    assert_ne!(paradox, received);
    // The view is a projection: the kept data did not move.
    assert_eq!(joined, kept);
}

#[test]
fn view_without_darkness_shows_the_values() {
    let clean: Joined<i32, Hole, Marks> = join(vec![Imperfect::Success(1), Imperfect::Success(2)]);
    assert_eq!(clean.view(&ParadoxFirst), Imperfect::Success(vec![&1, &2]));

    let partial: Joined<i32, Hole, Marks> =
        join(vec![Imperfect::Success(1), Imperfect::Partial(2, m(&[]))]);
    // Partial is sticky, even with zero loss.
    assert_eq!(
        partial.view(&ParadoxFirst),
        Imperfect::Partial(vec![&1, &2], m(&[]))
    );

    let nothing: Joined<i32, Hole, Marks> = Joined::empty();
    assert_eq!(nothing.view(&ParadoxFirst), Imperfect::Success(vec![]));
}

#[test]
fn view_shows_every_member_of_the_top_kind() {
    let joined: Joined<i32, Hole, Marks> = join(vec![
        Imperfect::Failure(hole("c", Kind::Paradox), m(&[])),
        Imperfect::Failure(hole("b", Kind::Received), m(&[])),
        Imperfect::Failure(hole("a", Kind::Paradox), m(&[])),
    ]);
    assert_eq!(
        joined.view(&ParadoxFirst),
        Imperfect::Failure(
            vec![&hole("a", Kind::Paradox), &hole("c", Kind::Paradox)],
            m(&[])
        )
    );
}

#[test]
fn joined_join_is_associative_and_join_of_parts_is_the_fold() {
    let parts = mixed();
    let one = |p: &Part| Joined::of(p.clone());
    let left = one(&parts[0])
        .join(one(&parts[1]))
        .join(one(&parts[2]).join(one(&parts[3])));
    let right = one(&parts[0]).join(one(&parts[1]).join(one(&parts[2])).join(one(&parts[3])));
    assert_eq!(left, right);
    assert_eq!(left, join(parts));
}

// --- Twists are twisted light, never darkness ---------------------------

fn dark() -> Part {
    Imperfect::Failure(hole("dark", Kind::Paradox), m(&["cost"]))
}

fn twist() -> Part {
    Imperfect::Partial(7, m(&["twist"]))
}

#[test]
fn a_known_twist_shows_over_darkness_in_either_order() {
    for parts in [vec![dark(), twist()], vec![twist(), dark()]] {
        let joined = join(parts);
        match joined.view(&TwistOverDark) {
            Imperfect::Partial(values, loss) => {
                assert_eq!(values, vec![&7]);
                assert!(loss.items().contains(&"twist") && loss.items().contains(&"cost"));
            }
            other => panic!("the twist must show, got {other:?}"),
        }
        // The darkness is kept, not shown.
        assert_eq!(
            joined.zoom().get(&("dark", Kind::Paradox)),
            Some(&hole("dark", Kind::Paradox))
        );
    }
}

#[test]
fn a_twist_read_from_a_value_shows_as_partial() {
    let joined = join(vec![dark(), Imperfect::Success(42)]);
    assert_eq!(
        joined.view(&TwistOverDark),
        Imperfect::Partial(vec![&42], m(&["cost"]))
    );
}

#[test]
fn darkness_shows_when_the_order_ranks_it_above_the_twist() {
    let joined = join(vec![twist(), dark()]);
    assert_eq!(
        joined.view(&DarkOverTwist),
        Imperfect::Failure(vec![&hole("dark", Kind::Paradox)], m(&["twist", "cost"]))
    );
}

#[test]
fn an_order_that_names_no_twist_keeps_the_darkness_view() {
    let joined = join(vec![twist(), dark()]);
    assert!(joined.view(&ParadoxFirst).is_err());
}

#[test]
fn the_twist_law_helper_holds_for_both_signings() {
    let parts = vec![
        twist(),
        dark(),
        Imperfect::Success(1),
        Imperfect::Failure(hole("r", Kind::Received), m(&[])),
        Imperfect::Success(42),
    ];
    assert_eq!(twist_laws(&parts, &TwistOverDark), Ok(()));
    assert_eq!(twist_laws(&parts, &DarkOverTwist), Ok(()));
    assert_eq!(twist_laws(&parts, &ParadoxFirst), Ok(()));
    assert_eq!(
        twist_laws::<i32, Hole, Marks, _>(&[], &TwistOverDark),
        Ok(())
    );
}

#[test]
fn into_parts_returns_everything_kept() {
    let (values, dark, loss) = join(mixed()).into_parts();
    assert_eq!(values.len(), 2);
    assert_eq!(dark.count(), 2);
    assert_eq!(loss, m(&["l"]));
}

// --- Orders that are not transitive: the law helpers refuse them ---------

/// Rock, paper, scissors: rock < paper < scissors < rock. An `Ord` that is
/// not transitive, so not lawful as a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rps(u8);

impl PartialOrd for Rps {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Rps {
    fn cmp(&self, other: &Self) -> Ordering {
        if self.0 == other.0 {
            Ordering::Equal
        } else if (other.0 + 3 - self.0) % 3 == 1 {
            Ordering::Less
        } else {
            Ordering::Greater
        }
    }
}

/// Hashed(n) is rock, paper or scissors by n mod 3.
struct RpsKinds;
impl KindOrder<Hashed> for RpsKinds {
    type Kind = Rps;
    fn kind(&self, d: &Hashed) -> Rps {
        Rps((d.0 % 3) as u8)
    }
}

#[test]
fn the_law_helper_refuses_a_kind_order_that_is_not_transitive() {
    // all = {rock, paper, scissors} shows scissors; with {rock} beside it,
    // max(scissors, rock) is rock: the view of the union is not the max of
    // the views.
    assert_eq!(
        darkness_laws(&[Hashed(0), Hashed(1), Hashed(2)], &RpsKinds),
        Err("view: shows(A ∪ B) = max(shows A, shows B)")
    );
}

/// Not lawful: an address order that is not transitive. Addresses rank by
/// id, descending, except the one pair `bent`, which ranks ascending: with
/// `bent = (0, 2)`, 0 < 2 < 1 < 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bent {
    id: u8,
    bent: (u8, u8),
}

impl PartialOrd for Bent {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Bent {
    fn cmp(&self, other: &Self) -> Ordering {
        if (self.id.min(other.id), self.id.max(other.id)) == self.bent {
            self.id.cmp(&other.id)
        } else {
            other.id.cmp(&self.id)
        }
    }
}

impl Darkness for Bent {
    type Address = Bent;
    fn address(&self) -> Bent {
        *self
    }
}

/// Every bent darkness is of one kind.
struct OneKind;
impl KindOrder<Bent> for OneKind {
    type Kind = ();
    fn kind(&self, _: &Bent) {}
}

fn bent(pair: (u8, u8), ids: &[u8]) -> Vec<Bent> {
    ids.iter().map(|&id| Bent { id, bent: pair }).collect()
}

#[test]
fn the_law_helper_refuses_an_address_order_that_loses_a_darkness() {
    // With 0 < 3 < 2 < 1 < 0, a binary search over the kept addresses
    // misses one that is there: a joined darkness is not found again.
    assert_eq!(
        darkness_laws(&bent((0, 3), &[3, 0, 2, 1]), &OneKind),
        Err("round trip: zoom(join(A, B)) = A ∪ B")
    );
}

#[test]
fn the_law_helper_refuses_an_address_order_that_regroups() {
    // With 0 < 2 < 1 < 0, every pair of sets joins either way round, but
    // (A ∪ B) ∪ C and A ∪ (B ∪ C) keep different sequences.
    assert_eq!(
        darkness_laws(&bent((0, 2), &[3, 2, 1, 0]), &OneKind),
        Err("associative")
    );
}

/// Known twists are rock, paper or scissors by value; every darkness is
/// paper.
struct RpsTwists;
impl KindOrder<Hole> for RpsTwists {
    type Kind = Rps;
    fn kind(&self, _: &Hole) -> Rps {
        Rps(1)
    }
}
impl TwistOrder<i32, Hole, Marks> for RpsTwists {
    fn known_twist(&self, part: &Lit) -> Option<Rps> {
        part.as_ref().ok().map(|v| Rps(*v as u8))
    }
}

#[test]
fn the_twist_law_helper_refuses_a_twist_order_that_is_not_transitive() {
    // Forward, the greatest twist is scissors, above the paper darkness:
    // Partial. Backward it is rock, below it: Failure.
    let parts: Vec<Part> = vec![
        Imperfect::Success(0),
        Imperfect::Success(1),
        Imperfect::Success(2),
        Imperfect::Failure(hole("p", Kind::Paradox), m(&[])),
    ];
    assert!(join(parts.clone()).view(&RpsTwists).is_partial());
    assert!(join(parts.iter().rev().cloned()).view(&RpsTwists).is_err());
    assert_eq!(
        twist_laws(&parts, &RpsTwists),
        Err("view: twists and darknesses depend only on the parts")
    );
}
