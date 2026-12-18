use crate::bytecode::Binary;
use crate::lexer::{self, Kind, Pos, Token};

pub struct Expr(pub Pos, pub Value);

pub enum Value {
    Number(f64),
    Text(String),
    Bool(bool),
    Null,
    Name(String),
    List(Vec<Expr>),
    Call(String, Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    Unary(bool, Box<Expr>),
    Binary(Binary, Box<Expr>, Box<Expr>),
}

pub type Block = Vec<Stmt>;
pub struct Stmt(pub Pos, pub Action);

pub enum Action {
    Using(String),
    Function(String, Vec<String>, Block),
    Define(String, bool, Expr),
    Assign(Expr, Option<Binary>, Expr),
    Eval(Expr),
    If(Expr, Block, Block),
    While(Expr, Block),
    For(Box<Stmt>, Expr, Box<Stmt>, Block),
    Each(String, Expr, Block),
    Return(Option<Expr>),
    Break,
    Continue,
}

type Parsed<T> = Result<T, String>;

pub fn parse(source: &str) -> Parsed<Block> {
    let mut p = Parser {
        tokens: lexer::scan(source)?,
        i: 0,
    };
    let body = p.statements()?;
    if p.at("}") {
        return Err(p.current().pos.error("лишняя «}»"));
    }
    Ok(body)
}

struct Parser {
    tokens: Vec<Token>,
    i: usize,
}

impl Parser {
    fn current(&self) -> &Token {
        &self.tokens[self.i]
    }

    fn at(&self, symbol: &str) -> bool {
        self.current().symbol() == symbol
    }

    fn eat(&mut self, symbol: &str) -> bool {
        if self.at(symbol) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, symbol: &str) -> Parsed<()> {
        if self.eat(symbol) {
            Ok(())
        } else {
            Err(self.current().pos.error(format!("ожидалось «{symbol}»")))
        }
    }

    fn name(&mut self) -> Parsed<String> {
        let t = self.current();
        if t.kind != Kind::Word
            || matches!(
                t.symbol(),
                "using"
                    | "fn"
                    | "var"
                    | "let"
                    | "const"
                    | "true"
                    | "false"
                    | "null"
                    | "for"
                    | "in"
                    | "while"
                    | "if"
                    | "else"
                    | "return"
                    | "break"
                    | "continue"
            )
        {
            return Err(t.pos.error("ожидалось имя"));
        }
        let name = t.text.clone();
        self.i += 1;
        Ok(name)
    }

    fn end(&self) -> bool {
        self.current().kind == Kind::End
            || self.at("}")
            || self.at(";")
            || self.current().pos.line > self.tokens[self.i - 1].pos.line
    }

    fn statements(&mut self) -> Parsed<Block> {
        let mut block = vec![];
        while self.current().kind != Kind::End && !self.at("}") {
            if !self.eat(";") {
                block.push(self.statement()?);
            }
        }
        Ok(block)
    }

    fn block(&mut self) -> Parsed<Block> {
        self.expect("{")?;
        let body = self.statements()?;
        self.expect("}")?;
        Ok(body)
    }

    fn statement(&mut self) -> Parsed<Stmt> {
        let pos = self.current().pos;
        let action = if self.eat("fn") {
            let name = self.name()?;
            self.expect("(")?;
            let mut params = vec![];
            if !self.eat(")") {
                loop {
                    params.push(self.name()?);
                    if self.eat(")") {
                        break;
                    }
                    self.expect(",")?;
                }
            }
            Action::Function(name, params, self.block()?)
        } else if self.eat("if") {
            let condition = self.expr(0)?;
            let yes = self.block()?;
            let no = if !self.eat("else") {
                vec![]
            } else if self.at("if") {
                vec![self.statement()?]
            } else {
                self.block()?
            };
            Action::If(condition, yes, no)
        } else if self.eat("while") {
            Action::While(self.expr(0)?, self.block()?)
        } else if self.eat("for") {
            let parens = self.eat("(");
            let offset = usize::from(self.at("var") || self.at("let"));
            if self
                .tokens
                .get(self.i + offset + 1)
                .is_some_and(|t| t.symbol() == "in")
            {
                self.i += offset;
                let name = self.name()?;
                self.expect("in")?;
                let list = self.expr(0)?;
                if parens {
                    self.expect(")")?;
                }
                Action::Each(name, list, self.block()?)
            } else if parens {
                let init = self.simple()?;
                self.expect(";")?;
                let cond = self.expr(0)?;
                self.expect(";")?;
                let step = self.simple()?;
                self.expect(")")?;
                Action::For(Box::new(init), cond, Box::new(step), self.block()?)
            } else {
                return Err(pos.error("ожидалось for имя in выражение или for (...)"));
            }
        } else {
            let stmt = if self.eat("using") {
                let mut module = self.name()?;
                while self.eat(".") {
                    module.push('.');
                    module.push_str(&self.name()?);
                }
                Stmt(pos, Action::Using(module))
            } else if self.eat("return") {
                Stmt(
                    pos,
                    Action::Return(if self.end() {
                        None
                    } else {
                        Some(self.expr(0)?)
                    }),
                )
            } else if self.eat("break") {
                Stmt(pos, Action::Break)
            } else if self.eat("continue") {
                Stmt(pos, Action::Continue)
            } else {
                self.simple()?
            };
            if !self.end() {
                return Err(self.current().pos.error("ожидались «;» или перенос строки"));
            }
            self.eat(";");
            return Ok(stmt);
        };
        Ok(Stmt(pos, action))
    }

