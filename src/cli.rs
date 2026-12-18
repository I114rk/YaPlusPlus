use crate::{bytecode::Program, compiler, vm};
use serde::Deserialize;
use std::env;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, String>;
const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP: &str = "\
Ya++ — компилятор и среда выполнения

  ya++ new [папка]                    Создать проект (по умолчанию здесь)
  ya++ run [файл.ya] [-- аргументы]   Запустить программу
  ya++ check [файл.ya]                Проверить код без запуска
  ya++ compile [файл.ya] [-o путь]    Собрать исполняемый файл
  ya++ lsp                            Запустить сервер для редактора (stdio)
  ya++ --version                      Показать версию
  ya++ --help                         Показать справку

Без имени файла используется ya.toml или main.ya в текущей папке.
Пример: ya++ compile -o bin/hello.exe";

const STARTER: &str = "using System;

fn greet(name) {
    Console.WriteLine(\"Привет, \" + name + \"!\");
}

var names = args();
if (names.Length == 0) {
    greet(\"Ya++\");
} else {
    for name in names {
        greet(name);
    }
}
";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Project {
    name: String,
    entry: PathBuf,
}

fn io_error(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    |err| format!("{}: {err}", path.display())
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "_-+".contains(c))
}

fn new_project(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir).map_err(io_error(dir))?;
    let absolute = dir.canonicalize().map_err(io_error(dir))?;
    let name = absolute
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| valid_name(s))
        .unwrap_or("HelloYa");
    let manifest = dir.join("ya.toml");
    let source = dir.join("main.ya");
    for path in [&manifest, &source] {
        if path.try_exists().map_err(io_error(path))? {
            return Err(format!(
                "{} уже существует. Выберите другую папку.",
                path.display()
            ));
        }
    }
    let mut config = File::create_new(&manifest).map_err(io_error(&manifest))?;
    let mut main = File::create_new(&source).map_err(io_error(&source))?;
    writeln!(config, "name = \"{name}\"\nentry = \"main.ya\"").map_err(io_error(&manifest))?;
    main.write_all(STARTER.as_bytes())
        .map_err(io_error(&source))?;
    println!("Создан проект {name}: {}", dir.display());
    if dir != Path::new(".") {
        println!("cd \"{}\"", dir.display());
    }
    println!("Запуск: ya++ run\nСборка: ya++ compile");
    Ok(())
}

fn project(input: Option<&str>) -> Result<Project> {
    let manifest = Path::new("ya.toml");
    if input.is_none() && manifest.try_exists().map_err(io_error(manifest))? {
        let contents = fs::read_to_string(manifest).map_err(io_error(manifest))?;
        let project: Project = toml::from_str(contents.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("ya.toml: {e}"))?;
        if !valid_name(&project.name) {
            return Err(
                "ya.toml: name должен содержать только буквы, цифры и символы _ - +".into(),
            );
        }
        return Ok(project);
    }
    let entry = PathBuf::from(input.unwrap_or("main.ya"));
    if input.is_none() && !entry.exists() {
        return Err("Проект не найден. Создайте его: ya++ new, или укажите файл .ya".into());
    }
    let name = entry
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("app")
        .to_owned();
    Ok(Project { name, entry })
}

// An executable ends with [postcard bytecode][u64 byte count][8-byte magic].
// The unmodified compiler has no trailer and starts in command-line mode.
const MAGIC: &[u8; 8] = b"YAPPVM01";

fn payload_size(file: &mut File) -> std::io::Result<Option<u64>> {
    let len = file.metadata()?.len();
    if len < 16 {
        return Ok(None);
    }
    file.seek(SeekFrom::End(-16))?;
    let mut size = [0; 8];
    let mut magic = [0; 8];
    file.read_exact(&mut size)?;
    file.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Ok(None);
    }
    let size = u64::from_le_bytes(size);
    if size == 0 || size > len - 16 {
        return Err(std::io::Error::other("повреждён заголовок Ya++"));
    }
    file.seek(SeekFrom::Start(len - size - 16))?;
    Ok(Some(size))
}

