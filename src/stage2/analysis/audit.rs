//! Identifies environment-audit fields by the values assigned to them.
//!
//! The audit fills a values object and publishes it beside its reader groups. Builds move these
//! writes relative to nearby strings, making vocabulary alignment unreliable. The stored values
//! provide a more reliable way to identify fields.

use std::collections::{BTreeMap, BTreeSet};

use oxc::syntax::operator::BinaryOperator;

use crate::candidates;
use crate::listing::Index;
use crate::listing::query::Store;
use crate::stage2::reference::{
    ENVIRONMENT_AUDIT_DECODED, ENVIRONMENT_AUDIT_ENCODED, ENVIRONMENT_AUDIT_GROUPS,
    ENVIRONMENT_AUDIT_PERMISSION, ENVIRONMENT_AUDIT_REDUCTION, ENVIRONMENT_AUDIT_SECURE,
    ENVIRONMENT_AUDIT_TOUCH, ENVIRONMENT_AUDIT_VALUES,
};
use crate::vm::Term;

/// The audit's fields: the two published objects and the six values.
const FIELDS: usize = 8;

/// Pairs the audit's session field names with reference names. `fields` lists names stored by
/// the collection function. Returns `None` unless each required field is found exactly once.
pub(super) fn names(index: &Index<'_>, fields: &[String]) -> Option<BTreeMap<String, &'static str>> {
    let stores: Vec<&Store> = index
        .stores()
        .iter()
        .filter(|store| fields.contains(&store.key))
        .collect();
    let object = |store: &Store| index.created_at(store.pc, &Term::Reg(store.object));
    let unique = |what: &str, keep: &dyn Fn(&Store) -> bool| {
        candidates::exactly_one(stores.iter().copied().filter(|store| keep(store)), what).ok()
    };
    // The values object is the one holding the navigation's decoded size.
    let decoded = unique("decoded size", &|store| {
        index.reads(store.pc, &store.value, "decodedBodySize")
    })?;
    let values = object(decoded)?;
    let published = unique("published values", &|store| {
        index.created_at(store.pc, &store.value) == Some(values)
    })?;
    let record = object(published)?;
    let groups = unique("groups", &|store| {
        store.key != published.key && object(store) == Some(record)
    })?;
    let mut names = BTreeMap::from([
        (published.key.clone(), ENVIRONMENT_AUDIT_VALUES),
        (groups.key.clone(), ENVIRONMENT_AUDIT_GROUPS),
    ]);
    let value_stores = stores.iter().filter(|store| object(store) == Some(values));
    for store in value_stores {
        let Some(role) = value_role(index, store) else {
            // Collection strings include writes from branches the browser did not take.
            // In the current build an overflow callback conditionally writes `true` here.
            // Retain known field mappings, but do not invent an answer from that literal.
            let (_, Term::Const(_)) = index.dereference(store.pc, &store.value)? else {
                return None;
            };
            continue;
        };
        if *names.entry(store.key.clone()).or_insert(role) != role {
            return None;
        }
    }
    let roles: BTreeSet<&str> = names.values().copied().collect();
    (roles.len() == FIELDS && names.len() == FIELDS).then_some(names)
}

/// Returns a values field's reference name based on the value assigned to it.
fn value_role(index: &Index<'_>, store: &Store) -> Option<&'static str> {
    let (pc, value) = (store.pc, &store.value);
    if let Some(member) = index.member(pc, value) {
        return match member.key.as_str() {
            "decodedBodySize" => Some(ENVIRONMENT_AUDIT_DECODED),
            "encodedBodySize" => Some(ENVIRONMENT_AUDIT_ENCODED),
            "isSecureContext" => Some(ENVIRONMENT_AUDIT_SECURE),
            "permission" => Some(ENVIRONMENT_AUDIT_PERMISSION),
            _ => None,
        };
    }
    match index.dereference(pc, value)? {
        // The decoded size less a Server-Timing duration.
        (at, Term::Binary(BinaryOperator::Subtraction, left, _))
            if index.reads(at, &left, "decodedBodySize") =>
        {
            Some(ENVIRONMENT_AUDIT_REDUCTION)
        }
        // A touch-support check given the probe frame's document.
        (at, Term::Call { arguments, .. })
            if arguments
                .iter()
                .any(|argument| index.reads(at, argument, "contentDocument")) =>
        {
            Some(ENVIRONMENT_AUDIT_TOUCH)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{Constant, Effect, Exit, Instruction, Listing, Path};

    fn fixture(extra: Option<Term>) -> (Listing, Vec<String>) {
        let string = |value: &str| Term::Const(Constant::String(value.into()));
        let member = |key: &str| {
            Term::Get(
                Box::new(Term::Global("fixture".into())),
                Box::new(string(key)),
            )
        };
        let mut effects = vec![
            Effect::Set(1, Term::Object(vec![])),
            Effect::Set(2, Term::Object(vec![])),
            Effect::Set(3, Term::Object(vec![])),
        ];
        let mut fields = Vec::new();
        let mut store = |object, key: &str, value| {
            fields.push(key.into());
            effects.push(Effect::SetProperty {
                object: Box::new(Term::Reg(object)),
                key: Box::new(string(key)),
                value: Box::new(value),
            });
        };
        store(
            1,
            "touch",
            Term::Call {
                callee: Box::new(Term::Global("touch".into())),
                this: None,
                arguments: vec![member("contentDocument")],
            },
        );
        store(1, "secure", member("isSecureContext"));
        store(1, "permission", member("permission"));
        store(1, "decoded", member("decodedBodySize"));
        store(1, "encoded", member("encodedBodySize"));
        store(
            1,
            "reduction",
            Term::Binary(
                BinaryOperator::Subtraction,
                Box::new(member("decodedBodySize")),
                Box::new(Term::Const(Constant::Number(1.0))),
            ),
        );
        if let Some(extra) = extra {
            store(1, "new-build-flag", extra);
        }
        store(2, "current-groups", Term::Reg(3));
        store(2, "current-values", Term::Reg(1));
        let instructions = (1..)
            .zip(effects)
            .map(|(pc, effect)| {
                (
                    pc,
                    Instruction {
                        pc,
                        key: 0,
                        opcode: 0,
                        paths: vec![Path {
                            conditions: vec![],
                            effects: vec![effect],
                            exit: Exit::Next { pc: pc + 1, key: 0 },
                        }],
                    },
                )
            })
            .collect();
        (
            Listing {
                instructions,
                ..Listing::default()
            },
            fields,
        )
    }

    #[test]
    fn legacy_audit_keeps_all_eight_roles() {
        let (listing, fields) = fixture(None);
        let recovered = names(&Index::new(&listing), &fields).unwrap();
        assert_eq!(recovered.len(), FIELDS);
        assert_eq!(recovered["current-groups"], ENVIRONMENT_AUDIT_GROUPS);
        assert_eq!(recovered["current-values"], ENVIRONMENT_AUDIT_VALUES);
    }

    #[test]
    fn conditional_literal_keeps_mapping_without_inventing_an_answer() {
        let (listing, fields) = fixture(Some(Term::Const(Constant::Bool(true))));
        let recovered = names(&Index::new(&listing), &fields).unwrap();
        assert_eq!(recovered.len(), FIELDS);
        assert_eq!(recovered["decoded"], ENVIRONMENT_AUDIT_DECODED);
        assert!(!recovered.contains_key("new-build-flag"));
    }

    #[test]
    fn unknown_dynamic_values_are_not_replaced_with_guesses() {
        let (listing, fields) = fixture(Some(Term::Global("unknown".into())));
        assert!(names(&Index::new(&listing), &fields).is_none());
    }
}
