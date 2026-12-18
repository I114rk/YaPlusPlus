mod bytecode;
mod cli;
mod compiler;
mod lexer;
mod lsp;
mod parser;
mod vm;

fn main() -> std::process::ExitCode {
    match cli::start() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            std::process::ExitCode::FAILURE
        }
    }
}
