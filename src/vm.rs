use crate::bytecode::*;
use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;

type Result<T> = std::result::Result<T, String>;
type List = Rc<RefCell<Vec<Value>>>;

#[derive(Clone)]
enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Text(Rc<str>),
    List(List),
}

impl Value {
    fn list(items: Vec<Self>) -> Self {
        Self::List(Rc::new(RefCell::new(items)))
    }

    fn number(&self) -> Result<f64> {
        match self {
            Self::Num(n) => Ok(*n),
            _ => Err("ожидалось число".into()),
        }
    }

    fn boolean(&self) -> Result<bool> {
        match self {
            Self::Bool(b) => Ok(*b),
            _ => Err("ожидалось true или false".into()),
        }
    }

    fn text(&self) -> Result<&str> {
        match self {
            Self::Text(s) => Ok(s),
            _ => Err("ожидалась строка".into()),
        }
    }

    fn items(&self) -> Result<&List> {
        match self {
            Self::List(list) => Ok(list),
            _ => Err("ожидался список".into()),
        }
    }

    fn integer(&self) -> Result<i64> {
        let n = self.number()?;
        if n.fract() != 0.0 || n.abs() >= (1u64 << 53) as f64 {
            return Err("ожидалось целое число в пределах ±(2^53 − 1)".into());
        }
        Ok(n as i64)
    }

    fn index(&self) -> Result<usize> {
        usize::try_from(self.integer()?).map_err(|_| "индекс должен быть неотрицательным".into())
    }

