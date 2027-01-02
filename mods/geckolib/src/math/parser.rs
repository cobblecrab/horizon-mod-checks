//! From text to a formula, step for step as the original's `MathParser`, so that the odd cases come out the same.
use super::value::{Builtin, CustomFunction, Function, Node, Operator, Variable, is_existing_variable, variable_for};
use super::MathValue;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

type Result<T> = std::result::Result<T, String>;

static CUSTOM: LazyLock<RwLock<HashMap<String, (usize, CustomFunction)>>> = LazyLock::new(RwLock::default);

/// `MathParser.registerFunction`: adds a function, or takes the place of one. `name` has its `math.` in front.
pub fn register_function(name: &str, min_args: usize, function: impl Fn(&[f64]) -> f64 + Send + Sync + 'static) {
    let old = CUSTOM.write().unwrap_or_else(PoisonError::into_inner).insert(name.to_owned(), (min_args, Arc::new(function)));
    if old.is_some() || Builtin::ALL.iter().any(|(n, ..)| *n == name) {
        crate::said::say!("Duplicate registration of MathFunction: '{name}'. Ignore if intentional override");
    }
}

pub fn is_function_registered(name: &str) -> bool {
    find_function(name).is_some()
}

fn find_function(name: &str) -> Option<(usize, Function)> {
    if !name.starts_with("math.") && CUSTOM.read().unwrap_or_else(PoisonError::into_inner).is_empty() {
        return None;
    }
    if let Some((min, function)) = CUSTOM.read().unwrap_or_else(PoisonError::into_inner).get(name) {
        return Some((*min, Function::Custom(function.clone())));
    }
    Builtin::ALL.iter().find(|(n, ..)| *n == name).map(|(_, f, min)| (*min, Function::Builtin(*f)))
}

/// A piece of the text: a word or sign, or what stood between brackets.
#[derive(Clone)]
enum Symbol {
    Text(String),
    Values(Vec<MathValue>),
}

impl Symbol {
    fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Values(_) => None,
        }
    }
    fn is_operator(&self) -> bool {
        self.text().is_some_and(|t| Operator::named(t).is_some())
    }
}

/// Reads formulas. `folding` turns everything that never changes into its number at once, as the original does for files.
#[derive(Clone, Copy, Debug, Default)]
pub struct MathParser {
    folding: bool,
}

impl MathParser {
    /// `MathParser.create`.
    pub fn new() -> Self {
        Self { folding: false }
    }
    /// `MathParser.createWithDeduplication`.
    pub fn folding() -> Self {
        Self { folding: true }
    }

    fn done(&self, value: Node) -> MathValue {
        Arc::new(if self.folding && !value.is_mutable() { Node::Constant(value.get(None)) } else { value })
    }

    pub fn constant(&self, value: f64) -> MathValue {
        Arc::new(Node::Constant(value))
    }
    /// The value with a minus in front.
    pub fn negative(&self, value: MathValue) -> MathValue {
        self.done(Node::Negative(value))
    }
    /// The value from degrees to radians.
    pub fn to_rad(&self, value: MathValue) -> MathValue {
        self.done(Node::Function(Function::Builtin(Builtin::ToRad), vec![value]))
    }

    /// `compileMolang`.
    pub fn compile(&self, text: &str) -> Result<MathValue> {
        const RETURN: &str = "return ";
        if let Some(rest) = text.strip_prefix(RETURN) {
            return self.expression(rest.split(';').next().unwrap_or(""));
        }
        if !text.contains(';') {
            return self.expression(text);
        }
        // `String.split` leaves out what is empty at the end.
        let mut parts: Vec<&str> = text.split(';').collect();
        while parts.last().is_some_and(|p| p.is_empty()) {
            parts.pop();
        }
        let mut values = Vec::with_capacity(parts.len());
        for part in parts {
            let returned = part.strip_prefix(RETURN);
            values.push(self.expression(returned.unwrap_or(part))?);
            if returned.is_some() {
                break;
            }
        }
        if values.is_empty() {
            return Err("Index -1 out of bounds for length 0".to_owned());
        }
        Ok(self.done(Node::Compound(values)))
    }

    fn expression(&self, text: &str) -> Result<MathValue> {
        decompose(text)
            .and_then(|chars| self.compile_symbols(&chars))
            .and_then(|symbols| self.parse(&symbols))
            .map_err(|e| format!("Failed to parse expression '{text}'\n-> {e}"))
    }

