use crate::compiler;
use crate::lexer::{self, Kind, Pos, Token};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};

const KEYWORDS: &[&str] = &[
    "using", "fn", "var", "let", "const", "return", "if", "else", "for", "in", "while", "break",
    "continue", "true", "false", "null",
];
const SIGNATURES: &[(&str, &str)] = &[
    (
        "print(...values)",
        "Выводит значения через пробел и переводит строку.",
    ),
    (
        "input(prompt?)",
        "Читает строку из консоли. В конце ввода возвращает null.",
    ),
    ("args()", "Список аргументов программы."),
    ("len(value)", "Длина списка или число символов строки."),
    (
        "range(start?, stop, step?)",
        "Список целых чисел до stop, не включая stop.",
    ),
    ("push(list, value)", "Добавляет значение в конец списка."),
    ("pop(list)", "Удаляет и возвращает последний элемент."),
    ("number(value)", "Преобразует строку или число в число."),
    ("int(value)", "Отбрасывает дробную часть числа."),
    ("str(value)", "Преобразует значение в строку."),
    ("Console.WriteLine(...values)", "Вывод с переводом строки."),
    (
        "Console.Write(value, ...values)",
        "Вывод без перевода строки.",
    ),
    ("Console.ReadLine()", "Читает строку из консоли."),
    ("Math.Abs(x)", "Модуль числа."),
    ("Math.Sqrt(x)", "Квадратный корень."),
    ("Math.Pow(x, y)", "Возводит x в степень y."),
    ("Math.Min(a, b)", "Меньшее число."),
    ("Math.Max(a, b)", "Большее число."),
    ("Math.Round(x)", "Округляет до ближайшего целого."),
    ("Math.Floor(x)", "Округляет вниз."),
    ("Math.Ceiling(x)", "Округляет вверх."),
    ("File.ReadAllText(path)", "Читает текстовый файл в UTF-8."),
    (
        "File.WriteAllText(path, text)",
        "Записывает файл в UTF-8, заменяя содержимое.",
    ),
    ("File.Exists(path)", "Проверяет существование файла."),
];

fn receive(reader: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        if line.trim().is_empty() {
            break;
        }
        if let Some((header, value)) = line.split_once(':')
            && header.eq_ignore_ascii_case("Content-Length")
        {
            length = value.trim().parse::<usize>().ok();
        }
    }
    let size = length
        .filter(|n| *n <= 32 * 1024 * 1024)
        .ok_or_else(|| io::Error::other("LSP: invalid Content-Length"))?;
    let mut bytes = vec![0; size];
    reader.read_exact(&mut bytes)?;
    Ok(Some(serde_json::from_slice(&bytes)?))
}

fn send(message: Value) -> io::Result<()> {
    let body = serde_json::to_vec(&message)?;
    let mut out = io::stdout().lock();
    write!(out, "Content-Length: {}\r\n\r\n", body.len())?;
    out.write_all(&body)?;
    out.flush()
}

// Lexer columns count Unicode scalar values starting at one. LSP counts UTF-16
// code units starting at zero, even when the JSON transport uses UTF-8.
fn range(text: &str, pos: Pos, length: usize) -> Value {
    let line = pos.line - 1;
    let mut chars = text
        .split('\n')
        .nth(line)
        .unwrap_or("")
        .trim_end_matches('\r')
        .chars();
    let start: usize = chars
        .by_ref()
        .take(pos.column - 1)
        .map(char::len_utf16)
        .sum();
    let end = start + chars.take(length).map(char::len_utf16).sum::<usize>();
    json!({"start":{"line":line,"character":start},"end":{"line":line,"character":end}})
}

fn diagnostics(text: &str) -> Vec<Value> {
    let Err(error) = compiler::compile(String::new(), text) else {
        return vec![];
    };
    let mut parts = error.splitn(3, ':');
    let line = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let column = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let message = parts.next().unwrap_or(&error).trim();
    vec![
        json!({"range":range(text, Pos{line,column}, 1), "severity":1,
        "source":"Ya++", "message":message}),
    ]
}

struct Symbol {
    detail: String,
    kind: u8,
    pos: Pos,
}

type Symbols = BTreeMap<String, Symbol>;

fn declare(scope: &mut Symbols, token: &Token, detail: String, kind: u8) {
    if token.kind == Kind::Word {
        scope.insert(
            token.text.clone(),
            Symbol {
                detail,
                kind,
                pos: token.pos,
            },
        );
    }
}