    // Keep list references acyclic, including indirect assignments like a[0] = [a].
    fn check_insert(&self, destination: &List) -> Result<()> {
        if let Self::List(root) = self {
            let mut work = vec![root.clone()];
            let mut seen = std::collections::HashSet::new();
            while let Some(node) = work.pop() {
                if Rc::ptr_eq(&node, destination) {
                    return Err("список не может содержать сам себя".into());
                }
                if seen.insert(Rc::as_ptr(&node)) {
                    for child in node.borrow().iter() {
                        if let Self::List(list) = child {
                            work.push(list.clone());
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Null => write!(f, "null"),
            Self::Bool(b) => write!(f, "{b}"),
            Self::Num(n) => write!(f, "{n}"),
            Self::Text(s) => write!(f, "{s}"),
            Self::List(list) => {
                write!(f, "[")?;
                for (i, v) in list.borrow().iter().enumerate() {
                    if i != 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{v}")?;
                }
                write!(f, "]")
            }
        }
    }
}

fn finite(n: f64) -> Result<Value> {
    if n.is_finite() {
        Ok(Value::Num(n))
    } else {
        Err("результат вне диапазона чисел".into())
    }
}

fn binary(op: Binary, a: Value, b: Value) -> Result<Value> {
    use Binary::*;
    use Value::*;
    if matches!(op, Eq | Ne) {
        let equal = match (&a, &b) {
            (Null, Null) => true,
            (Bool(x), Bool(y)) => x == y,
            (Num(x), Num(y)) => x == y,
            (Text(x), Text(y)) => x == y,
            (List(x), List(y)) => Rc::ptr_eq(x, y),
            _ => false,
        };
        return Ok(Bool(equal == matches!(op, Eq)));
    }
    if matches!(op, Add) && (matches!(a, Text(_)) || matches!(b, Text(_))) {
        return Ok(Text(format!("{a}{b}").into()));
    }
    let (a, b) = (a.number()?, b.number()?);
    match op {
        Add => finite(a + b),
        Sub => finite(a - b),
        Mul => finite(a * b),
        Div | Rem if b == 0.0 => Err("деление на ноль".into()),
        Div => finite(a / b),
        Rem => finite(a % b),
        Lt => Ok(Bool(a < b)),
        Le => Ok(Bool(a <= b)),
        Gt => Ok(Bool(a > b)),
        Ge => Ok(Bool(a >= b)),
        _ => unreachable!(),
    }
}

fn range(args: &[Value]) -> Result<Value> {
    let (mut current, end, step) = match args {
        [end] => (0, end.integer()?, 1),
        [start, end] => (start.integer()?, end.integer()?, 1),
        [start, end, step] => (start.integer()?, end.integer()?, step.integer()?),
        _ => unreachable!(),
    };
    if step == 0 {
        return Err("шаг range не может быть нулём".into());
    }
    let mut items = Vec::new();
    while if step > 0 {
        current < end
    } else {
        current > end
    } {
        if items.len() >= 1_000_000 {
            return Err("range: максимум 1 000 000 элементов".into());
        }
        items.push(Value::Num(current as f64));
        current += step;
    }
    Ok(Value::list(items))
}

fn native(func: Builtin, args: &[Value], argv: &[String]) -> Result<Value> {
    use Builtin::*;
    use Value::*;
    let io_err = |err: io::Error| err.to_string();
    match func {
        Print | Write | Input => {
            let mut out = io::stdout().lock();
            for (i, value) in args.iter().enumerate() {
                if i != 0 {
                    write!(out, " ").map_err(io_err)?;
                }
                write!(out, "{value}").map_err(io_err)?;
            }
            if matches!(func, Print) {
                writeln!(out).map_err(io_err)?;
            }
            out.flush().map_err(io_err)?;
            if matches!(func, Input) {
                let mut line = std::string::String::new();
                if io::stdin().read_line(&mut line).map_err(io_err)? == 0 {
                    return Ok(Null);
                }
                return Ok(Text(line.trim_end_matches(['\n', '\r']).into()));
            }
            Ok(Null)
        }
        Args => Ok(Value::list(
            argv.iter().map(|s| Text(s.as_str().into())).collect(),
        )),
        String => Ok(Text(args[0].to_string().into())),
        Int | Number => {
            let n = match &args[0] {
                Text(s) => s
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| format!("«{s}» не является числом"))?,
                v => v.number()?,
            };
            finite(if matches!(func, Int) { n.trunc() } else { n })
        }
        Len => match &args[0] {
            Text(s) => Ok(Num(s.chars().count() as f64)),
            List(list) => Ok(Num(list.borrow().len() as f64)),
            _ => Err("len: ожидалась строка или список".into()),
        },
        Range => range(args),
        Push => {
            let list = args[0].items()?;
            args[1].check_insert(list)?;
            list.borrow_mut().push(args[1].clone());
            Ok(Null)
        }
        Pop => args[0]
            .items()?
            .borrow_mut()
            .pop()
            .ok_or_else(|| "pop: пустой список".into()),
        Abs => finite(args[0].number()?.abs()),
        Sqrt => finite(args[0].number()?.sqrt()),
        Pow => finite(args[0].number()?.powf(args[1].number()?)),
        Min => finite(args[0].number()?.min(args[1].number()?)),
        Max => finite(args[0].number()?.max(args[1].number()?)),
        Round => finite(args[0].number()?.round()),
        Floor => finite(args[0].number()?.floor()),
        Ceil => finite(args[0].number()?.ceil()),
        ReadText => Ok(Text(
            std::fs::read_to_string(args[0].text()?)
                .map_err(io_err)?
                .into(),
        )),
        WriteText => {
            std::fs::write(args[0].text()?, args[1].text()?).map_err(io_err)?;
            Ok(Null)
        }
        Exists => Ok(Bool(std::path::Path::new(args[0].text()?).is_file())),
    }
}

struct Frame {
    id: usize,
    pc: usize,
    locals: Vec<Option<Value>>,
}

impl Frame {
    fn new(id: usize, function: &Function, args: Vec<Value>) -> Self {
        let mut locals: Vec<_> = args.into_iter().map(Some).collect();
        locals.resize(function.slots, None);
        Self { id, pc: 0, locals }
    }

    fn slot<'a>(
        &'a mut self,
        globals: &'a mut [Option<Value>],
        slot: Slot,
    ) -> &'a mut Option<Value> {
        match slot {
            Slot::Global(i) => &mut globals[i],
            Slot::Local(i) => &mut self.locals[i],
        }
    }
}

struct Machine<'a> {
    program: &'a Program,
    args: &'a [String],
    globals: Vec<Option<Value>>,
    frames: Vec<Frame>,
    stack: Vec<Value>,
}

