use crate::bytecode::*;
use crate::lexer::Pos;
use crate::parser::{self, Action, Block, Expr, Stmt, Value};
use std::collections::{HashMap, HashSet};

type Result<T> = std::result::Result<T, String>;

pub fn builtin(name: &str) -> Option<(Builtin, usize, usize, &'static str)> {
    use Builtin::*;
    Some(match name {
        "print" => (Print, 0, usize::MAX, ""),
        "input" => (Input, 0, 1, ""),
        "len" => (Len, 1, 1, ""),
        "range" => (Range, 1, 3, ""),
        "push" => (Push, 2, 2, ""),
        "pop" => (Pop, 1, 1, ""),
        "str" => (String, 1, 1, ""),
        "number" => (Number, 1, 1, ""),
        "int" => (Int, 1, 1, ""),
        "args" => (Args, 0, 0, ""),
        "Console.WriteLine" => (Print, 0, usize::MAX, "System"),
        "Console.Write" => (Write, 1, usize::MAX, "System"),
        "Console.ReadLine" => (Input, 0, 0, "System"),
        "Math.Abs" => (Abs, 1, 1, "System"),
        "Math.Sqrt" => (Sqrt, 1, 1, "System"),
        "Math.Pow" => (Pow, 2, 2, "System"),
        "Math.Min" => (Min, 2, 2, "System"),
        "Math.Max" => (Max, 2, 2, "System"),
        "Math.Round" => (Round, 1, 1, "System"),
        "Math.Floor" => (Floor, 1, 1, "System"),
        "Math.Ceiling" => (Ceil, 1, 1, "System"),
        "File.ReadAllText" => (ReadText, 1, 1, "System.IO"),
        "File.WriteAllText" => (WriteText, 2, 2, "System.IO"),
        "File.Exists" => (Exists, 1, 1, "System.IO"),
        _ => return None,
    })
}

#[derive(Default)]
struct Loop {
    breaks: Vec<usize>,
    continues: Vec<usize>,
}

type Scope = HashMap<String, (Slot, bool)>;

#[derive(Default)]
struct Compiler {
    imports: HashSet<String>,
    signatures: HashMap<String, (usize, usize)>,
    globals: Scope,
    scopes: Vec<Scope>,
    slots: usize,
    code: Vec<(Pos, Op)>,
    loops: Vec<Loop>,
    in_function: bool,
}

pub fn compile(file: String, source: &str) -> Result<Program> {
    let body = parser::parse(source)?;
    let mut c = Compiler::default();
    // Collect signatures first so recursive and forward calls use stable indices.
    for Stmt(pos, action) in &body {
        match action {
            Action::Using(module) => {
                if !matches!(module.as_str(), "System" | "System.IO") {
                    return Err(pos.error(format!("неизвестный модуль «{module}»")));
                }
                c.imports.insert(module.clone());
            }
            Action::Function(name, params, _) => {
                let id = c.signatures.len() + 1;
                if builtin(name).is_some()
                    || c.signatures
                        .insert(name.clone(), (id, params.len()))
                        .is_some()
                {
                    return Err(pos.error(format!("функция «{name}» уже определена")));
                }
            }
            _ => {}
        }
    }
    for stmt in &body {
        if !matches!(stmt.1, Action::Using(_) | Action::Function(..)) {
            c.statement(stmt)?;
        }
    }
    let mut functions = vec![c.finish("<main>", Pos { line: 1, column: 1 })];
    c.in_function = true;
    for Stmt(pos, action) in &body {
        if let Action::Function(name, params, block) = action {
            c.scopes.push(Scope::new());
            for param in params {
                c.define(*pos, param, false)?;
            }
            for stmt in block {
                c.statement(stmt)?;
            }
            c.scopes.pop();
            functions.push(c.finish(name, *pos));
        }
    }
    Ok(Program {
        file,
        globals: c.globals.len(),
        functions,
    })
}

impl Compiler {
    fn finish(&mut self, name: &str, pos: Pos) -> Function {
        self.emit(pos, Op::Null);
        self.emit(pos, Op::Return);
        Function {
            name: name.into(),
            slots: std::mem::take(&mut self.slots),
            code: std::mem::take(&mut self.code),
        }
    }

