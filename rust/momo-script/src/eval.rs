//! Evaluation of parsed [`Program`]s.
//!
//! The runtime uses this to execute `exec:` lines when no script plugin is
//! loaded. Namespaced calls (`random.rnd(10)`) are delegated to a [`Host`];
//! the `if` intrinsic and all operators are evaluated here.

use crate::{
    BinaryOp, Expr, LogicBinaryOp, Program, RawValue, Ref, UnaryOp, ValBinaryOp, ValueType,
};
use std::collections::HashMap;

/// The longest string [`ValBinaryOp::Mul`] may build.
///
/// Repetition count comes from script input, so an unbounded repeat could
/// allocate until the process dies.
const MAX_STRING_REPEAT: usize = 1_000_000;

/// Variable table shared between a program and the runtime context.
pub type Vars = HashMap<String, RawValue>;

/// Resolves calls in a namespace, such as `random.rnd(10)`.
pub trait Host {
    /// Calls `name` in `namespace` with already-evaluated arguments.
    fn call(&mut self, namespace: &str, name: &str, args: &[RawValue]) -> RawValue;
}

/// A [`Host`] that resolves no namespaced calls.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoHost;

impl Host for NoHost {
    fn call(&mut self, _namespace: &str, _name: &str, _args: &[RawValue]) -> RawValue {
        RawValue::Unit
    }
}

impl Program {
    /// Evaluates the program against `ctx`, returning the last expression.
    ///
    /// Variables prefixed with `$` are read from and written to `ctx`; bare
    /// variables live for the duration of this call. Arithmetic wraps and a
    /// division by zero yields [`RawValue::Unit`] instead of panicking.
    pub fn eval(&self, ctx: &mut Vars, host: &mut impl Host) -> RawValue {
        let mut local = Vars::new();
        let mut result = RawValue::Unit;
        for expr in &self.0 {
            result = eval_expr(expr, ctx, &mut local, host);
        }
        result
    }
}

fn eval_expr(expr: &Expr, ctx: &mut Vars, local: &mut Vars, host: &mut impl Host) -> RawValue {
    match expr {
        Expr::Ref(reference) => eval_ref(reference, ctx, local),
        Expr::Const(value) => value.clone(),
        Expr::Unary(op, operand) => eval_unary(op, operand.eval(ctx, local, host)),
        Expr::Binary(lhs, op, rhs) => eval_binary(lhs, op, rhs, ctx, local, host),
        Expr::Call(namespace, name, args) => eval_call(namespace, name, args, ctx, local, host),
    }
}

impl Expr {
    fn eval(&self, ctx: &mut Vars, local: &mut Vars, host: &mut impl Host) -> RawValue {
        eval_expr(self, ctx, local, host)
    }
}

fn eval_ref(reference: &Ref, ctx: &Vars, local: &Vars) -> RawValue {
    let value = match reference {
        Ref::Var(name) => local.get(name),
        Ref::Ctx(name) => ctx.get(name),
    };
    value.cloned().unwrap_or_default()
}

fn eval_unary(op: &UnaryOp, value: RawValue) -> RawValue {
    match op {
        UnaryOp::Positive => RawValue::Num(value.get_num()),
        UnaryOp::Negative => RawValue::Num(value.get_num().wrapping_neg()),
        UnaryOp::Not => match value {
            RawValue::Unit => RawValue::Unit,
            RawValue::Bool(b) => RawValue::Bool(!b),
            RawValue::Num(n) => RawValue::Num(!n),
            RawValue::Str(_) => RawValue::Str(String::new()),
        },
    }
}

fn eval_binary(
    lhs: &Expr,
    op: &BinaryOp,
    rhs: &Expr,
    ctx: &mut Vars,
    local: &mut Vars,
    host: &mut impl Host,
) -> RawValue {
    match op {
        BinaryOp::Val(op) => eval_value_op(lhs, op, rhs, ctx, local, host),
        BinaryOp::Logic(op) => eval_logic_op(lhs, op, rhs, ctx, local, host),
        BinaryOp::Assign => {
            let value = rhs.eval(ctx, local, host);
            assign(lhs, value, ctx, local)
        }
        BinaryOp::Inplace(op) => {
            let value = eval_value_op(lhs, op, rhs, ctx, local, host);
            assign(lhs, value, ctx, local)
        }
    }
}

