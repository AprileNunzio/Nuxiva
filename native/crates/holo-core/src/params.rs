use std::borrow::Cow;
use std::collections::BTreeMap;

use serde_json::{Map, Number, Value};

use crate::error::{HoloError, HoloResult};

const MAX_PARAMS: usize = 64;
const MAX_EXPR: usize = 160;
const MAX_DEPTH: usize = 32;
const MAX_WALK: usize = 8;
const LIMIT: f64 = 1.0e6;
const TEXT_KEYS: [&str; 11] = [
    "name", "label", "info", "group", "color", "title", "kind", "shape", "motion", "type", "source",
];

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Id(String),
    Op(char),
}

type Vars = BTreeMap<String, f64>;

fn tokens(source: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = source.chars().collect();
    let mut out = Vec::new();
    let mut at = 0_usize;
    while let Some(&c) = chars.get(at) {
        if c.is_whitespace() {
            at = at.saturating_add(1);
        } else if c.is_ascii_digit() || c == '.' {
            let start = at;
            while chars
                .get(at)
                .is_some_and(|d| d.is_ascii_digit() || *d == '.')
            {
                at = at.saturating_add(1);
            }
            let text: String = chars.get(start..at)?.iter().collect();
            out.push(Token::Num(text.parse().ok()?));
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = at;
            while chars
                .get(at)
                .is_some_and(|d| d.is_ascii_alphanumeric() || *d == '_')
            {
                at = at.saturating_add(1);
            }
            out.push(Token::Id(chars.get(start..at)?.iter().collect()));
        } else if "+-*/^(),".contains(c) {
            out.push(Token::Op(c));
            at = at.saturating_add(1);
        } else {
            return None;
        }
    }
    Some(out)
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    vars: &'a Vars,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn eat(&mut self, op: char) -> bool {
        if self.peek() == Some(&Token::Op(op)) {
            self.at = self.at.saturating_add(1);
            true
        } else {
            false
        }
    }

    fn sum(&mut self, depth: usize) -> Option<f64> {
        let mut value = self.product(depth)?;
        loop {
            if self.eat('+') {
                value += self.product(depth)?;
            } else if self.eat('-') {
                value -= self.product(depth)?;
            } else {
                return Some(value);
            }
        }
    }

    fn product(&mut self, depth: usize) -> Option<f64> {
        let mut value = self.unary(depth)?;
        loop {
            if self.eat('*') {
                value *= self.unary(depth)?;
            } else if self.eat('/') {
                let divisor = self.unary(depth)?;
                if divisor == 0.0 {
                    return None;
                }
                value /= divisor;
            } else {
                return Some(value);
            }
        }
    }

    fn unary(&mut self, depth: usize) -> Option<f64> {
        if self.eat('-') {
            return self
                .unary(depth.checked_add(1).filter(|d| *d <= MAX_DEPTH)?)
                .map(|v| -v);
        }
        let base = self.atom(depth)?;
        if self.eat('^') {
            let exponent = self.unary(depth.checked_add(1).filter(|d| *d <= MAX_DEPTH)?)?;
            let power = base.powf(exponent);
            return power.is_finite().then_some(power);
        }
        Some(base)
    }

    fn arguments(&mut self, depth: usize) -> Option<Vec<f64>> {
        let mut values = vec![self.sum(depth)?];
        while self.eat(',') {
            values.push(self.sum(depth)?);
            if values.len() > 8 {
                return None;
            }
        }
        self.eat(')').then_some(values)
    }

    fn atom(&mut self, depth: usize) -> Option<f64> {
        let depth = depth.checked_add(1).filter(|d| *d <= MAX_DEPTH)?;
        match self.peek()?.clone() {
            Token::Num(value) => {
                self.at = self.at.saturating_add(1);
                Some(value)
            }
            Token::Op('(') => {
                self.at = self.at.saturating_add(1);
                let value = self.sum(depth)?;
                self.eat(')').then_some(value)
            }
            Token::Id(name) => {
                self.at = self.at.saturating_add(1);
                if self.eat('(') {
                    let args = self.arguments(depth)?;
                    return call(&name, &args);
                }
                if name == "pi" {
                    return Some(std::f64::consts::PI);
                }
                self.vars.get(&name).copied()
            }
            Token::Op(_) => None,
        }
    }
}

