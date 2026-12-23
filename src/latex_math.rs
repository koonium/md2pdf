/// Pure-Rust LaTeX-to-Typst math translator.
///
/// Converts common inline and display LaTeX expressions (fractions, roots,
/// integrals, sums, Greek letters, operators, accents, matrices, cases,
/// aligned blocks, subscripts/superscripts) into native Typst math syntax
/// without requiring external Typst packages.

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Command(String),
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Caret,
    Underscore,
    Amp,
    Newline,
    Whitespace,
    Char(char),
}

/// Returns `true` when `s` inside `$...$` looks like prose currency rather than math
/// (e.g. `$100 and $200` -> `100 and `).
pub fn looks_like_currency(s: &str) -> bool {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return true;
    }
    // Pandoc / GFM rule: inline math does not start or end with whitespace
    if s.starts_with(char::is_whitespace) || s.ends_with(char::is_whitespace) {
        return true;
    }
    // Currency heuristic: starts with digits, has whitespace + alphabetic words, and no math syntax
    let has_math_ops = trimmed.contains('\\')
        || trimmed.contains('^')
        || trimmed.contains('_')
        || trimmed.contains('=')
        || trimmed.contains('+')
        || trimmed.contains('*')
        || trimmed.contains('/')
        || trimmed.contains('<')
        || trimmed.contains('>');
    !has_math_ops
        && trimmed.chars().next().is_some_and(|c| c.is_ascii_digit())
        && trimmed.chars().any(char::is_whitespace)
        && trimmed.chars().any(|c| c.is_ascii_alphabetic())
}

/// Convert a LaTeX math string into native Typst math markup (without outer `$`).
pub fn latex_to_typst(latex: &str) -> String {
    let tokens = tokenize(latex);
    let mut parser = MathParser {
        tokens: &tokens,
        pos: 0,
    };
    parser.parse_sequence(StopCondition::Eof)
}