fn eval_value_op(
    lhs: &Expr,
    op: &ValBinaryOp,
    rhs: &Expr,
    ctx: &mut Vars,
    local: &mut Vars,
    host: &mut impl Host,
) -> RawValue {
    let lhs = lhs.eval(ctx, local, host);
    let rhs = rhs.eval(ctx, local, host);
    match lhs.get_type().max(rhs.get_type()) {
        ValueType::Unit => RawValue::Unit,
        ValueType::Bool => match op {
            ValBinaryOp::Add
            | ValBinaryOp::Minus
            | ValBinaryOp::Mul
            | ValBinaryOp::Div
            | ValBinaryOp::Mod => match num_op(lhs.get_num(), op, rhs.get_num()) {
                Some(value) => RawValue::Num(value),
                None => RawValue::Unit,
            },
            ValBinaryOp::And => RawValue::Bool(lhs.get_bool() && rhs.get_bool()),
            ValBinaryOp::Or => RawValue::Bool(lhs.get_bool() || rhs.get_bool()),
            ValBinaryOp::Xor => RawValue::Bool(lhs.get_bool() ^ rhs.get_bool()),
        },
        ValueType::Num => match num_op(lhs.get_num(), op, rhs.get_num()) {
            Some(value) => RawValue::Num(value),
            None => RawValue::Unit,
        },
        ValueType::Str => str_op(lhs, op, rhs),
    }
}

fn num_op(lhs: i64, op: &ValBinaryOp, rhs: i64) -> Option<i64> {
    match op {
        ValBinaryOp::Add => Some(lhs.wrapping_add(rhs)),
        ValBinaryOp::Minus => Some(lhs.wrapping_sub(rhs)),
        ValBinaryOp::Mul => Some(lhs.wrapping_mul(rhs)),
        ValBinaryOp::Div => lhs.checked_div(rhs),
        ValBinaryOp::Mod => lhs.checked_rem(rhs),
        ValBinaryOp::And => Some(lhs & rhs),
        ValBinaryOp::Or => Some(lhs | rhs),
        ValBinaryOp::Xor => Some(lhs ^ rhs),
    }
}

fn str_op(lhs: RawValue, op: &ValBinaryOp, rhs: RawValue) -> RawValue {
    match op {
        ValBinaryOp::Add => RawValue::Str((lhs.get_str() + rhs.get_str()).into_owned()),
        ValBinaryOp::Mul => {
            let (text, count) = match (lhs.get_type(), rhs.get_type()) {
                (ValueType::Num, ValueType::Str) => (rhs.get_str(), lhs.get_num()),
                (ValueType::Str, ValueType::Num) => (lhs.get_str(), rhs.get_num()),
                _ => return RawValue::Unit,
            };
            let count = usize::try_from(count)
                .ok()
                .filter(|n| *n <= MAX_STRING_REPEAT)
                .unwrap_or_default();
            RawValue::Str(text.repeat(count))
        }
        _ => RawValue::Unit,
    }
}

fn eval_logic_op(
    lhs: &Expr,
    op: &LogicBinaryOp,
    rhs: &Expr,
    ctx: &mut Vars,
    local: &mut Vars,
    host: &mut impl Host,
) -> RawValue {
    let result = match op {
        LogicBinaryOp::And => {
            lhs.eval(ctx, local, host).get_bool() && rhs.eval(ctx, local, host).get_bool()
        }
        LogicBinaryOp::Or => {
            lhs.eval(ctx, local, host).get_bool() || rhs.eval(ctx, local, host).get_bool()
        }
        op => {
            let lhs = lhs.eval(ctx, local, host);
            let rhs = rhs.eval(ctx, local, host);
            match lhs.get_type().max(rhs.get_type()) {
                ValueType::Unit => false,
                ValueType::Bool => ord_op(&lhs.get_bool(), op, &rhs.get_bool()),
                ValueType::Num => ord_op(&lhs.get_num(), op, &rhs.get_num()),
                ValueType::Str => ord_op(&lhs.get_str(), op, &rhs.get_str()),
            }
        }
    };
    RawValue::Bool(result)
}

