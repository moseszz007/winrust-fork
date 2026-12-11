//! The Start search's calculator: a tiny recursive-descent evaluator for `2+2`, `(1+2)*3`, `10%4`, `2^10`.
//! Only digits and `+ - * / % ^ ( )` are accepted; anything else (an app name) is not an expression.

/// Evaluates the typed text, or None when it is not a complete arithmetic expression.
pub fn eval(input: &str) -> Option<f64> {
    let s: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    let s = s.replace(',', ".");
    if s.is_empty() || !s.chars().any(|c| c.is_ascii_digit()) || !s.chars().any(|c| "+-*/%^".contains(c)) {
        return None;
    }
    let mut p = P { b: s.as_bytes(), i: 0 };
    let v = p.expr()?;
    if p.i != p.b.len() || !v.is_finite() {
        return None;
    }
    Some(v)
}

/// The result as a label shows it: an integer when it is one, otherwise up to six decimals without trailing zeros.
pub fn pretty(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 9.0e15 {
        return format!("{}", v as i64);
    }
    let s = format!("{:.6}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

struct P<'a> {
    b: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        loop {
            match self.peek() {
                Some(b'+') => {
                    self.i += 1;
                    v += self.term()?;
                }
                Some(b'-') => {
                    self.i += 1;
                    v -= self.term()?;
                }
                _ => return Some(v),
            }
        }
    }

    fn term(&mut self) -> Option<f64> {
        let mut v = self.unary()?;
        loop {
            match self.peek() {
                Some(b'*') => {
                    self.i += 1;
                    v *= self.unary()?;
                }
                Some(b'/') => {
                    self.i += 1;
                    let d = self.unary()?;
                    if d == 0.0 {
                        return None;
                    }
                    v /= d;
                }
                Some(b'%') => {
                    self.i += 1;
                    let d = self.unary()?;
                    if d == 0.0 {
                        return None;
                    }
                    v %= d;
                }
                _ => return Some(v),
            }
        }
    }

    fn unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(b'-') => {
                self.i += 1;
                Some(-self.unary()?)
            }
            Some(b'+') => {
                self.i += 1;
                self.unary()
            }
            _ => self.power(),
        }
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.atom()?;
        if self.peek() == Some(b'^') {
            self.i += 1;
            let e = self.unary()?; // right-associative, and 2^-1 works
            return Some(base.powf(e));
        }
        Some(base)
    }

    fn atom(&mut self) -> Option<f64> {
        if self.peek() == Some(b'(') {
            self.i += 1;
            let v = self.expr()?;
            if self.peek() != Some(b')') {
                return None;
            }
            self.i += 1;
            return Some(v);
        }
        let start = self.i;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == b'.' {
                self.i += 1;
            } else {
                break;
            }
        }
        if start == self.i {
            return None;
        }
        std::str::from_utf8(&self.b[start..self.i]).ok()?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic() {
        assert_eq!(eval("2+2"), Some(4.0));
        assert_eq!(eval("2 + 3 * 4"), Some(14.0));
        assert_eq!(eval("(2+3)*4"), Some(20.0));
        assert_eq!(eval("10%4"), Some(2.0));
        assert_eq!(eval("2^10"), Some(1024.0));
        assert_eq!(eval("2^-1"), Some(0.5));
        assert_eq!(eval("1,5*2"), Some(3.0));
        assert_eq!(eval("-3+1"), Some(-2.0));
    }

    #[test]
    fn rejects_names_and_incomplete_input() {
        assert_eq!(eval("telegram"), None);
        assert_eq!(eval("2+"), None);
        assert_eq!(eval("(2+2"), None);
        assert_eq!(eval("10/0"), None);
        assert_eq!(eval("42"), None); // a number alone is not a calculation
    }

    #[test]
    fn pretty_numbers() {
        assert_eq!(pretty(4.0), "4");
        assert_eq!(pretty(2.5), "2.5");
        assert_eq!(pretty(1.0 / 3.0), "0.333333");
        assert_eq!(pretty(-12.0), "-12");
    }
}