fn call(name: &str, args: &[f64]) -> Option<f64> {
    match (name, args) {
        ("min", [a, b]) => Some(a.min(*b)),
        ("max", [a, b]) => Some(a.max(*b)),
        ("sqrt", [a]) if *a >= 0.0 => Some(a.sqrt()),
        ("abs", [a]) => Some(a.abs()),
        ("sin", [a]) => Some(a.to_radians().sin()),
        ("cos", [a]) => Some(a.to_radians().cos()),
        _ => None,
    }
}

fn evaluate(source: &str, vars: &Vars) -> Option<f64> {
    if source.len() > MAX_EXPR {
        return None;
    }
    let list = tokens(source)?;
    let mut parser = Parser {
        tokens: &list,
        at: 0,
        vars,
    };
    let value = parser.sum(0)?;
    (parser.at == list.len() && value.is_finite() && value.abs() <= LIMIT).then_some(value)
}

fn number(value: f64) -> Option<Value> {
    let rounded = (value * 1.0e6).round() / 1.0e6;
    Number::from_f64(rounded).map(Value::Number)
}

fn variables(root: &Map<String, Value>) -> HoloResult<Vars> {
    let mut vars = Vars::new();
    if let Some(given) = root.get("params") {
        let map = given.as_object().ok_or(HoloError::BadParam)?;
        if map.len() > MAX_PARAMS {
            return Err(HoloError::BadParam);
        }
        for (key, value) in map {
            let n = value.as_f64().filter(|n| n.is_finite() && n.abs() <= LIMIT);
            valid_name(key)?;
            vars.insert(key.clone(), n.ok_or(HoloError::BadParam)?);
        }
    }
    if let Some(derived) = root.get("derived") {
        let list = derived.as_array().ok_or(HoloError::BadParam)?;
        if list.len() > MAX_PARAMS {
            return Err(HoloError::BadParam);
        }
        for entry in list {
            let pair = entry.as_array().filter(|p| p.len() == 2);
            let (name, expr) = pair
                .and_then(|p| Some((p.first()?.as_str()?, p.get(1)?.as_str()?)))
                .ok_or(HoloError::BadParam)?;
            valid_name(name)?;
            let value = evaluate(expr, &vars).ok_or(HoloError::BadParam)?;
            vars.insert(name.to_owned(), value);
        }
    }
    Ok(vars)
}

fn valid_name(name: &str) -> HoloResult<()> {
    let mut chars = name.chars();
    let first = chars.next().ok_or(HoloError::BadParam)?;
    let ok = (first.is_ascii_alphabetic() || first == '_')
        && name.len() <= 32
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    if ok && !matches!(name, "pi" | "min" | "max" | "sqrt" | "abs" | "sin" | "cos") {
        Ok(())
    } else {
        Err(HoloError::BadParam)
    }
}

fn walk(value: &mut Value, key: Option<&str>, vars: &Vars, depth: usize) -> HoloResult<()> {
    if depth > MAX_WALK {
        return Err(HoloError::BadParam);
    }
    match value {
        Value::String(text) if key.is_some_and(|k| !TEXT_KEYS.contains(&k)) => {
            if let Some(resolved) = evaluate(text, vars).and_then(number) {
                *value = resolved;
            }
        }
        Value::Array(items) => {
            for item in items {
                walk(item, key, vars, depth.saturating_add(1))?;
            }
        }
        Value::Object(map) => {
            for (name, item) in map.iter_mut() {
                walk(item, Some(name), vars, depth.saturating_add(1))?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn resolve(raw: &Value) -> HoloResult<Cow<'_, Value>> {
    let Some(root) = raw.as_object() else {
        return Ok(Cow::Borrowed(raw));
    };
    if !root.contains_key("params") && !root.contains_key("derived") {
        return Ok(Cow::Borrowed(raw));
    }
    let vars = variables(root)?;
    let mut copy = raw.clone();
    if let Some(parts) = copy.get_mut("parts") {
        walk(parts, Some("parts"), &vars, 0)?;
    }
    Ok(Cow::Owned(copy))
}