    fn simple(&mut self) -> Parsed<Stmt> {
        let pos = self.current().pos;
        let immutable = self.eat("const");
        if immutable || self.eat("var") || self.eat("let") {
            let name = self.name()?;
            self.expect("=")?;
            return Ok(Stmt(pos, Action::Define(name, immutable, self.expr(0)?)));
        }
        let target = self.expr(0)?;
        let op = self.current().symbol();
        let binary = match op {
            "=" => None,
            "+=" | "++" => Some(Binary::Add),
            "-=" | "--" => Some(Binary::Sub),
            "*=" => Some(Binary::Mul),
            "/=" => Some(Binary::Div),
            "%=" => Some(Binary::Rem),
            _ => return Ok(Stmt(pos, Action::Eval(target))),
        };
        let increment = matches!(op, "++" | "--");
        self.i += 1;
        let rhs = if increment {
            Expr(pos, Value::Number(1.0))
        } else {
            self.expr(0)?
        };
        Ok(Stmt(pos, Action::Assign(target, binary, rhs)))
    }

    fn args(&mut self, end: &str) -> Parsed<Vec<Expr>> {
        let mut args = vec![];
        while !self.eat(end) {
            args.push(self.expr(0)?);
            if self.eat(end) {
                break;
            }
            self.expect(",")?;
        }
        Ok(args)
    }

    fn expr(&mut self, min: u8) -> Parsed<Expr> {
        let t = self.current().clone();
        let pos = t.pos;
        let mut left = if self.eat("(") {
            let inner = self.expr(0)?;
            self.expect(")")?;
            inner
        } else if self.eat("[") {
            Expr(pos, Value::List(self.args("]")?))
        } else if self.eat("-") || self.eat("!") {
            Expr(
                pos,
                Value::Unary(t.symbol() == "!", Box::new(self.expr(7)?)),
            )
        } else if self.eat("true") || self.eat("false") {
            Expr(pos, Value::Bool(t.symbol() == "true"))
        } else if self.eat("null") {
            Expr(pos, Value::Null)
        } else if t.kind == Kind::Word {
            Expr(pos, Value::Name(self.name()?))
        } else {
            self.i += 1;
            match t.kind {
                Kind::Number => {
                    let n = t
                        .text
                        .parse::<f64>()
                        .map_err(|_| pos.error("некорректное число"))?;
                    if !n.is_finite() {
                        return Err(pos.error("слишком большое число"));
                    }
                    Expr(pos, Value::Number(n))
                }
                Kind::String => Expr(pos, Value::Text(t.text)),
                _ => return Err(pos.error("ожидалось выражение")),
            }
        };
        loop {
            let pos = self.current().pos;
            if self.eat("[") {
                let index = self.expr(0)?;
                self.expect("]")?;
                left = Expr(pos, Value::Index(Box::new(left), Box::new(index)));
            } else if self.eat(".") {
                let field = self.name()?;
                if field == "Length" {
                    left = Expr(pos, Value::Call("len".into(), vec![left]));
                } else if let Value::Name(name) = left.1 {
                    left = Expr(pos, Value::Name(format!("{name}.{field}")));
                } else {
                    return Err(pos.error("неизвестное свойство"));
                }
            } else if self.eat("(") {
                let Value::Name(name) = left.1 else {
                    return Err(pos.error("ожидалось имя функции"));
                };
                left = Expr(left.0, Value::Call(name, self.args(")")?));
            } else {
                use Binary::*;
                let (prec, op) = match self.current().symbol() {
                    "||" => (1, Or),
                    "&&" => (2, And),
                    "==" => (3, Eq),
                    "!=" => (3, Ne),
                    "<" => (4, Lt),
                    "<=" => (4, Le),
                    ">" => (4, Gt),
                    ">=" => (4, Ge),
                    "+" => (5, Add),
                    "-" => (5, Sub),
                    "*" => (6, Mul),
                    "/" => (6, Div),
                    "%" => (6, Rem),
                    _ => break,
                };
                if prec < min {
                    break;
                }
                self.i += 1;
                left = Expr(
                    pos,
                    Value::Binary(op, Box::new(left), Box::new(self.expr(prec + 1)?)),
                );
            }
        }
        Ok(left)
    }
}
