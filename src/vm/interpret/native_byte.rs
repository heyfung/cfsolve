//! Fuses the numeric byte-decoding expression used in constant-loading handlers.
//! Recognition accepts only the entire expression, including its masks and sole index update.
//! Calls with unsupported values return before changing the index, so general evaluation can
//! preserve JavaScript conversions, out-of-bounds reads, and symbolic effects.

use oxc::syntax::operator::{BinaryOperator, UpdateOperator};

use super::evaluate::Locals;
use super::plan::{Expression, Name, Property, Target};
use super::run::Run;
use crate::js;
use crate::vm::convert;
use crate::vm::value::Value;

pub(super) struct NativeByte {
    program: usize,
    index: usize,
    key: usize,
    extra_key: Option<usize>,
    state: Option<usize>,
    offset: i32,
    salt: i32,
}

impl NativeByte {
    /// Matches either a seeded string byte or `key ^ ((program[index++] - offset) & 255)`
    /// with optional constant and register-mask XOR terms. The plain form keeps the signed
    /// XOR result.
    /// Numeric XOR terms and mask operands may be reordered, but the index must not alias
    /// any input used elsewhere in the expression.
    pub(super) fn recognize(expression: &Expression<'_>) -> Option<Self> {
        Self::seeded(expression).or_else(|| Self::plain(expression))
    }

    /// `((key ^ ((program[index++] - offset) & 255) ^ salt ^
    /// ((state >>> 16) & 255)) - state) & 255`.
    fn seeded(expression: &Expression<'_>) -> Option<Self> {
        let (mixed, state) = binary(masked(expression)?, BinaryOperator::Subtraction)?;
        let state = local(state)?;
        let mut terms = Vec::new();
        xor_terms(mixed, &mut terms);
        if terms.len() != 4 {
            return None;
        }
        let (mut key, mut salt, mut byte, mut shifted) = (None, None, None, false);
        for term in terms {
            if let Some(slot) = local(term) {
                if key.replace(slot).is_some() {
                    return None;
                }
            } else if let Some(number) = integer(term) {
                if salt.replace(number).is_some() {
                    return None;
                }
            } else if shifted_state(term) == Some(state) {
                if shifted {
                    return None;
                }
                shifted = true;
            } else if let Some(read) = program_byte(term) {
                if byte.replace(read).is_some() {
                    return None;
                }
            } else {
                return None;
            }
        }
        let (program, index, offset) = byte?;
        let key = key?;
        if !shifted || index == key || index == state || index == program {
            return None;
        }
        Some(Self {
            program,
            index,
            key,
            extra_key: None,
            state: Some(state),
            offset,
            salt: salt?,
        })
    }

    fn plain(expression: &Expression<'_>) -> Option<Self> {
        binary(expression, BinaryOperator::BitwiseXOR)?;
        let mut terms = Vec::new();
        xor_terms(expression, &mut terms);
        if !(2..=4).contains(&terms.len()) {
            return None;
        }
        let (mut key, mut extra_key, mut salt, mut byte) = (None, None, None, None);
        for term in terms {
            if let Some(slot) = local(term) {
                if key.is_none() {
                    key = Some(slot);
                } else if extra_key.replace(slot).is_some() {
                    return None;
                }
            } else if let Some(number) = integer(term) {
                if salt.replace(number).is_some() {
                    return None;
                }
            } else if let Some(read) = program_byte(term) {
                if byte.replace(read).is_some() {
                    return None;
                }
            } else {
                return None;
            }
        }
        let (program, index, offset) = byte?;
        let key = key?;
        if index == key
            || index == program
            || key == program
            || extra_key == Some(index)
            || extra_key == Some(program)
        {
            return None;
        }
        Some(Self {
            program,
            index,
            key,
            extra_key,
            state: None,
            offset,
            salt: salt.unwrap_or(0),
        })
    }