fn tokenize(input: &str) -> Vec<Token> {
    let chars: Vec<char> = input.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '\\' => {
                i += 1;
                if i >= chars.len() {
                    break;
                }
                if chars[i] == '\\' {
                    out.push(Token::Newline);
                    i += 1;
                    // Optional row spacing like \\[4pt]
                    if i < chars.len() && chars[i] == '[' {
                        while i < chars.len() && chars[i] != ']' {
                            i += 1;
                        }
                        if i < chars.len() {
                            i += 1;
                        }
                    }
                } else if chars[i].is_ascii_alphabetic() {
                    let start = i;
                    while i < chars.len() && chars[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let name: String = chars[start..i].iter().collect();
                    out.push(Token::Command(name));
                } else {
                    let sym = chars[i].to_string();
                    out.push(Token::Command(sym));
                    i += 1;
                }
            }
            '{' => {
                out.push(Token::LBrace);
                i += 1;
            }
            '}' => {
                out.push(Token::RBrace);
                i += 1;
            }
            '[' => {
                out.push(Token::LBracket);
                i += 1;
            }
            ']' => {
                out.push(Token::RBracket);
                i += 1;
            }
            '^' => {
                out.push(Token::Caret);
                i += 1;
            }
            '_' => {
                out.push(Token::Underscore);
                i += 1;
            }
            '&' => {
                out.push(Token::Amp);
                i += 1;
            }
            c if c.is_whitespace() => {
                while i < chars.len() && chars[i].is_whitespace() {
                    i += 1;
                }
                out.push(Token::Whitespace);
            }
            c => {
                out.push(Token::Char(c));
                i += 1;
            }
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StopCondition<'a> {
    Eof,
    RBrace,
    EndEnv(&'a str),
    RightDelim,
}

struct MathParser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl<'a> MathParser<'a> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let tok = self.tokens.get(self.pos).cloned();
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(Token::Whitespace)) {
            self.pos += 1;
        }
    }

    fn at_end_env(&self, expected: &str) -> bool {
        if !matches!(self.tokens.get(self.pos), Some(Token::Command(c)) if c == "end") {
            return false;
        }
        let mut idx = self.pos + 1;
        while matches!(self.tokens.get(idx), Some(Token::Whitespace)) {
            idx += 1;
        }
        if !matches!(self.tokens.get(idx), Some(Token::LBrace)) {
            return false;
        }
        idx += 1;
        let mut name = String::new();
        while let Some(tok) = self.tokens.get(idx) {
            match tok {
                Token::RBrace => return name.trim() == expected,
                Token::Char(c) => name.push(*c),
                Token::Whitespace => {}
                _ => return false,
            }
            idx += 1;
        }
        false
    }

    fn consume_end_env(&mut self) {
        // Consumes \end{...}
        self.next(); // \end
        let _ = self.read_raw_braced();
    }

    fn read_raw_braced(&mut self) -> String {
        self.skip_ws();
        if !matches!(self.peek(), Some(Token::LBrace)) {
            return String::new();
        }
        self.next(); // '{'
        let mut depth = 1usize;
        let mut out = String::new();
        while let Some(tok) = self.next() {
            match tok {
                Token::LBrace => {
                    depth += 1;
                    out.push('{');
                }
                Token::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    out.push('}');
                }
                Token::Char(c) => out.push(c),
                Token::Whitespace => out.push(' '),
                Token::Command(c) => {
                    out.push('\\');
                    out.push_str(&c);
                }
                Token::LBracket => out.push('['),
                Token::RBracket => out.push(']'),
                Token::Caret => out.push('^'),
                Token::Underscore => out.push('_'),
                Token::Amp => out.push('&'),
                Token::Newline => out.push_str("\\\\"),
            }
        }
        out
    }

    fn read_optional_bracket(&mut self) -> Option<String> {
        let save = self.pos;
        self.skip_ws();
        if !matches!(self.peek(), Some(Token::LBracket)) {
            self.pos = save;
            return None;
        }
        self.next(); // '['
        let mut depth = 1usize;
        let mut sub_tokens = Vec::new();
        while let Some(tok) = self.next() {
            match tok {
                Token::LBracket => {
                    depth += 1;
                    sub_tokens.push(tok);
                }
                Token::RBracket => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    sub_tokens.push(tok);
                }
                other => sub_tokens.push(other),
            }
        }
        let mut sub = MathParser {
            tokens: &sub_tokens,
            pos: 0,
        };
        Some(sub.parse_sequence(StopCondition::Eof))
    }

    fn parse_arg(&mut self) -> String {
        self.skip_ws();
        match self.peek() {
            Some(Token::LBrace) => {
                self.next();
                self.parse_sequence(StopCondition::RBrace)
            }
            Some(_) => {
                let mut out = String::new();
                self.parse_one(&mut out);
                out.trim().to_string()
            }
            None => String::new(),
        }
    }

    fn parse_sequence(&mut self, stop: StopCondition<'_>) -> String {
        let mut out = String::new();
        while let Some(tok) = self.peek() {
            match stop {
                StopCondition::RBrace if matches!(tok, Token::RBrace) => {
                    self.next();
                    break;
                }
                StopCondition::EndEnv(env) if self.at_end_env(env) => {
                    self.consume_end_env();
                    break;
                }
                StopCondition::RightDelim if matches!(tok, Token::Command(c) if c == "right") => {
                    break;
                }
                _ => {}
            }
            self.parse_one(&mut out);
        }
        out.trim().to_string()
    }

    fn parse_one(&mut self, out: &mut String) {
        let Some(tok) = self.next() else {
            return;
        };
        match tok {
            Token::Whitespace => {
                push_space(out);
            }
            Token::LBrace => {
                let inner = self.parse_sequence(StopCondition::RBrace);
                if !inner.is_empty() {
                    push_token(out, &inner);
                }
            }
            Token::RBrace => {}
            Token::LBracket => push_token(out, "["),
            Token::RBracket => push_token(out, "]"),
            Token::Amp => push_token(out, "&"),
            Token::Newline => push_token(out, "\\"),
            Token::Caret => {
                let arg = self.parse_arg();
                trim_trailing_space(out);
                out.push_str("^(");
                out.push_str(&arg);
                out.push(')');
            }
            Token::Underscore => {
                let arg = self.parse_arg();
                trim_trailing_space(out);
                out.push_str("_(");
                out.push_str(&arg);
                out.push(')');
            }
            Token::Char(c) => {
                if c.is_ascii_digit() {
                    // Keep multi-digit numbers / decimals together (e.g. 11, 3.14)
                    let mut num = String::new();
                    num.push(c);
                    while let Some(Token::Char(next_c)) = self.peek() {
                        if next_c.is_ascii_digit() || *next_c == '.' {
                            num.push(*next_c);
                            self.next();
                        } else {
                            break;
                        }
                    }
                    push_token(out, &num);
                } else if c.is_ascii_alphabetic() {
                    // Single letter in LaTeX math -> separate variable in Typst math
                    let mut s = [0u8; 4];
                    push_token(out, c.encode_utf8(&mut s));
                } else {
                    match c {
                        '/' => push_token(out, "\\/"),
                        '"' => push_token(out, "\\\""),
                        '$' => push_token(out, "\\$"),
                        '#' => push_token(out, "\\#"),
                        '~' => push_token(out, "space.nobreak"),
                        '+' | '-' | '=' | '<' | '>' | ',' | ';' | ':' | '(' | ')' | '|' | '!'
                        | '\'' | '*' | '.' | '?' => {
                            let mut s = [0u8; 4];
                            push_token(out, c.encode_utf8(&mut s));
                        }
                        other => {
                            out.push_str(&format!(" \"{other}\" "));
                        }
                    }
                }
            }
            Token::Command(cmd) => self.handle_command(&cmd, out),
        }
    }

    fn handle_command(&mut self, cmd: &str, out: &mut String) {
        match cmd {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let num = self.parse_arg();
                let den = self.parse_arg();
                push_token(out, &format!("frac({num}, {den})"));
            }
            "binom" | "dbinom" | "tbinom" => {
                let n = self.parse_arg();
                let k = self.parse_arg();
                push_token(out, &format!("binom({n}, {k})"));
            }
            "sqrt" => {
                let opt = self.read_optional_bracket();
                let body = self.parse_arg();
                match opt {
                    Some(n) => push_token(out, &format!("root({n}, {body})")),
                    None => push_token(out, &format!("sqrt({body})")),
                }
            }
            "mathbf" | "boldsymbol" | "bm" | "textbf" => {
                let body = self.parse_arg();
                push_token(out, &format!("bold({body})"));
            }
            "mathrm" | "operatorname" => {
                let raw = self.read_arg_plain_or_parsed();
                push_token(out, &format!("upright({raw})"));
            }
            "text" | "textrm" | "mbox" => {
                let raw = self.read_raw_braced();
                push_token(out, &typst_math_str(&raw));
            }
            "mathit" | "textit" => {
                let body = self.parse_arg();
                push_token(out, &format!("italic({body})"));
            }
            "mathbb" => {
                let body = self.parse_arg();
                push_token(out, &format!("bb({body})"));
            }
            "mathcal" => {
                let body = self.parse_arg();
                push_token(out, &format!("cal({body})"));
            }
            "mathfrak" => {
                let body = self.parse_arg();
                push_token(out, &format!("frak({body})"));
            }
            "mathsf" => {
                let body = self.parse_arg();
                push_token(out, &format!("sans({body})"));
            }
            "mathtt" => {
                let body = self.parse_arg();
                push_token(out, &format!("mono({body})"));
            }
            "hat" | "widehat" => {
                let body = self.parse_arg();
                push_token(out, &format!("hat({body})"));
            }
            "bar" | "overline" => {
                let body = self.parse_arg();
                push_token(out, &format!("overline({body})"));
            }
            "underline" => {
                let body = self.parse_arg();
                push_token(out, &format!("underline({body})"));
            }
            "vec" | "overrightarrow" => {
                let body = self.parse_arg();
                push_token(out, &format!("arrow({body})"));
            }
            "tilde" | "widetilde" => {
                let body = self.parse_arg();
                push_token(out, &format!("tilde({body})"));
            }
            "dot" => {
                let body = self.parse_arg();
                push_token(out, &format!("dot({body})"));
            }
            "ddot" => {
                let body = self.parse_arg();
                push_token(out, &format!("dot.double({body})"));
            }
            "overset" => {
                let top = self.parse_arg();
                let base = self.parse_arg();
                push_token(out, &format!("limits({base})^({top})"));
            }
            "underset" => {
                let bot = self.parse_arg();
                let base = self.parse_arg();
                push_token(out, &format!("limits({base})_({bot})"));
            }
            "left" => {
                let ldelim = self.read_delim();
                let inner = self.parse_sequence(StopCondition::RightDelim);
                let rdelim = if matches!(self.peek(), Some(Token::Command(c)) if c == "right") {
                    self.next();
                    self.read_delim()
                } else {
                    String::new()
                };
                if ldelim.is_empty() && rdelim.is_empty() {
                    push_token(out, &inner);
                } else {
                    let ld = if ldelim.is_empty() { "" } else { &ldelim };
                    let rd = if rdelim.is_empty() { "" } else { &rdelim };
                    push_token(out, &format!("lr({ld} {inner} {rd})"));
                }
            }
            "right" => {
                let _ = self.read_delim();
            }
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl"
            | "biggr" | "limits" | "nolimits" | "displaystyle" | "textstyle" | "scriptstyle" => {
                // Layout hints safely ignored or handled naturally by Typst
            }
            "begin" => {
                let env = self.read_raw_braced();
                let env_trimmed = env.trim();
                self.handle_environment(env_trimmed, out);
            }
            "end" => {
                let _ = self.read_raw_braced();
            }
            _ => {
                if let Some(mapped) = map_symbol(cmd) {
                    push_token(out, mapped);
                } else {
                    // Graceful fallback: never emit an undefined Typst math identifier
                    push_token(out, &typst_math_str(&format!("\\{cmd}")));
                }
            }
        }
    }

    fn read_arg_plain_or_parsed(&mut self) -> String {
        let save = self.pos;
        self.skip_ws();
        if matches!(self.peek(), Some(Token::LBrace)) {
            let raw = self.read_raw_braced();
            if raw
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c.is_whitespace() || c == '-')
            {
                return typst_math_str(&raw);
            }
            self.pos = save;
        }
        self.parse_arg()
    }

    fn read_delim(&mut self) -> String {
        self.skip_ws();
        match self.next() {
            Some(Token::Char('.')) => String::new(),
            Some(Token::Char(c)) => c.to_string(),
            Some(Token::LBracket) => "[".to_string(),
            Some(Token::RBracket) => "]".to_string(),
            Some(Token::Command(c)) => match c.as_str() {
                "{" => "{".to_string(),
                "}" => "}".to_string(),
                "|" | "Vert" => "||".to_string(),
                "vert" => "|".to_string(),
                "langle" => "chevron.l".to_string(),
                "rangle" => "chevron.r".to_string(),
                "lfloor" => "floor.l".to_string(),
                "rfloor" => "floor.r".to_string(),
                "lceil" => "ceil.l".to_string(),
                "rceil" => "ceil.r".to_string(),
                _ => String::new(),
            },
            _ => String::new(),
        }
    }

    fn handle_environment(&mut self, env: &str, out: &mut String) {
        let matrix_delim = match env {
            "pmatrix" | "pmatrix*" => Some("\"("),
            "bmatrix" | "bmatrix*" => Some("\"["),
            "Bmatrix" | "Bmatrix*" => Some("\"{"),
            "vmatrix" | "vmatrix*" => Some("\"|"),
            "Vmatrix" | "Vmatrix*" => Some("\"||"),
            "matrix" | "smallmatrix" => Some("#none"),
            _ => None,
        };

        if let Some(delim_spec) = matrix_delim {
            let rows = self.parse_grid_rows(env);
            let delim_arg = if delim_spec == "#none" {
                "delim: #none".to_string()
            } else {
                format!("delim: {delim_spec}\"")
            };
            let body = rows
                .into_iter()
                .map(|r| r.join(", "))
                .collect::<Vec<_>>()
                .join("; ");
            push_token(out, &format!("mat({delim_arg}, {body})"));
            return;
        }

        if env == "cases" || env == "dcases" {
            let rows = self.parse_grid_rows(env);
            let body = rows
                .into_iter()
                .map(|r| r.join(" & "))
                .collect::<Vec<_>>()
                .join(", ");
            push_token(out, &format!("cases({body})"));
            return;
        }

        if env == "array" {
            // Skip column spec {ccc}
            let _ = self.read_raw_braced();
            let rows = self.parse_grid_rows(env);
            let body = rows
                .into_iter()
                .map(|r| r.join(", "))
                .collect::<Vec<_>>()
                .join("; ");
            push_token(out, &format!("mat(delim: #none, {body})"));
            return;
        }

        // aligned / align / align* / gather / equation / split
        let inner = self.parse_sequence(StopCondition::EndEnv(env));
        push_token(out, &inner);
    }

    fn parse_grid_rows(&mut self, env: &str) -> Vec<Vec<String>> {
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut current_row: Vec<String> = Vec::new();
        let mut current_cell = String::new();

        while let Some(tok) = self.peek() {
            if self.at_end_env(env) {
                self.consume_end_env();
                break;
            }
            match tok {
                Token::Amp => {
                    self.next();
                    current_row.push(current_cell.trim().to_string());
                    current_cell.clear();
                }
                Token::Newline => {
                    self.next();
                    current_row.push(current_cell.trim().to_string());
                    current_cell.clear();
                    rows.push(std::mem::take(&mut current_row));
                }
                _ => self.parse_one(&mut current_cell),
            }
        }
        let trailing = current_cell.trim().to_string();
        if !trailing.is_empty() || !current_row.is_empty() {
            current_row.push(trailing);
            rows.push(current_row);
        }
        rows
    }
}

