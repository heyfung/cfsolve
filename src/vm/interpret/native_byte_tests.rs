//! Differential checks against the ordinary scoped interpreter, including operand side effects.

use oxc::syntax::operator::{BinaryOperator, UpdateOperator};

use super::NativeByte;
use crate::js::ast::{Binding, ParsedScript};
use crate::vm::interpret::plan::{Expression, Name, Property, Target};
use crate::vm::interpret::run::Stop;
use crate::vm::interpret::{Run, semantics};
use crate::vm::output::Term;
use crate::vm::session::Session;
use crate::vm::value::{Callable, Value};

fn local(slot: usize) -> Expression<'static> {
    Expression::Name(Name::Local(slot, Binding::Global("test")))
}

fn number(value: f64) -> Expression<'static> {
    Expression::Constant(Value::Number(value))
}

fn arithmetic(
    operator: BinaryOperator,
    left: Expression<'static>,
    right: Expression<'static>,
) -> Expression<'static> {
    Expression::Arithmetic {
        operator,
        operation: semantics::numeric(operator).expect("a numeric operator"),
        left: Box::new(left),
        right: Box::new(right),
    }
}

/// Slots hold key, program, position and seed, respectively.
fn expression() -> Expression<'static> {
    use BinaryOperator::{BitwiseAnd, BitwiseXOR, ShiftRightZeroFill, Subtraction};
    let byte = Expression::Member(
        Box::new(local(1)),
        Property::Computed(Box::new(Expression::Update {
            target: Target::Name(Name::Local(2, Binding::Global("test"))),
            operator: UpdateOperator::Increment,
            prefix: false,
        })),
    );
    let byte = arithmetic(
        BitwiseAnd,
        arithmetic(Subtraction, byte, number(6.0)),
        number(255.0),
    );
    let high = arithmetic(
        BitwiseAnd,
        arithmetic(ShiftRightZeroFill, local(3), number(16.0)),
        number(255.0),
    );
    let mixed = arithmetic(
        BitwiseXOR,
        arithmetic(
            BitwiseXOR,
            arithmetic(BitwiseXOR, local(0), byte),
            number(117.0),
        ),
        high,
    );
    arithmetic(
        BitwiseAnd,
        arithmetic(Subtraction, mixed, local(3)),
        number(255.0),
    )
}

#[test]
fn byte_formula_requires_its_final_mask_and_subtraction() {
    let Expression::Arithmetic { left, .. } = expression() else {
        unreachable!();
    };
    assert!(
        NativeByte::recognize(&left).is_none(),
        "the unmasked subtraction has a different range"
    );
    let wrong_mask = arithmetic(BinaryOperator::BitwiseAnd, *left, number(127.0));
    assert!(NativeByte::recognize(&wrong_mask).is_none());

    let Expression::Arithmetic { left, .. } = expression() else {
        unreachable!();
    };
    let Expression::Arithmetic { left, right, .. } = *left else {
        unreachable!();
    };
    let wrong_operation = arithmetic(
        BinaryOperator::BitwiseAnd,
        arithmetic(BinaryOperator::Addition, *left, *right),
        number(255.0),
    );
    assert!(NativeByte::recognize(&wrong_operation).is_none());
}

#[test]
fn recognized_byte_formula_advances_only_after_successful_guards() {
    let parsed = ParsedScript::parse("t", "function f() {}").unwrap();
    let session = Session::empty(parsed.script());
    let mut run = Run::method(&session);
    run.program = &[0, 127, 255];
    let native = NativeByte::recognize(&expression()).expect("the supported byte formula");
    let mut locals = vec![
        Some(Value::Number(23.0)),
        Some(Value::Program),
        Some(Value::Number(0.0)),
        Some(Value::Number(0.0)),
    ];
    assert_eq!(native.evaluate(&run, &mut locals), Some(152.0));
    assert_eq!(
        locals[2].as_ref().unwrap().expr(),
        Value::Number(1.0).expr()
    );
    for (slot, value) in [
        (0, Value::symbolic(Term::Reg(7))),
        (0, Value::string("23")),
        (1, Value::array(vec![Value::Number(0.0)])),
        (2, Value::Number(-1.0)),
        (2, Value::Number(0.5)),
        (2, Value::Number(3.0)),
        (2, Value::Number(f64::NAN)),
        (3, Value::Number(f64::INFINITY)),
        (3, Value::Number(0.5)),
        (3, Value::Number(4_294_967_296.0)),
    ] {
        let mut attempt = locals.clone();
        attempt[slot] = Some(value);
        let before = format!(
            "{:?}",
            attempt
                .iter()
                .map(|v| v.as_ref().map(Value::expr))
                .collect::<Vec<_>>()
        );
        assert!(native.evaluate(&run, &mut attempt).is_none());
        let after = format!(
            "{:?}",
            attempt
                .iter()
                .map(|v| v.as_ref().map(Value::expr))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            before, after,
            "a declined attempt must not advance the position"
        );
    }
}