    fn compile_symbols(&self, chars: &[u8]) -> Result<Vec<Symbol>> {
        let mut symbols: Vec<Symbol> = Vec::new();
        let mut buffer: Vec<u8> = Vec::new();
        let mut last_sign: Option<usize> = None;
        let text = |buffer: &mut Vec<u8>| Symbol::Text(String::from_utf8(std::mem::take(buffer)).unwrap_or_default());
        let mut i = 0;
        while i < chars.len() {
            let ch = chars[i];
            if ch == b'-' && buffer.is_empty() && (symbols.is_empty() || last_sign == Some(symbols.len() - 1)) {
                buffer.push(ch);
                i += 1;
                continue;
            }
            if let Some(sign) = sign_at(chars, i) {
                i += sign.len();
                if !buffer.is_empty() {
                    symbols.push(text(&mut buffer));
                }
                last_sign = Some(symbols.len());
                symbols.push(Symbol::Text(sign.to_owned()));
                continue;
            }
            if ch != b'(' {
                buffer.push(ch);
                i += 1;
                continue;
            }
            if !buffer.is_empty() {
                symbols.push(text(&mut buffer));
            }
            let mut values = Vec::new();
            let mut depth = 1;
            for (j, &inside) in chars.iter().enumerate().skip(i + 1) {
                match inside {
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    b',' if depth == 1 => {
                        values.push(self.parse(&self.compile_symbols(&std::mem::take(&mut buffer))?)?);
                        continue;
                    }
                    _ => {}
                }
                if depth > 0 {
                    buffer.push(inside);
                    continue;
                }
                if !buffer.is_empty() {
                    let negative = symbols.last().and_then(Symbol::text) == Some("-")
                        && (symbols.len() == 1 || symbols[symbols.len() - 2].is_operator());
                    if negative {
                        symbols.pop();
                    }
                    let value = self.parse(&self.compile_symbols(&std::mem::take(&mut buffer))?)?;
                    values.push(if negative { self.negative(value) } else { value });
                }
                i = j;
                symbols.push(Symbol::Values(values));
                break;
            }
            i += 1;
        }
        if !buffer.is_empty() {
            symbols.push(text(&mut buffer));
        }
        Ok(symbols)
    }

    fn parse(&self, symbols: &[Symbol]) -> Result<MathValue> {
        if let [Symbol::Text(name), Symbol::Values(args)] = symbols
            && (name.starts_with('-') || name.starts_with('!') || is_function_registered(name))
        {
            return self
                .function(name, args.clone())?
                .ok_or_else(|| format!("Unable to parse function '{name}' with {} arguments", args.len()));
        }
        let value = if let [one] = symbols {
            self.single(one)?
        } else {
            match self.ternary(symbols)? {
                Some(value) => Some(value),
                None => self.calculation(symbols)?,
            }
        };
        value.ok_or_else(|| {
            let shown: Vec<&str> = symbols.iter().map(|s| s.text().unwrap_or("(...)")).collect();
            format!("Unable to parse compiled symbols from expression: {shown:?}")
        })
    }

    fn single(&self, symbol: &Symbol) -> Result<Option<MathValue>> {
        let word = match symbol {
            Symbol::Values(values) => {
                let first = values.first().ok_or("NoSuchElementException")?;
                return Ok(Some(self.done(Node::Group(first.clone()))));
            }
            Symbol::Text(word) => word,
        };
        if let Some(rest) = word.strip_prefix('!') {
            return Ok(self.single(&Symbol::Text(rest.to_owned()))?.map(|v| self.done(Node::Not(v))));
        }
        if is_numeric(word) {
            return Ok(Some(self.constant(word.parse().map_err(|e| format!("{e}"))?)));
        }
        if is_likely_variable(word) {
            let of = |v: Arc<Variable>| Arc::new(Node::Variable(v));
            return Ok(Some(match word.strip_prefix('-') {
                Some(rest) => Arc::new(Node::Negative(of(variable_for(rest)))),
                None => of(variable_for(word)),
            }));
        }
        if is_function_registered(word) {
            return self.function(word, Vec::new());
        }
        Ok(None)
    }

    fn calculation(&self, symbols: &[Symbol]) -> Result<Option<MathValue>> {
        if symbols.len() < 3 {
            return Ok(None);
        }
        let mut operators = Vec::new();
        let mut parts = Vec::new();
        let mut start = 0;
        for (i, symbol) in symbols.iter().enumerate() {
            let Some(operator) = symbol.text().and_then(Operator::named) else { continue };
            if operator == Operator::Assign {
                let Node::Variable(variable) = &*self.parse(&symbols[..i])? else {
                    return Err("Attempted to assign a value to a non-variable".to_owned());
                };
                let value = self.parse(&symbols[i + 1..])?;
                return Ok(Some(Arc::new(Node::Assign(variable.clone(), value))));
            }
            parts.push(self.parse(&symbols[start..i])?);
            operators.push(operator);
            start = i + 1;
        }
        if parts.is_empty() {
            return Ok(None);
        }
        parts.push(self.parse(&symbols[start..])?);
        while !operators.is_empty() {
            // The strongest sign first, and of equals the one furthest left.
            let mut best = 0;
            for (i, operator) in operators.iter().enumerate() {
                if operator.precedence() > operators[best].precedence() {
                    best = i;
                }
            }
            let operator = operators.remove(best);
            let right = parts.remove(best + 1);
            parts[best] = Arc::new(Node::Calculation(operator, parts[best].clone(), right));
        }
        Ok(parts.pop())
    }