fn ord_op<T: Ord>(lhs: &T, op: &LogicBinaryOp, rhs: &T) -> bool {
    match op {
        LogicBinaryOp::Eq => lhs == rhs,
        LogicBinaryOp::Neq => lhs != rhs,
        LogicBinaryOp::Lt => lhs < rhs,
        LogicBinaryOp::Le => lhs <= rhs,
        LogicBinaryOp::Gt => lhs > rhs,
        LogicBinaryOp::Ge => lhs >= rhs,
        LogicBinaryOp::And | LogicBinaryOp::Or => false,
    }
}

fn assign(target: &Expr, value: RawValue, ctx: &mut Vars, local: &mut Vars) -> RawValue {
    if let Expr::Ref(reference) = target {
        match reference {
            Ref::Var(name) => local.insert(name.clone(), value),
            Ref::Ctx(name) => ctx.insert(name.clone(), value),
        };
    }
    RawValue::Unit
}

fn eval_call(
    namespace: &str,
    name: &str,
    args: &[Expr],
    ctx: &mut Vars,
    local: &mut Vars,
    host: &mut impl Host,
) -> RawValue {
    if namespace.is_empty() {
        if name == "if" {
            return match args.first() {
                Some(condition) if condition.eval(ctx, local, host).get_bool() => args
                    .get(1)
                    .map(|branch| branch.eval(ctx, local, host))
                    .unwrap_or_default(),
                _ => args
                    .get(2)
                    .map(|branch| branch.eval(ctx, local, host))
                    .unwrap_or_default(),
            };
        }
        return RawValue::Unit;
    }
    let args = args
        .iter()
        .map(|arg| arg.eval(ctx, local, host))
        .collect::<Vec<_>>();
    host.call(namespace, name, &args)
}

#[cfg(all(test, feature = "parser"))]
mod tests {
    use super::*;

    fn parse(source: &str) -> Program {
        source.parse().expect("program parses")
    }

    #[test]
    fn the_projection_expression_selects_a_branch() {
        let program = parse(
            r#"
            $next = if($? == 0, "tsuki_01_bold", if($? == 1, "tsuki_01_honest", "tsuki_01_careful"))
            "#,
        );
        let expected = [
            "tsuki_01_bold",
            "tsuki_01_honest",
            "tsuki_01_careful",
        ];
        for (index, tag) in expected.into_iter().enumerate() {
            let mut vars = Vars::from([("?".to_string(), RawValue::Num(index as i64))]);
            program.eval(&mut vars, &mut NoHost);
            assert_eq!(vars["next"], RawValue::Str(tag.to_string()), "index {index}");
        }
    }

    #[test]
    fn if_evaluates_only_the_chosen_branch() {
        let program = parse(r#"$value = if(true, "yes", missing.call())"#);
        let mut vars = Vars::new();
        program.eval(&mut vars, &mut NoHost);
        assert_eq!(vars["value"], RawValue::Str("yes".to_string()));
    }

    #[test]
    fn a_missing_context_variable_is_unit() {
        let program = parse(r#"$next"#);
        let mut vars = Vars::new();
        assert_eq!(program.eval(&mut vars, &mut NoHost), RawValue::Unit);
        assert!(vars.is_empty());
    }

    #[test]
    fn division_by_zero_yields_unit_and_never_panics() {
        let program = parse(r#"$value = 1 / 0"#);
        let mut vars = Vars::new();
        program.eval(&mut vars, &mut NoHost);
        assert_eq!(vars["value"], RawValue::Unit);
    }

    #[test]
    fn string_repetition_matches_the_plugin_semantics() {
        let mut vars = Vars::new();
        parse(r#"$a = 3 * "x""#).eval(&mut vars, &mut NoHost);
        parse(r#"$b = "x" * 2"#).eval(&mut vars, &mut NoHost);
        parse(r#"$c = "x" * "y""#).eval(&mut vars, &mut NoHost);
        assert_eq!(vars["a"], RawValue::Str("xxx".to_string()));
        assert_eq!(vars["b"], RawValue::Str("xx".to_string()));
        assert_eq!(vars["c"], RawValue::Unit);
    }
}