fn package(exe: &Path, program: &Program, mut output: PathBuf) -> Result<()> {
    if cfg!(windows)
        && !output
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        output.as_mut_os_string().push(".exe");
    }
    if output.try_exists().map_err(io_error(&output))? {
        let mut existing = File::open(&output).map_err(io_error(&output))?;
        if payload_size(&mut existing)
            .map_err(io_error(&output))?
            .is_none()
        {
            return Err(format!(
                "{}: отказ от перезаписи чужого файла",
                output.display()
            ));
        }
    }
    let bytes = postcard::to_stdvec(program).map_err(|e| e.to_string())?;
    let parent = output.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(io_error(parent))?;
    let temp = parent.join(format!(".yapp-{}.tmp", std::process::id()));
    let mut file = File::create_new(&temp).map_err(io_error(&temp))?;
    let write = || -> std::io::Result<()> {
        std::io::copy(&mut File::open(exe)?, &mut file)?;
        file.write_all(&bytes)?;
        file.write_all(&(bytes.len() as u64).to_le_bytes())?;
        file.write_all(MAGIC)?;
        file.flush()?;
        #[cfg(unix)]
        file.set_permissions(fs::metadata(exe)?.permissions())?;
        drop(file);
        fs::rename(&temp, &output)
    };
    if let Err(e) = write() {
        let _ = fs::remove_file(&temp);
        return Err(io_error(&output)(e));
    }
    println!("Собрано: {}", output.display());
    Ok(())
}

pub fn start() -> Result<()> {
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let mut file = File::open(&exe).map_err(io_error(&exe))?;
    let args: Vec<_> = env::args().skip(1).collect();
    if let Some(size) = payload_size(&mut file).map_err(io_error(&exe))? {
        let mut bytes = vec![0; size as usize];
        file.read_exact(&mut bytes).map_err(io_error(&exe))?;
        let program =
            postcard::from_bytes(&bytes).map_err(|e| format!("ошибка чтения программы: {e}"))?;
        return vm::run(&program, &args);
    }
    let cmd = args.first().map_or("--help", String::as_str);
    match cmd {
        "lsp" if args.len() == 1 => return crate::lsp::serve().map_err(|e| e.to_string()),
        "--help" | "-h" | "help" => {
            println!("{HELP}");
            return Ok(());
        }
        "--version" | "-V" | "version" => {
            println!("Ya++ {VERSION}");
            return Ok(());
        }
        "new" if args.len() <= 2 => {
            return new_project(Path::new(args.get(1).map_or(".", String::as_str)));
        }
        "new" => return Err("Использование: ya++ new [папка]".into()),
        "run" | "compile" | "check" => {}
        _ => return Err(format!("Неизвестная команда «{cmd}».\n{HELP}")),
    }
    let mut iter = args[1..].iter();
    let mut input = None;
    let mut output = None;
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--" if cmd == "run" => break,
            "-o" | "--output" if cmd == "compile" && output.is_none() => {
                let path = iter
                    .next()
                    .filter(|s| !s.is_empty())
                    .ok_or("после -o укажите путь")?;
                output = Some(PathBuf::from(path));
            }
            s if !s.starts_with('-') && input.is_none() => input = Some(s),
            _ => return Err(format!("Лишний аргумент «{arg}». Справка: ya++ --help")),
        }
    }
    let Project { name, entry } = project(input)?;
    let source = fs::read_to_string(&entry).map_err(io_error(&entry))?;
    let program = compiler::compile(entry.display().to_string(), &source)
        .map_err(|e| format!("{}:{e}", entry.display()))?;
    match cmd {
        "run" => vm::run(&program, iter.as_slice()),
        "check" => {
            println!("{}: OK", entry.display());
            Ok(())
        }
        "compile" => package(
            &exe,
            &program,
            output.unwrap_or_else(|| Path::new("bin").join(name)),
        ),
        _ => unreachable!(),
    }
}