    fn ternary(&self, symbols: &[Symbol]) -> Result<Option<MathValue>> {
        if symbols.len() < 3 {
            return Ok(None);
        }
        let (mut question, mut middle, mut last_colon) = (None, None, 0);
        let mut depth = 0;
        for (i, symbol) in symbols.iter().enumerate() {
            match symbol.text() {
                Some("?") => {
                    question.get_or_insert(i);
                    depth += 1;
                }
                Some(":") => {
                    if depth == 1 && middle.is_none() && question.is_some() {
                        middle = Some(i);
                    }
                    depth -= 1;
                    last_colon = i;
                }
                _ => {}
            }
        }
        match (question, middle) {
            (Some(question), Some(middle)) if depth == 0 && last_colon < symbols.len() - 1 => {
                let condition = self.parse(&symbols[..question])?;
                let yes = self.parse(&symbols[question + 1..middle])?;
                let no = self.parse(&symbols[last_colon + 1..])?;
                Ok(Some(self.done(Node::Ternary(condition, yes, no))))
            }
            _ => Ok(None),
        }
    }

    fn function(&self, name: &str, args: Vec<MathValue>) -> Result<Option<MathValue>> {
        for (sign, wrap) in [('!', Node::Not as fn(MathValue) -> Node), ('-', Node::Negative)] {
            if let Some(rest) = name.strip_prefix(sign) {
                if rest.is_empty() {
                    let first = args.into_iter().next().ok_or("NoSuchElementException")?;
                    return Ok(Some(if sign == '!' { self.done(wrap(first)) } else { Arc::new(wrap(first)) }));
                }
                return Ok(self.function(rest, args)?.map(|v| self.done(wrap(v))));
            }
        }
        let Some((min, function)) = find_function(name) else { return Ok(None) };
        if args.len() < min {
            return Err(format!("Function '{name}' at least {min} arguments. Only {} given!", args.len()));
        }
        Ok(Some(self.done(Node::Function(function, args))))
    }
}

/// Checks the text and takes out the spaces.
fn decompose(text: &str) -> Result<Vec<u8>> {
    if text.is_empty() {
        return Ok(vec![0]);
    }
    let space = |b: u8| matches!(b, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r');
    let fine = |b: u8| b.is_ascii_alphanumeric() || space(b) || b"_+,-./*%^&|<>=!?:()".contains(&b);
    if !text.bytes().all(fine) {
        return Err(format!("Invalid characters found in expression: '{text}'"));
    }
    let chars: Vec<u8> = text.bytes().filter(|b| !space(*b)).map(|b| b.to_ascii_lowercase()).collect();
    let mut depth = 0;
    for ch in &chars {
        match ch {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return Err(format!("Closing parenthesis before opening parenthesis in expression '{text}'"));
        }
    }
    if depth != 0 {
        return Err(format!("Uneven parenthesis in expression, each opening brace must have a pairing close brace '{text}'"));
    }
    Ok(chars)
}

/// The longest sign that starts here.
fn sign_at(chars: &[u8], at: usize) -> Option<&str> {
    if !b"+-*/%^&|<>=!?:,".contains(&chars[at]) {
        return None;
    }
    for length in [2, 1] {
        if let Some(sign) = chars.get(at..at + length).and_then(|s| std::str::from_utf8(s).ok())
            && Operator::named(sign).is_some()
        {
            return Some(sign);
        }
    }
    matches!(chars[at], b'?' | b':' | b',').then(|| std::str::from_utf8(&chars[at..=at]).unwrap_or(""))
}

/// `^-?\d+(\.\d+)?$`: `.5` isn't a number here, but a variable nobody ever set.
fn is_numeric(word: &str) -> bool {
    let word = word.strip_prefix('-').unwrap_or(word);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match word.split_once('.') {
        Some((whole, part)) => digits(whole) && digits(part),
        None => digits(word),
    }
}

fn is_likely_variable(word: &str) -> bool {
    is_existing_variable(word)
        || (!is_numeric(word) && !is_function_registered(word) && Operator::named(word).is_none() && word != "?" && word != ":")
}
