use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Workspace(PathBuf);

impl Workspace {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "Ya++ test {}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn source(&self, source: &str) {
        fs::write(self.0.join("main.ya"), source).unwrap();
    }

    fn ya(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_yaplusplus"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }

    fn run(&self, source: &str) -> String {
        self.source(source);
        success(self.ya(&["run"]))
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .replace("\r\n", "\n")
}

fn failure(output: Output, expected: &str) {
    assert!(!output.status.success());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        error.contains(expected),
        "expected {expected:?}, got {error:?}"
    );
}

#[test]
fn new_run_build_and_move_without_sources() {
    let w = Workspace::new();
    success(w.ya(&["new"]));
    assert_eq!(success(w.ya(&["run"])), "Привет, Ya++!\n");
    failure(w.ya(&["new"]), "уже существует");
    let expected = success(w.ya(&["run", "--", "--version", "Маша"]));
    assert_eq!(expected, "Привет, --version!\nПривет, Маша!\n");
    success(w.ya(&["compile"]));
    success(w.ya(&["compile"]));
    let app =
        w.0.join("app")
            .with_extension(std::env::consts::EXE_EXTENSION);
    let generated =
        w.0.join("bin/HelloYa")
            .with_extension(std::env::consts::EXE_EXTENSION);
    fs::rename(generated, &app).unwrap();
    fs::remove_file(w.0.join("main.ya")).unwrap();
    fs::remove_file(w.0.join("ya.toml")).unwrap();
    let output = Command::new(app)
        .current_dir(&w.0)
        .args(["--version", "Маша"])
        .output()
        .unwrap();
    assert_eq!(success(output), expected);
}

#[test]
fn protect_existing_files_and_allow_custom_path() {
    let w = Workspace::new();
    w.source("print(42)");
    failure(w.ya(&["new"]), "main.ya");
    assert!(!w.0.join("ya.toml").exists());
    fs::write(w.0.join("other.exe"), "existing").unwrap();
    failure(w.ya(&["compile", "-o", "other.exe"]), "перезаписи");
    assert_eq!(fs::read(w.0.join("other.exe")).unwrap(), b"existing");
    success(w.ya(&["compile", "main.ya", "-o", "my dir/new.exe"]));
    assert_eq!(
        success(Command::new(w.0.join("my dir/new.exe")).output().unwrap()),
        "42\n"
    );
}

#[test]
fn scope_recursion_precedence_and_short_circuit() {
    let w = Workspace::new();
    let output = w.run(
        r#"
        var a = 2
        print(fact(6), 1 + a * 4, (1 + a) * 4)
        if true { var a = 10; print(a) }
        print(a, true || 1 / 0 == 0, false && missing())
        fn fact(n) {
            if (n <= 1) { return 1 }
            return n * fact(n - 1)
        }
        fn missing() { return [][0] }
    "#,
    );
    assert_eq!(output, "720 9 12\n10\n2 true false\n");
}

#[test]
fn loop_control_and_mutation() {
    let w = Workspace::new();
    let output = w.run(
        r#"
        var a = []
        for (var i = 0; i < 10; i++) {
            if i == 1 { continue }
            if i == 4 { break }
            for n in range(3, 0, -1) {
                if n == 2 { continue }
                push(a, n + i)
            }
        }
        a[0] = 100
        while a.Length > 4 { pop(a) }
        print(a)
        for ch in "Я🙂" { print(ch) }
    "#,
    );
    assert_eq!(output, "[100, 1, 5, 3]\nЯ\n🙂\n");
}

#[test]
fn check_does_not_run_file_io() {
    let w = Workspace::new();
    w.source(include_str!("../examples/files.ya"));
    success(w.ya(&["check"]));
    assert!(!w.0.join("message.txt").exists());
    assert_eq!(success(w.ya(&["run"])), "Текст из программы на Ya++\n");
    assert!(w.0.join("message.txt").exists());
}

#[test]
fn input_and_math() {
    use std::io::Write;
    let w = Workspace::new();
    w.source(include_str!("../examples/calculator.ya"));
    let mut child = Command::new(env!("CARGO_BIN_EXE_yaplusplus"))
        .current_dir(&w.0)
        .arg("run")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"2\r\n^\r\n8\r\n")
        .unwrap();
    assert!(success(child.wait_with_output().unwrap()).ends_with("Результат: 256\n"));
}

#[test]
fn compile_diagnostics_include_location() {
    let w = Workspace::new();
    for (source, message) in [
        ("var a = 1\nprint(b)", "main.ya:2:7:"),
        ("Console.WriteLine(1)", "using System;"),
        ("var a = 1 }", "лишняя"),
        ("if true {", "ожидалось «}»"),
        ("const a = 1; a++", "const"),
        ("fn f(a) { return a }; f()", "аргументов"),
        ("continue", "вне цикла"),
    ] {
        w.source(source);
        failure(w.ya(&["check"]), message);
    }
}

#[test]
fn runtime_errors_do_not_panic() {
    let w = Workspace::new();
    for (source, message) in [
        ("fn f() { return 1 / 0 }; f()", "деление на ноль (в f)"),
        ("print([1][3])", "вне границ"),
        ("var a = []; push(a, [a])", "сам себя"),
        ("fn f() { f() }; f()", "глубина вызовов"),
        ("print(range(1, 5, 0))", "шаг range"),
    ] {
        w.source(source);
        failure(w.ya(&["run"]), message);
    }
}