    /// Computes the expression only when all arithmetic has exact signed-integer inputs and
    /// the read is in bounds. The subtraction can span 33 bits, still exact as a JS number;
    /// wrapping it to 32 bits before masking keeps the same low byte.
    pub(super) fn evaluate(&self, run: &Run<'_, '_>, locals: &mut Locals<'_>) -> Option<f64> {
        if !matches!(locals.get(self.program)?, Some(Value::Program)) {
            return None;
        }
        let key = integer_value(locals.get(self.key)?.as_ref()?)?;
        let extra_key = match self.extra_key {
            Some(slot) => integer_value(locals.get(slot)?.as_ref()?)?,
            None => 0,
        };
        let state = match self.state {
            Some(slot) => Some(integer_value(locals.get(slot)?.as_ref()?)?),
            None => None,
        };
        let Value::Number(index) = locals.get(self.index)?.as_ref()? else {
            return None;
        };
        let position = convert::index(*index)?;
        let byte = *run.program.get(position)?;
        let next = *index + 1.0;
        let mixed = key ^ extra_key ^ (i32::from(byte).wrapping_sub(self.offset) & 255) ^ self.salt;
        let decoded = match state {
            Some(state) => {
                let shifted = ((state as u32 >> 16) & 255) as i32;
                (mixed ^ shifted).wrapping_sub(state) & 255
            }
            None => mixed,
        };
        locals[self.index] = Some(Value::Number(next));
        Some(f64::from(decoded))
    }
}

fn binary<'e, 'ast>(
    expression: &'e Expression<'ast>,
    expected: BinaryOperator,
) -> Option<(&'e Expression<'ast>, &'e Expression<'ast>)> {
    match expression {
        Expression::Arithmetic {
            operator,
            left,
            right,
            ..
        } if *operator == expected => Some((left, right)),
        _ => None,
    }
}

fn local(expression: &Expression<'_>) -> Option<usize> {
    match expression {
        Expression::Name(Name::Local(slot, _)) => Some(*slot),
        _ => None,
    }
}

fn integer_value(value: &Value<'_>) -> Option<i32> {
    let Value::Number(number) = value else {
        return None;
    };
    let integer = js::int32(*number);
    (*number == f64::from(integer)).then_some(integer)
}

fn integer(expression: &Expression<'_>) -> Option<i32> {
    match expression {
        Expression::Constant(value) => integer_value(value),
        _ => None,
    }
}

fn masked<'e, 'ast>(expression: &'e Expression<'ast>) -> Option<&'e Expression<'ast>> {
    let (left, right) = binary(expression, BinaryOperator::BitwiseAnd)?;
    match (integer(left), integer(right)) {
        (Some(255), _) => Some(right),
        (_, Some(255)) => Some(left),
        _ => None,
    }
}

fn xor_terms<'e, 'ast>(expression: &'e Expression<'ast>, terms: &mut Vec<&'e Expression<'ast>>) {
    if let Some((left, right)) = binary(expression, BinaryOperator::BitwiseXOR) {
        xor_terms(left, terms);
        xor_terms(right, terms);
    } else {
        terms.push(expression);
    }
}

fn shifted_state(expression: &Expression<'_>) -> Option<usize> {
    let (state, shift) = binary(masked(expression)?, BinaryOperator::ShiftRightZeroFill)?;
    (integer(shift) == Some(16)).then(|| local(state)).flatten()
}

fn program_byte(expression: &Expression<'_>) -> Option<(usize, usize, i32)> {
    let (read, offset) = binary(masked(expression)?, BinaryOperator::Subtraction)?;
    let Expression::Member(program, Property::Computed(index)) = read else {
        return None;
    };
    let Expression::Update {
        target: Target::Name(Name::Local(index, _)),
        operator: UpdateOperator::Increment,
        prefix: false,
    } = &**index
    else {
        return None;
    };
    Some((local(program)?, *index, integer(offset)?))
}

#[cfg(test)]
#[path = "native_byte_tests.rs"]
mod tests;