fn compare(source: &str, arguments: Vec<Value<'static>>) {
    // As in the interpreter's existing differential harness, keep the parsed source alive
    // for values assembled before parsing.
    let parsed = Box::leak(Box::new(ParsedScript::parse("t", source).unwrap()));
    let session = Session::empty(parsed.script());
    let function = session.declared("f");
    let execute = |scoped| {
        session.compiled.disabled.set(scoped);
        let mut run = Run::method(&session);
        run.program = &[0, 127, 255, 6];
        let result = run.invoke(
            &Callable::Script {
                name: None,
                function,
                scope: None,
            },
            Value::Undefined,
            arguments.clone(),
        );
        let outcome = match result {
            Ok(value) => format!("return {:?}", value.expr()),
            Err(stop) => match *stop {
                Stop::Throw(value) => format!("throw {:?}", value.expr()),
                Stop::Unsupported(reason) => format!("unsupported {reason}"),
            },
        };
        format!("{outcome} {:?} {:?}", run.effects, run.branches.decisions)
    };
    assert_eq!(execute(false), execute(true), "{source}");
}

#[test]
fn byte_formulas_match_scoped_execution_and_keep_postincrement_order() {
    let expressions = [
        "(key ^ program[pc++] - 6 & 255 ^ 117 ^ seed >>> 16 & 255) - seed & 255",
        "255 & (180 ^ (key ^ program[pc++] - 6 & 255) ^ 255 & seed >>> 16) - seed",
        "(program[pc++] - 6 & 255 ^ key ^ 175 ^ 255 & seed >>> 16) - seed & 255",
        // These aliases must keep the original left-to-right observation of pc++.
        "(pc ^ program[pc++] - 6 & 255 ^ 117 ^ seed >>> 16 & 255) - seed & 255",
        "(key ^ program[pc++] - 6 & 255 ^ 117 ^ pc >>> 16 & 255) - pc & 255",
        "(key ^ program[pc++] - 6 & 255 ^ 117 ^ seed >>> 16 & 255) - (seed += 1) & 255",
    ];
    for expression in expressions {
        let source = format!(
            "function f(key, program, pc, seed) {{ var value = {expression}; return [value, pc, seed]; }}"
        );
        for (key, pc, seed) in [
            (23.0, 0.0, 0.0),
            (255.0, 1.0, -1.0),
            (-1.0, 2.0, -2_147_483_648.0),
            (2_147_483_647.0, 3.0, 2_147_483_647.0),
            (1.5, 0.0, 0.5),
            (23.0, 4.0, -1_640_531_527.0),
            (23.0, -1.0, 0.0),
            (23.0, 0.5, 0.0),
            (f64::NAN, 0.0, f64::INFINITY),
        ] {
            compare(
                &source,
                vec![
                    Value::Number(key),
                    Value::Program,
                    Value::Number(pc),
                    Value::Number(seed),
                ],
            );
        }
        compare(
            &source,
            vec![
                Value::symbolic(Term::Reg(9)),
                Value::Program,
                Value::Number(0.0),
                Value::Number(0.0),
            ],
        );
        compare(
            &source,
            vec![
                Value::string("23"),
                Value::Program,
                Value::Number(0.0),
                Value::Number(0.0),
            ],
        );
        compare(
            &source,
            vec![
                Value::Number(23.0),
                Value::array(vec![Value::Number(0.0)]),
                Value::Number(0.0),
                Value::Number(0.0),
            ],
        );
    }
}

#[test]
fn repeated_byte_reads_preserve_seed_updates() {
    let source = "function f(key, program, pc, seed) { var result = []; for (var i = 0; i < 4; i++) { result[i] = (key ^ program[pc++] - 6 & 255 ^ 180 ^ seed >>> 16 & 255) - seed & 255; seed = seed + -1640531527 | 0; } return [result, pc, seed]; }";
    for seed in [0.0, -1.0, -2_147_483_648.0, 2_147_483_647.0] {
        compare(
            source,
            vec![
                Value::Number(255.0),
                Value::Program,
                Value::Number(0.0),
                Value::Number(seed),
            ],
        );
    }
}

fn plain_expression(offset: i32, salt: Option<i32>, reversed: bool) -> Expression<'static> {
    use BinaryOperator::{BitwiseAnd, BitwiseXOR, Subtraction};
    let byte = Expression::Member(
        Box::new(local(1)),
        Property::Computed(Box::new(Expression::Update {
            target: Target::Name(Name::Local(2, Binding::Global("test"))),
            operator: UpdateOperator::Increment,
            prefix: false,
        })),
    );
    let byte = arithmetic(
        BitwiseAnd,
        arithmetic(Subtraction, byte, number(f64::from(offset))),
        number(255.0),
    );
    let expression = if reversed {
        arithmetic(BitwiseXOR, byte, local(0))
    } else {
        arithmetic(BitwiseXOR, local(0), byte)
    };
    match salt {
        Some(salt) => arithmetic(BitwiseXOR, number(f64::from(salt)), expression),
        None => expression,
    }
}