// Only lexical tokens are needed here, so completion works even while the
// cursor is after a dot or inside an unfinished expression.
fn visible_symbols(text: &str, cursor: Pos) -> Symbols {
    let Ok(tokens) = lexer::scan(text) else {
        return Symbols::new();
    };
    let mut scopes = vec![Symbols::new()];
    let mut pending = Symbols::new();
    for (i, pair) in tokens.windows(2).enumerate() {
        let (token, next) = (&pair[0], &pair[1]);
        let before = (token.pos.line, token.pos.column) <= (cursor.line, cursor.column);
        if token.symbol() == "fn" {
            let params: Vec<_> = tokens
                .iter()
                .skip(i + 3)
                .take_while(|t| !matches!(t.symbol(), ")" | "{"))
                .filter(|t| t.kind == Kind::Word)
                .collect();
            let names = params
                .iter()
                .map(|t| t.symbol())
                .collect::<Vec<_>>()
                .join(", ");
            declare(
                &mut scopes[0],
                next,
                format!("fn {}({names})", next.text),
                3,
            );
            if before {
                for param in params {
                    declare(&mut pending, param, format!("параметр {}", param.text), 6);
                }
            }
        }
        if !before {
            continue;
        }
        match token.symbol() {
            "{" => scopes.push(std::mem::take(&mut pending)),
            "}" if scopes.len() > 1 => {
                scopes.pop();
            }
            "for" => {
                let name = tokens[i + 1..]
                    .iter()
                    .find(|t| !matches!(t.symbol(), "(" | "var" | "let"));
                if let Some(name) = name {
                    declare(&mut pending, name, format!("for {}", name.text), 6);
                }
            }
            kw @ ("var" | "let" | "const") if !pending.contains_key(&next.text) => {
                declare(
                    scopes.last_mut().unwrap(),
                    next,
                    format!("{kw} {}", next.text),
                    if kw == "const" { 21 } else { 6 },
                );
            }
            _ => {}
        }
    }
    scopes.into_iter().flatten().collect()
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn lookup(method: &str, uri: &str, text: &str, position: &Value) -> Value {
    let row = position["line"].as_u64().unwrap_or_default() as usize;
    let units = position["character"].as_u64().unwrap_or_default() as usize;
    let line = text.split('\n').nth(row).unwrap_or("");
    let mut used = 0;
    let offset = line
        .char_indices()
        .find_map(|(i, c)| {
            used += c.len_utf16();
            (used > units).then_some(i)
        })
        .unwrap_or(line.len());
    let (left, right) = line.split_at(offset);
    let cursor = Pos {
        line: row + 1,
        column: left.chars().count() + 1,
    };
    let symbols = visible_symbols(text, cursor);
    let prefix = left
        .trim_end_matches(word_char)
        .strip_suffix('.')
        .map(|s| s.rsplit(|c| !word_char(c)).next().unwrap_or(""));
    if method == "textDocument/completion" {
        let mut items = vec![];
        if prefix.is_none() {
            for kw in KEYWORDS {
                items.push(json!({"label":kw, "kind":14}));
            }
            for ns in ["System", "Console", "Math", "File"] {
                items.push(json!({"label":ns, "kind":9}));
            }
            for (name, symbol) in symbols {
                items.push(json!({"label":name,"kind":symbol.kind,"detail":symbol.detail}));
            }
        } else if prefix == Some("System") {
            items.push(json!({"label":"IO","kind":9}));
        } else if !matches!(prefix, Some("Console" | "Math" | "File")) {
            items.push(json!({"label":"Length","kind":10,"detail":"Длина строки или списка"}));
        }
        for (signature, doc) in SIGNATURES {
            let name = signature.split('(').next().unwrap();
            let (ns, label) = name
                .split_once('.')
                .map_or((None, name), |(ns, s)| (Some(ns), s));
            if ns == prefix {
                items.push(json!({"label":label,"kind":3,"detail":signature,"documentation":doc}));
            }
        }
        return Value::Array(items);
    }
    let start = left.trim_end_matches(word_char).len();
    let end = line.len() - right.trim_start_matches(word_char).len();
    let name = &line[start..end];
    if prefix.is_none()
        && let Some(symbol) = symbols.get(name)
    {
        return if method == "textDocument/definition" {
            json!({"uri":uri,"range":range(text, symbol.pos, name.chars().count())})
        } else {
            json!({"contents":{"kind":"plaintext","value":symbol.detail}})
        };
    }
    if method == "textDocument/hover" {
        let full = prefix.map_or_else(|| name.to_owned(), |ns| format!("{ns}.{name}"));
        for (signature, doc) in SIGNATURES {
            if signature.split('(').next() == Some(&full) {
                let module = compiler::builtin(&full).map(|b| b.3).unwrap_or("");
                let import = if module.is_empty() {
                    String::new()
                } else {
                    format!("using {module};\n")
                };
                return json!({"contents":{"kind":"markdown","value":format!("```\n{import}{signature}\n```\n\n{doc}")}});
            }
        }
    }
    Value::Null
}

pub fn serve() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut files = BTreeMap::<String, String>::new();
    let mut shutdown = false;
    while let Some(msg) = receive(&mut input)? {
        let method = msg["method"].as_str().unwrap_or("");
        let params = &msg["params"];
        let doc = &params["textDocument"];
        let uri = doc["uri"].as_str().unwrap_or("");
        if method == "exit" {
            break;
        }
        let result = match method {
            "initialize" => json!({
                "serverInfo":{"name":"Ya++","version":env!("CARGO_PKG_VERSION")},
                "capabilities":{
                    "positionEncoding":"utf-16",
                    "textDocumentSync":{"openClose":true,"change":1},
                    "completionProvider":{"triggerCharacters":["."]},
                    "hoverProvider":true,"definitionProvider":true
                }
            }),
            "shutdown" => {
                shutdown = true;
                Value::Null
            }
            "textDocument/didOpen" | "textDocument/didChange" | "textDocument/didClose"
                if !shutdown =>
            {
                let errors = if method == "textDocument/didClose" {
                    files.remove(uri);
                    vec![]
                } else {
                    let Some(text) = doc["text"]
                        .as_str()
                        .or_else(|| params["contentChanges"].as_array()?.last()?["text"].as_str())
                    else {
                        continue;
                    };
                    files.insert(uri.into(), text.into());
                    diagnostics(text)
                };
                send(
                    json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics",
                    "params":{"uri":uri,"diagnostics":errors}}),
                )?;
                continue;
            }
            "textDocument/completion" | "textDocument/hover" | "textDocument/definition"
                if !shutdown =>
            {
                files.get(uri).map_or(Value::Null, |text| {
                    lookup(method, uri, text, &params["position"])
                })
            }
            _ => {
                if let Some(id) = msg.get("id") {
                    send(
                        json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}}),
                    )?;
                }
                continue;
            }
        };
        if let Some(id) = msg.get("id") {
            send(json!({"jsonrpc":"2.0","id":id,"result":result}))?;
        }
    }
    Ok(())
}