    fn reserve(&mut self) -> Slot {
        self.slots += 1;
        Slot::Local(self.slots - 1)
    }

    fn define(&mut self, pos: Pos, name: &str, immutable: bool) -> Result<Slot> {
        let slot = if self.scopes.is_empty() {
            Slot::Global(self.globals.len())
        } else {
            self.reserve()
        };
        let scope = self.scopes.last_mut().unwrap_or(&mut self.globals);
        if scope.insert(name.into(), (slot, immutable)).is_some() {
            return Err(pos.error(format!("«{name}» уже объявлено в этом блоке")));
        }
        Ok(slot)
    }

    fn resolve(&self, pos: Pos, name: &str) -> Result<(Slot, bool)> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.get(name))
            .or_else(|| self.globals.get(name))
            .copied()
            .ok_or_else(|| pos.error(format!("неизвестная переменная «{name}»")))
    }

    fn emit(&mut self, pos: Pos, op: Op) -> usize {
        let address = self.code.len();
        self.code.push((pos, op));
        address
    }

    fn patch(&mut self, at: usize, target: usize) {
        match &mut self.code[at].1 {
            Op::Jump(addr) | Op::JumpFalse(addr) | Op::JumpKeep(_, addr) => *addr = target,
            _ => unreachable!(),
        }
    }

    fn block(&mut self, body: &Block) -> Result<()> {
        self.scopes.push(Scope::new());
        for stmt in body {
            self.statement(stmt)?;
        }
        self.scopes.pop();
        Ok(())
    }

    fn end_loop(&mut self, pos: Pos, start: usize, exit: usize, step: usize) {
        self.emit(pos, Op::Jump(start));
        let jumps = self.loops.pop().unwrap();
        for addr in jumps.breaks.into_iter().chain([exit]) {
            self.patch(addr, self.code.len());
        }
        for addr in jumps.continues {
            self.patch(addr, step);
        }
    }

    fn statement(&mut self, Stmt(pos, action): &Stmt) -> Result<()> {
        let pos = *pos;
        match action {
            Action::Using(_) | Action::Function(..) => {
                return Err(pos.error("using и fn разрешены только на верхнем уровне"));
            }
            Action::Define(name, immutable, expr) => {
                self.expr(expr)?;
                let slot = self.define(pos, name, *immutable)?;
                self.emit(pos, Op::Store(slot));
            }
            Action::Assign(target, op, rhs) => match &target.1 {
                Value::Name(name) => {
                    let (slot, immutable) = self.resolve(pos, name)?;
                    if immutable {
                        return Err(pos.error(format!("нельзя изменить const «{name}»")));
                    }
                    if let Some(op) = op {
                        self.emit(pos, Op::Load(slot));
                        self.expr(rhs)?;
                        self.emit(pos, Op::Binary(*op));
                    } else {
                        self.expr(rhs)?;
                    }
                    self.emit(pos, Op::Store(slot));
                }
                Value::Index(list, index) if op.is_none() => {
                    self.expr(list)?;
                    self.expr(index)?;
                    self.expr(rhs)?;
                    self.emit(pos, Op::SetIndex);
                }
                _ => return Err(pos.error("ожидалась переменная или список[индекс] = значение")),
            },
            Action::Eval(expr) => {
                self.expr(expr)?;
                self.emit(pos, Op::Drop);
            }
            Action::If(cond, yes, no) => {
                self.expr(cond)?;
                let skip = self.emit(pos, Op::JumpFalse(0));
                self.block(yes)?;
                let end = self.emit(pos, Op::Jump(0));
                self.patch(skip, self.code.len());
                self.block(no)?;
                self.patch(end, self.code.len());
            }
            Action::While(cond, body) | Action::For(_, cond, _, body) => {
                self.scopes.push(Scope::new());
                if let Action::For(init, ..) = action {
                    self.statement(init)?;
                }
                let start = self.code.len();
                self.expr(cond)?;
                let exit = self.emit(pos, Op::JumpFalse(0));
                self.loops.push(Loop::default());
                self.block(body)?;
                let step = self.code.len();
                if let Action::For(_, _, increment, _) = action {
                    self.statement(increment)?;
                }
                self.end_loop(pos, start, exit, step);
                self.scopes.pop();
            }
            Action::Each(name, items, body) => {
                self.scopes.push(Scope::new());
                let list = self.reserve();
                let index = self.reserve();
                self.expr(items)?;
                self.emit(pos, Op::Store(list));
                self.emit(pos, Op::Number(0.0));
                self.emit(pos, Op::Store(index));
                let item = self.define(pos, name, false)?;
                let start = self.code.len();
                self.emit(pos, Op::Load(index));
                self.emit(pos, Op::Load(list));
                self.emit(pos, Op::Native(Builtin::Len, 1));
                self.emit(pos, Op::Binary(Binary::Lt));
                let exit = self.emit(pos, Op::JumpFalse(0));
                self.emit(pos, Op::Load(list));
                self.emit(pos, Op::Load(index));
                self.emit(pos, Op::Index);
                self.emit(pos, Op::Store(item));
                self.loops.push(Loop::default());
                self.block(body)?;
                let step = self.code.len();
                self.emit(pos, Op::Load(index));
                self.emit(pos, Op::Number(1.0));
                self.emit(pos, Op::Binary(Binary::Add));
                self.emit(pos, Op::Store(index));
                self.end_loop(pos, start, exit, step);
                self.scopes.pop();
            }
            Action::Return(value) => {
                if !self.in_function {
                    return Err(pos.error("return вне функции"));
                }
                if let Some(expr) = value {
                    self.expr(expr)?;
                } else {
                    self.emit(pos, Op::Null);
                }
                self.emit(pos, Op::Return);
            }
            Action::Continue | Action::Break => {
                let addr = self.emit(pos, Op::Jump(0));
                let jumps = self
                    .loops
                    .last_mut()
                    .ok_or_else(|| pos.error("break или continue вне цикла"))?;
                if matches!(action, Action::Continue) {
                    jumps.continues.push(addr);
                } else {
                    jumps.breaks.push(addr);
                }
            }
        }
        Ok(())
    }

    fn expr(&mut self, Expr(pos, value): &Expr) -> Result<()> {
        let pos = *pos;
        let op = match value {
            Value::Null => Op::Null,
            Value::Bool(v) => Op::Bool(*v),
            Value::Number(n) => Op::Number(*n),
            Value::Text(s) => Op::Text(s.clone()),
            Value::Name(name) => Op::Load(self.resolve(pos, name)?.0),
            Value::List(items) => {
                for item in items {
                    self.expr(item)?;
                }
                Op::List(items.len())
            }
            Value::Index(list, index) => {
                self.expr(list)?;
                self.expr(index)?;
                Op::Index
            }
            Value::Unary(not, expr) => {
                self.expr(expr)?;
                if *not { Op::Not } else { Op::Neg }
            }
            Value::Binary(op, lhs, rhs) => {
                self.expr(lhs)?;
                if matches!(op, Binary::And | Binary::Or) {
                    let skip = self.emit(pos, Op::JumpKeep(matches!(op, Binary::Or), 0));
                    self.expr(rhs)?;
                    self.emit(pos, Op::CheckBool);
                    self.patch(skip, self.code.len());
                    return Ok(());
                }
                self.expr(rhs)?;
                Op::Binary(*op)
            }
            Value::Call(name, args) => {
                for arg in args {
                    self.expr(arg)?;
                }
                let n = args.len();
                if let Some((id, count)) = self.signatures.get(name) {
                    if n != *count {
                        return Err(pos.error(format!(
                            "{name}: ожидалось аргументов: {count}, получено: {n}"
                        )));
                    }
                    Op::Call(*id, n)
                } else if let Some((func, min, max, module)) = builtin(name) {
                    if !module.is_empty() && !self.imports.contains(module) {
                        return Err(pos.error(format!("для {name} добавьте «using {module};»")));
                    }
                    if !(min..=max).contains(&n) {
                        return Err(pos.error(format!("{name}: неверное число аргументов ({n})")));
                    }
                    Op::Native(func, n)
                } else {
                    return Err(pos.error(format!("неизвестная функция «{name}»")));
                }
            }
        };
        self.emit(pos, op);
        Ok(())
    }
}