fn push_space(out: &mut String) {
    if !out.is_empty() && !out.ends_with(' ') && !out.ends_with('(') {
        out.push(' ');
    }
}

fn trim_trailing_space(out: &mut String) {
    while out.ends_with(' ') {
        out.pop();
    }
}

fn push_token(out: &mut String, tok: &str) {
    if tok.is_empty() {
        return;
    }
    if !out.is_empty() && !out.ends_with(' ') && !out.ends_with('(') {
        out.push(' ');
    }
    out.push_str(tok);
}

fn typst_math_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn map_symbol(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        // Spacing & escaped punctuation
        "," => "thin",
        ":" | ">" => "med",
        ";" => "thick",
        "!" => "#h(-0.16em)",
        " " => "space",
        "quad" => "quad",
        "qquad" => "wide",
        "{" => "brace.l",
        "}" => "brace.r",
        "|" | "Vert" => "||",
        "vert" => "|",
        "%" => "\"%\"",
        "$" => "\\$",
        "&" => "\\&",
        "#" => "\\#",
        "_" => "\\_",

        // Greek lowercase
        "alpha" => "alpha",
        "beta" => "beta",
        "gamma" => "gamma",
        "delta" => "delta",
        "epsilon" => "epsilon.alt",
        "varepsilon" => "epsilon",
        "zeta" => "zeta",
        "eta" => "eta",
        "theta" => "theta",
        "vartheta" => "theta.alt",
        "iota" => "iota",
        "kappa" => "kappa",
        "lambda" => "lambda",
        "mu" => "mu",
        "nu" => "nu",
        "xi" => "xi",
        "pi" => "pi",
        "varpi" => "pi.alt",
        "rho" => "rho",
        "varrho" => "rho.alt",
        "sigma" => "sigma",
        "varsigma" => "sigma.alt",
        "tau" => "tau",
        "upsilon" => "upsilon",
        "phi" => "phi.alt",
        "varphi" => "phi",
        "chi" => "chi",
        "psi" => "psi",
        "omega" => "omega",

        // Greek uppercase
        "Gamma" => "Gamma",
        "Delta" => "Delta",
        "Theta" => "Theta",
        "Lambda" => "Lambda",
        "Xi" => "Xi",
        "Pi" => "Pi",
        "Sigma" => "Sigma",
        "Upsilon" => "Upsilon",
        "Phi" => "Phi",
        "Psi" => "Psi",
        "Omega" => "Omega",

        // Big operators & functions
        "int" => "integral",
        "iint" => "integral.double",
        "iiint" => "integral.triple",
        "oint" => "integral.cont",
        "sum" => "sum",
        "prod" => "product",
        "coprod" => "product.co",
        "bigcup" => "union.big",
        "bigcap" => "sect.big",
        "bigoplus" => "plus.circle.big",
        "bigotimes" => "times.circle.big",
        "lim" => "lim",
        "limsup" => "limsup",
        "liminf" => "liminf",
        "sup" => "sup",
        "inf" => "inf",
        "min" => "min",
        "max" => "max",
        "arg" => "arg",
        "det" => "det",
        "dim" => "dim",
        "gcd" => "gcd",
        "ker" => "ker",
        "lg" => "lg",
        "ln" => "ln",
        "log" => "log",
        "exp" => "exp",
        "sin" => "sin",
        "cos" => "cos",
        "tan" => "tan",
        "cot" => "cot",
        "sec" => "sec",
        "csc" => "csc",
        "arcsin" => "arcsin",
        "arccos" => "arccos",
        "arctan" => "arctan",
        "sinh" => "sinh",
        "cosh" => "cosh",
        "tanh" => "tanh",
        "mod" | "bmod" => "mod",

        // Binary ops & relations
        "pm" => "plus.minus",
        "mp" => "minus.plus",
        "times" => "times",
        "div" => "div",
        "cdot" => "dot.op",
        "ast" => "ast.op",
        "star" => "star.op",
        "circ" => "circle.tiny",
        "bullet" => "bullet",
        "oplus" => "plus.circle",
        "otimes" => "times.circle",
        "leq" | "le" => "<=",
        "geq" | "ge" => ">=",
        "neq" | "ne" => "!=",
        "approx" => "approx",
        "equiv" => "equiv",
        "sim" => "tilde.op",
        "simeq" => "tilde.eq",
        "cong" => "tilde.equiv",
        "propto" => "prop",
        "ll" => "<<",
        "gg" => ">>",
        "in" => "in",
        "notin" => "in.not",
        "ni" => "in.rev",
        "subset" => "subset",
        "supset" => "supset",
        "subseteq" => "subset.eq",
        "supseteq" => "supset.eq",
        "cup" => "union",
        "cap" => "sect",
        "setminus" => "without",
        "emptyset" | "varnothing" => "emptyset",
        "forall" => "forall",
        "exists" => "exists",
        "nexists" => "exists.not",
        "neg" | "lnot" => "not",
        "land" | "wedge" => "and",
        "lor" | "vee" => "or",
        "top" => "top",
        "bot" | "perp" => "perp",
        "parallel" => "parallel",
        "vdash" => "tack.r",
        "models" => "models",

        // Arrows
        "to" | "rightarrow" => "->",
        "leftarrow" | "gets" => "<-",
        "leftrightarrow" => "<->",
        "Rightarrow" | "implies" => "=>",
        "Leftarrow" => "arrow.l.double",
        "Leftrightarrow" | "iff" => "<=>",
        "mapsto" => "|->",
        "uparrow" => "arrow.t",
        "downarrow" => "arrow.b",

        // Dots & misc symbols
        "infty" => "oo",
        "partial" => "diff",
        "nabla" => "nabla",
        "dots" | "ldots" => "dots.h",
        "cdots" => "dots.c",
        "vdots" => "dots.v",
        "ddots" => "dots.down",
        "prime" => "prime",
        "ell" => "ell",
        "hbar" => "planck.reduce",
        "Re" => "Re",
        "Im" => "Im",
        "aleph" => "aleph",
        "angle" => "angle",
        "triangle" => "triangle.t",
        "langle" => "chevron.l",
        "rangle" => "chevron.r",
        "lfloor" => "floor.l",
        "rfloor" => "floor.r",
        "lceil" => "ceil.l",
        "rceil" => "ceil.r",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_quadratic_formula_and_euler() {
        let q = latex_to_typst(r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}");
        assert_eq!(q, "x = frac(- b plus.minus sqrt(b^(2) - 4 a c), 2 a)");

        let e = latex_to_typst(r"e^{i\pi} + 1 = 0");
        assert_eq!(e, "e^(i pi) + 1 = 0");
    }

    #[test]
    fn translates_gaussian_integral_and_pmatrix() {
        let g = latex_to_typst(r"\int_{-\infty}^{\infty} e^{-x^2} \, dx = \sqrt{\pi}");
        assert_eq!(g, "integral_(- oo)^(oo) e^(- x^(2)) thin d x = sqrt(pi)");

        let m = latex_to_typst(
            r"\mathbf{A} = \begin{pmatrix} a_{11} & a_{12} \\ a_{21} & a_{22} \end{pmatrix}",
        );
        assert_eq!(
            m,
            r#"bold(A) = mat(delim: "(", a_(11), a_(12); a_(21), a_(22))"#
        );
    }

    #[test]
    fn distinguishes_currency_from_math() {
        assert!(looks_like_currency("100 and "));
        assert!(looks_like_currency(" 100 "));
        assert!(!looks_like_currency("x^2 + 1"));
        assert!(!looks_like_currency(r"e^{i\pi} + 1 = 0"));
        assert!(!looks_like_currency("x"));
    }

    #[test]
    fn degrades_unknown_macros_safely() {
        let out = latex_to_typst(r"\totallyUnknownMacro + x");
        assert_eq!(out, r#""\\totallyUnknownMacro" + x"#);
    }
}