#[test]
fn plain_byte_decoding_keeps_the_full_signed_xor_result() {
    use BinaryOperator::{BitwiseAnd, BitwiseXOR, Subtraction};
    let parsed = ParsedScript::parse("t", "function f() {}").unwrap();
    let session = Session::empty(parsed.script());
    let mut run = Run::method(&session);
    let program: Vec<u8> = (0..=255).collect();
    run.program = &program;
    let subtract = semantics::numeric(Subtraction).unwrap();
    let mask = semantics::numeric(BitwiseAnd).unwrap();
    let xor = semantics::numeric(BitwiseXOR).unwrap();
    for reversed in [false, true] {
        for offset in [0, 6, -1, i32::MIN, i32::MAX] {
            for salt in [None, Some(0), Some(180), Some(-1), Some(i32::MIN)] {
                let native = NativeByte::recognize(&plain_expression(offset, salt, reversed))
                    .expect("the plain byte formula is supported");
                for key in [0, 23, 255, 511, -1, -256, i32::MIN, i32::MAX] {
                    for byte in 0..=255 {
                        let mut locals = vec![
                            Some(Value::Number(f64::from(key))),
                            Some(Value::Program),
                            Some(Value::Number(f64::from(byte))),
                        ];
                        // Use the ordinary numeric operations as the reference, retaining
                        // their full signed result after XOR rather than masking it again.
                        let expected = xor(
                            xor(
                                f64::from(key),
                                mask(subtract(f64::from(byte), f64::from(offset)), 255.0),
                            ),
                            f64::from(salt.unwrap_or(0)),
                        );
                        assert_eq!(native.evaluate(&run, &mut locals), Some(expected));
                        assert_eq!(
                            locals[2].as_ref().unwrap().expr(),
                            Value::Number(f64::from(byte + 1)).expr()
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn plain_byte_guards_decline_without_advancing_position() {
    let parsed = ParsedScript::parse("t", "function f() {}").unwrap();
    let session = Session::empty(parsed.script());
    let mut run = Run::method(&session);
    run.program = &[0, 127, 255];
    let native = NativeByte::recognize(&plain_expression(6, Some(117), false)).unwrap();
    let locals = vec![
        Some(Value::Number(23.0)),
        Some(Value::Program),
        Some(Value::Number(1.0)),
    ];
    for (slot, value) in [
        (0, Value::Undefined),
        (0, Value::symbolic(Term::Reg(7))),
        (0, Value::string("23")),
        (0, Value::Number(f64::NAN)),
        (0, Value::Number(f64::INFINITY)),
        (0, Value::Number(0.5)),
        (0, Value::Number(4_294_967_296.0)),
        (1, Value::array(vec![Value::Number(0.0)])),
        (2, Value::Number(-1.0)),
        (2, Value::Number(0.5)),
        (2, Value::Number(3.0)),
        (2, Value::Number(f64::NAN)),
    ] {
        let mut attempt = locals.clone();
        attempt[slot] = Some(value);
        let before = format!(
            "{:?}",
            attempt
                .iter()
                .map(|v| v.as_ref().map(Value::expr))
                .collect::<Vec<_>>()
        );
        assert!(native.evaluate(&run, &mut attempt).is_none());
        let after = format!(
            "{:?}",
            attempt
                .iter()
                .map(|v| v.as_ref().map(Value::expr))
                .collect::<Vec<_>>()
        );
        assert_eq!(before, after);
    }
}

#[test]
fn plain_byte_formulas_match_scoped_execution_and_alias_order() {
    for expression in [
        "key ^ program[pc++] - 6 & 255",
        "key ^ program[pc++] - 6 & 255 ^ 117",
        "180 ^ (255 & program[pc++] - 6 ^ key)",
        "(program[pc++] - 6 & 255) ^ (key ^ 117)",
        "(program[pc++] - 6 & 255) ^ key ^ -1",
        // Reading pc before versus after its increment must remain distinguishable.
        "pc ^ program[pc++] - 6 & 255 ^ 117",
        "(program[pc++] - 6 & 255) ^ pc ^ 117",
        "key ^ program[pc++] - 6 & 255 ^ pc",
        "key ^ program[pc++] - 6 & 255 ^ (pc += 1)",
        // The outer mask and prefix increment require their ordinary semantics.
        "(key ^ program[pc++] - 6 & 255 ^ 117) & 255",
        "key ^ program[++pc] - 6 & 255 ^ 117",
    ] {
        let source = format!(
            "function f(key, program, pc) {{ var value = {expression}; return [value, pc]; }}"
        );
        for key in [
            0.0,
            511.0,
            -1.0,
            -2_147_483_648.0,
            2_147_483_647.0,
            0.5,
            f64::NAN,
            f64::INFINITY,
        ] {
            for pc in [0.0, 3.0, 4.0, -1.0, 0.5, f64::NAN] {
                compare(
                    &source,
                    vec![Value::Number(key), Value::Program, Value::Number(pc)],
                );
            }
        }
        compare(
            &source,
            vec![
                Value::symbolic(Term::Reg(9)),
                Value::Program,
                Value::Number(0.0),
            ],
        );
        compare(
            &source,
            vec![Value::string("23"), Value::Program, Value::Number(0.0)],
        );
        compare(
            &source,
            vec![
                Value::Number(23.0),
                Value::array(vec![Value::Number(0.0)]),
                Value::Number(0.0),
            ],
        );
    }
}

#[test]
fn plain_byte_second_local_preserves_signed_xor_and_alias_guards() {
    let parsed = ParsedScript::parse("t", "function f() {}").unwrap();
    let session = Session::empty(parsed.script());
    let mut run = Run::method(&session);
    run.program = &[0, 127, 255];
    let expression = |slot| {
        arithmetic(
            BinaryOperator::BitwiseXOR,
            plain_expression(6, Some(117), false),
            local(slot),
        )
    };
    for forbidden in [1, 2] {
        assert!(
            NativeByte::recognize(&expression(forbidden)).is_none(),
            "the extra local cannot alias program or position"
        );
    }
    let xor = semantics::numeric(BinaryOperator::BitwiseXOR).unwrap();
    for extra in [0, 3] {
        let native = NativeByte::recognize(&expression(extra)).expect("two local XOR operands");
        for key in [0, 511, -1, i32::MIN, i32::MAX] {
            for mask in [0, 255, -1, i32::MIN, i32::MAX] {
                let mut locals = vec![
                    Some(Value::Number(f64::from(key))),
                    Some(Value::Program),
                    Some(Value::Number(0.0)),
                    Some(Value::Number(f64::from(mask))),
                ];
                let actual_mask = if extra == 0 { key } else { mask };
                let expected = xor(
                    xor(xor(f64::from(key), 250.0), 117.0),
                    f64::from(actual_mask),
                );
                assert_eq!(native.evaluate(&run, &mut locals), Some(expected));
                assert_eq!(
                    locals[2].as_ref().unwrap().expr(),
                    Value::Number(1.0).expr()
                );
            }
        }
    }
    let native = NativeByte::recognize(&expression(3)).unwrap();
    for extra in [
        Value::string("255"),
        Value::symbolic(Term::Reg(9)),
        Value::Number(0.5),
        Value::Number(f64::NAN),
        Value::Number(f64::INFINITY),
        Value::Number(4_294_967_296.0),
    ] {
        let mut locals = vec![
            Some(Value::Number(23.0)),
            Some(Value::Program),
            Some(Value::Number(0.0)),
            Some(extra),
        ];
        assert!(native.evaluate(&run, &mut locals).is_none());
        assert_eq!(
            locals[2].as_ref().unwrap().expr(),
            Value::Number(0.0).expr()
        );
    }
}

#[test]
fn plain_byte_second_local_matches_scoped_execution() {
    for expression in [
        "key ^ program[pc++] - 6 & 255 ^ 117 ^ mask",
        "mask ^ (255 & program[pc++] - 6) ^ key",
        "117 ^ mask ^ (key ^ program[pc++] - 6 & 255)",
        "key ^ program[pc++] - 6 & 255 ^ 117 ^ key",
        "key ^ program[pc++] - 6 & 255 ^ key",
        "key ^ program[pc++] - 6 & 255 ^ 117 ^ pc",
        "pc ^ 117 ^ (program[pc++] - 6 & 255) ^ key",
        "key ^ program[pc++] - 6 & 255 ^ 117 ^ program",
    ] {
        let source = format!(
            "function f(key, program, pc, mask) {{ var value = {expression}; return [value, pc, mask]; }}"
        );
        for mask in [
            Value::Number(255.0),
            Value::Number(-1.0),
            Value::Number(-2_147_483_648.0),
            Value::Number(0.5),
            Value::Number(f64::NAN),
            Value::Number(f64::INFINITY),
            Value::string("255"),
            Value::symbolic(Term::Reg(9)),
        ] {
            compare(
                &source,
                vec![
                    Value::Number(-1.0),
                    Value::Program,
                    Value::Number(0.0),
                    mask,
                ],
            );
        }
    }
}
