//! Arithmetic formulas for scene figures. The model writes them as data;
//! this module parses and evaluates them. Nothing is ever executed: only
//! numbers, names, `+ - * / ^`, parentheses and a few named functions.

use std::collections::BTreeMap;

const MAX_LEN: usize = 200;
const MAX_DEPTH: usize = 24;
const FUNCTIONS: [&str; 7] = ["min", "max", "round", "abs", "sqrt", "floor", "ceil"];

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
    Var(String),
    Neg(Box<Expr>),
    Bin(char, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Name(String),
    Op(char),
}

fn tokens(src: &str) -> Result<Vec<Tok>, String> {
    if src.len() > MAX_LEN {
        return Err("formula too long".into());
    }
    let mut out = Vec::new();
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            out.push(Tok::Num(s.parse().map_err(|_| format!("bad number {s}"))?));
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            out.push(Tok::Name(chars[start..i].iter().collect()));
        } else if "+-*/^(),".contains(c) {
            out.push(Tok::Op(c));
            i += 1;
        } else {
            return Err(format!("unexpected '{c}'"));
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    at: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }
    fn eat(&mut self, op: char) -> bool {
        if self.peek() == Some(&Tok::Op(op)) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn deeper(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            Err("formula nested too deeply".into())
        } else {
            Ok(())
        }
    }
    // sum := product (('+'|'-') product)*
    fn sum(&mut self) -> Result<Expr, String> {
        let mut left = self.product()?;
        loop {
            let op = if self.eat('+') {
                '+'
            } else if self.eat('-') {
                '-'
            } else {
                return Ok(left);
            };
            left = Expr::Bin(op, Box::new(left), Box::new(self.product()?));
        }
    }
    // product := power (('*'|'/') power)*
    fn product(&mut self) -> Result<Expr, String> {
        let mut left = self.power()?;
        loop {
            let op = if self.eat('*') {
                '*'
            } else if self.eat('/') {
                '/'
            } else {
                return Ok(left);
            };
            left = Expr::Bin(op, Box::new(left), Box::new(self.power()?));
        }
    }
    // power := unary ('^' power)?   (right associative)
    fn power(&mut self) -> Result<Expr, String> {
        let base = self.unary()?;
        if self.eat('^') {
            self.deeper()?;
            let exp = self.power()?;
            self.depth -= 1;
            return Ok(Expr::Bin('^', Box::new(base), Box::new(exp)));
        }
        Ok(base)
    }
    fn unary(&mut self) -> Result<Expr, String> {
        if self.eat('-') {
            self.deeper()?;
            let e = self.unary()?;
            self.depth -= 1;
            return Ok(Expr::Neg(Box::new(e)));
        }
        if self.eat('+') {
            return self.unary();
        }
        self.atom()
    }
    fn atom(&mut self) -> Result<Expr, String> {
        match self.toks.get(self.at).cloned() {
            Some(Tok::Num(n)) => {
                self.at += 1;
                Ok(Expr::Num(n))
            }
            Some(Tok::Name(name)) => {
                self.at += 1;
                if self.eat('(') {
                    if !FUNCTIONS.contains(&name.as_str()) {
                        return Err(format!("unknown function {name}"));
                    }
                    self.deeper()?;
                    let mut args = vec![self.sum()?];
                    while self.eat(',') {
                        args.push(self.sum()?);
                    }
                    self.depth -= 1;
                    if !self.eat(')') {
                        return Err("missing ')'".into());
                    }
                    let want_two = matches!(name.as_str(), "min" | "max");
                    if (want_two && args.len() < 2) || (!want_two && args.len() != 1) {
                        return Err(format!("wrong number of arguments to {name}"));
                    }
                    Ok(Expr::Call(name, args))
                } else {
                    Ok(Expr::Var(name))
                }
            }
            Some(Tok::Op('(')) => {
                self.at += 1;
                self.deeper()?;
                let e = self.sum()?;
                self.depth -= 1;
                if !self.eat(')') {
                    return Err("missing ')'".into());
                }
                Ok(e)
            }
            other => Err(format!("unexpected {other:?}")),
        }
    }
}

pub fn parse(src: &str) -> Result<Expr, String> {
    let mut p = Parser {
        toks: tokens(src)?,
        at: 0,
        depth: 0,
    };
    let e = p.sum()?;
    if p.at != p.toks.len() {
        return Err("unexpected text after the formula".into());
    }
    Ok(e)
}

impl Expr {
    /// Names the formula reads.
    pub fn vars(&self, out: &mut Vec<String>) {
        match self {
            Expr::Num(_) => {}
            Expr::Var(v) => out.push(v.clone()),
            Expr::Neg(e) => e.vars(out),
            Expr::Bin(_, a, b) => {
                a.vars(out);
                b.vars(out);
            }
            Expr::Call(_, args) => args.iter().for_each(|a| a.vars(out)),
        }
    }

    /// NaN for an unknown name or an undefined result (0/0, sqrt of -1).
    pub fn eval(&self, env: &BTreeMap<String, f64>) -> f64 {
        match self {
            Expr::Num(n) => *n,
            Expr::Var(v) => env.get(v).copied().unwrap_or(f64::NAN),
            Expr::Neg(e) => -e.eval(env),
            Expr::Bin(op, a, b) => {
                let (a, b) = (a.eval(env), b.eval(env));
                match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' => a / b,
                    _ => a.powf(b),
                }
            }
            Expr::Call(f, args) => {
                let v: Vec<f64> = args.iter().map(|a| a.eval(env)).collect();
                match f.as_str() {
                    "min" => v.iter().copied().fold(f64::INFINITY, f64::min),
                    "max" => v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                    "round" => v[0].round(),
                    "abs" => v[0].abs(),
                    "sqrt" => v[0].sqrt(),
                    "floor" => v[0].floor(),
                    _ => v[0].ceil(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn arithmetic_follows_the_usual_rules() {
        let e = env(&[("days", 10.0), ("rate", 2.0)]);
        let v = |s: &str| parse(s).unwrap().eval(&e);
        assert_eq!(v("1 + 2 * 3"), 7.0);
        assert_eq!(v("(1 + 2) * 3"), 9.0);
        assert_eq!(v("2 ^ 3 ^ 2"), 512.0, "power is right associative");
        assert_eq!(v("-days + 4"), -6.0);
        assert_eq!(v("1000 * days / rate"), 5000.0);
        assert_eq!(v("max(0, 100 - days * 15)"), 0.0);
        assert_eq!(v("min(days, rate, 7)"), 2.0);
        assert_eq!(v("round(days / 3)"), 3.0);
        assert!(v("unknown * 2").is_nan());
        let mut names = Vec::new();
        parse("max(days, rate) * days").unwrap().vars(&mut names);
        assert_eq!(names, ["days", "rate", "days"]);
    }

    #[test]
    fn anything_but_arithmetic_is_refused() {
        for bad in [
            "",
            "1 +",
            "(1 + 2",
            "alert(1)",
            "days; rm",
            "a.b",
            "\"text\"",
            "max(1)",
            "round(1, 2)",
            "1 2",
            &"(".repeat(40),
            &"1+".repeat(150),
            "constructor.constructor('alert(1)')()",
            "__proto__.x",
            "eval(1)",
            "import('fs')",
            "x => x",
            "`${days}`",
            "days[0]",
            "Function(1)",
        ] {
            assert!(parse(bad).is_err(), "{bad:?} should be refused");
        }
    }
}
