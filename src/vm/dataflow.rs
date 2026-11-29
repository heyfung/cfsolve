//! Forward dataflow analysis of listing control flow: [`forward`] follows recorded exits and
//! keeps the facts all incoming paths share, repeating until they stop changing.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, VecDeque};
use std::iter;
use std::ops::ControlFlow;

use super::{HashMap, Listing, Path};

/// Facts known on entry to an instruction.
pub(crate) trait Facts: Clone {
    /// Intersects with `other` and returns whether facts were lost. Facts only shrink, which
    /// ensures termination.
    fn meet(&mut self, other: &Self) -> bool;
}

impl<K: Ord + Clone, V: PartialEq + Clone> Facts for BTreeMap<K, V> {
    fn meet(&mut self, other: &Self) -> bool {
        let before = self.len();
        self.retain(|key, value| other.get(key) == Some(value));
        self.len() < before
    }
}

/// Sets `key` to `value`, or forgets it when `value` is unknown.
pub(crate) fn assign<K: Ord, V>(facts: &mut BTreeMap<K, V>, key: K, value: Option<V>) {
    match value {
        Some(value) => facts.insert(key, value),
        None => facts.remove(&key),
    };
}

/// Computes entry facts for instructions reachable from `entries`. `transfer` updates a copy of
/// facts for one instruction path and reports whether it can run, or stops the analysis. Facts
/// propagate through the exit only if the path can run.
///
/// Only recorded exits propagate facts, so function entries and hidden branch targets need
/// explicit entries. Reaching a position without an instruction ends that path.
pub(crate) fn forward<'listing, F: Facts, B>(
    listing: &'listing Listing,
    entries: impl IntoIterator<Item = (u32, F)>,
    mut transfer: impl FnMut(u32, &'listing Path, &mut F) -> ControlFlow<B, bool>,
) -> ControlFlow<B, BTreeMap<u32, F>> {
    // Propagation performs many keyed lookups but never iterates this table.
    // Keep the external, deterministic sorted result at the boundary only.
    let mut incoming = HashMap::default();
    let mut pending = VecDeque::new();
    for (pc, facts) in entries {
        reach(&mut incoming, &mut pending, pc, facts);
    }
    while let Some(pc) = pending.pop_front() {
        let Some(instruction) = listing.instructions.get(&pc) else {
            continue;
        };
        // The last path takes the entry facts rather than a copy.
        let entries = iter::repeat_n(incoming[&pc].clone(), instruction.paths.len());
        for (path, mut facts) in iter::zip(&instruction.paths, entries) {
            match transfer(pc, path, &mut facts) {
                ControlFlow::Break(stop) => return ControlFlow::Break(stop),
                ControlFlow::Continue(false) => continue,
                ControlFlow::Continue(true) => {}
            }
            if let Some(next) = path.exit.continues_at() {
                reach(&mut incoming, &mut pending, next.pc, facts);
            }
        }
    }
    ControlFlow::Continue(incoming.into_iter().collect())
}

/// Merges incoming `facts` at `pc`, revisiting `pc` if facts are lost.
fn reach<F: Facts>(incoming: &mut HashMap<u32, F>, pending: &mut VecDeque<u32>, pc: u32, facts: F) {
    match incoming.entry(pc) {
        Entry::Vacant(vacant) => {
            vacant.insert(facts);
            pending.push_back(pc);
        }
        Entry::Occupied(mut known) => {
            if known.get_mut().meet(&facts) {
                pending.push_back(pc);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{Constant, Effect, Exit, Instruction, Term};

    type Constants = BTreeMap<u8, Term>;

    fn set(register: u8, text: &str) -> Effect {
        Effect::Set(register, Term::Const(Constant::String(text.into())))
    }

    fn path(effects: Vec<Effect>, exit: Exit) -> Path {
        Path {
            conditions: Vec::new(),
            effects,
            exit,
        }
    }

    #[test]
    fn facts_are_what_every_way_in_agrees_on() {
        let next = |pc| Exit::Next { pc, key: 0 };
        // Two edges lead from 0 to 1. Instruction 1 loops and exits to 2, past the program.
        let paths = [
            vec![
                path(vec![set(1, "a"), set(2, "x")], next(1)),
                path(vec![set(1, "a"), set(2, "y")], next(1)),
            ],
            vec![
                path(vec![set(3, "loop")], next(1)),
                path(vec![], next(2)),
                path(vec![], Exit::Return),
            ],
        ];
        let mut listing = Listing::default();
        for (pc, paths) in (0..).zip(paths) {
            let instruction = Instruction {
                pc,
                key: 0,
                opcode: 0,
                paths,
            };
            listing.instructions.insert(pc, instruction);
        }
        let constants = |_, path: &Path, facts: &mut Constants| {
            for effect in &path.effects {
                if let Effect::Set(register, value) = effect {
                    facts.insert(*register, value.clone());
                }
            }
            ControlFlow::<(), bool>::Continue(true)
        };
        let incoming = forward(&listing, [(0, Constants::new())], constants);
        let a = || Constants::from([(1, Term::Const(Constant::String("a".into())))]);
        assert_eq!(
            incoming,
            ControlFlow::Continue(BTreeMap::from([(0, Constants::new()), (1, a()), (2, a())])),
            "the two ways in from 0 disagree on register 2, only the loop's way in knows \
             register 3, and a position past the program is reached with what leads there"
        );
    }

    #[test]
    fn propagation_keeps_entry_order_and_returns_sorted_facts() {
        let mut listing = Listing::default();
        for pc in [3, 5, 7] {
            listing.instructions.insert(
                pc,
                Instruction {
                    pc,
                    key: 0,
                    opcode: 0,
                    paths: vec![path(vec![], Exit::Return)],
                },
            );
        }
        let mut visited = Vec::new();
        let result = forward(
            &listing,
            [7, 11, 3, 5].map(|pc| (pc, Constants::new())),
            |pc, _, _| {
                visited.push(pc);
                ControlFlow::<u32, bool>::Continue(true)
            },
        );
        assert_eq!(visited, vec![7, 3, 5]);
        let ControlFlow::Continue(result) = result else {
            panic!("unexpected break")
        };
        assert_eq!(
            result.keys().copied().collect::<Vec<_>>(),
            vec![3, 5, 7, 11]
        );
        visited.clear();
        let result = forward(
            &listing,
            [7, 3, 5].map(|pc| (pc, Constants::new())),
            |pc, _, _| {
                visited.push(pc);
                if pc == 3 {
                    ControlFlow::Break(pc)
                } else {
                    ControlFlow::Continue(true)
                }
            },
        );
        assert_eq!(result, ControlFlow::Break(3));
        assert_eq!(visited, vec![7, 3]);
    }
}