pub fn run(program: &Program, args: &[String]) -> Result<()> {
    let mut vm = Machine {
        program,
        args,
        globals: vec![None; program.globals],
        frames: vec![Frame::new(0, &program.functions[0], vec![])],
        stack: vec![],
    };
    while let Some(frame) = vm.frames.last_mut() {
        let function = &program.functions[frame.id];
        let (pos, op) = &function.code[frame.pc];
        frame.pc += 1;
        if let Err(message) = vm.step(op) {
            return Err(format!(
                "{}:{} (в {})",
                program.file,
                pos.error(message),
                function.name
            ));
        }
    }
    Ok(())
}

impl Machine<'_> {
    fn step(&mut self, op: &Op) -> Result<()> {
        let frame = self.frames.last_mut().unwrap();
        let stack = &mut self.stack;
        match op {
            Op::Null => stack.push(Value::Null),
            Op::Bool(b) => stack.push(Value::Bool(*b)),
            Op::Number(n) => stack.push(Value::Num(*n)),
            Op::Text(s) => stack.push(Value::Text(s.as_str().into())),
            Op::Load(slot) => {
                let v = frame
                    .slot(&mut self.globals, *slot)
                    .clone()
                    .ok_or("переменная ещё не инициализирована")?;
                stack.push(v);
            }
            Op::Store(slot) => *frame.slot(&mut self.globals, *slot) = stack.pop(),
            Op::List(n) => {
                let items = stack.split_off(stack.len() - n);
                stack.push(Value::list(items));
            }
            Op::Index => {
                let i = stack.pop().unwrap().index()?;
                let value = match stack.pop().unwrap() {
                    Value::Text(s) => s.chars().nth(i).map(|c| Value::Text(c.to_string().into())),
                    Value::List(items) => items.borrow().get(i).cloned(),
                    _ => return Err("индекс доступен только у строки или списка".into()),
                };
                stack.push(value.ok_or_else(|| format!("индекс {i} вне границ"))?);
            }
            Op::SetIndex => {
                let value = stack.pop().unwrap();
                let i = stack.pop().unwrap().index()?;
                let target = stack.pop().unwrap();
                let list = target.items()?;
                value.check_insert(list)?;
                *list
                    .borrow_mut()
                    .get_mut(i)
                    .ok_or_else(|| format!("индекс {i} вне границ"))? = value;
            }
            Op::Drop => {
                stack.pop();
            }
            Op::Neg => {
                let n = stack.pop().unwrap().number()?;
                stack.push(Value::Num(-n));
            }
            Op::Not => {
                let b = stack.pop().unwrap().boolean()?;
                stack.push(Value::Bool(!b));
            }
            Op::CheckBool => {
                stack.last().unwrap().boolean()?;
            }
            Op::Binary(op) => {
                let b = stack.pop().unwrap();
                let a = stack.pop().unwrap();
                stack.push(binary(*op, a, b)?);
            }
            Op::Jump(addr) => frame.pc = *addr,
            Op::JumpFalse(addr) => {
                if !stack.pop().unwrap().boolean()? {
                    frame.pc = *addr;
                }
            }
            Op::JumpKeep(b, addr) => {
                if stack.last().unwrap().boolean()? == *b {
                    frame.pc = *addr;
                } else {
                    stack.pop();
                }
            }
            Op::Native(func, n) => {
                let start = stack.len() - n;
                let result = native(*func, &stack[start..], self.args)?;
                stack.truncate(start);
                stack.push(result);
            }
            Op::Call(id, n) => {
                if self.frames.len() >= 1024 {
                    return Err("превышена глубина вызовов (1024)".into());
                }
                let args = stack.split_off(stack.len() - n);
                self.frames
                    .push(Frame::new(*id, &self.program.functions[*id], args));
            }
            Op::Return => {
                // The function's return value is already on top of the shared stack.
                self.frames.pop();
            }
        }
        Ok(())
    }
}
