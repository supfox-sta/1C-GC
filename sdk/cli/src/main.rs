mod analysis;
mod native;
mod tree;
use clap::{Parser, Subcommand, ValueEnum};
use enterprise_diagnostics::Source;
use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Tree,
    Json,
}

#[derive(Parser)]
#[command(
    name = "enterprise",
    version,
    about = "Enterprise Engine • инструменты Enterprise BSL"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Собрать нативную программу
    Build(native::Build),
    /// Выполнить собранную программу
    Run {
        file: PathBuf,
        #[arg(long)]
        release: bool,
    },
    /// Вывести MIR
    Mir {
        file: PathBuf,
        #[arg(long)]
        release: bool,
    },
    /// Проверить инструменты Windows x64
    Doctor,
    /// Удалить неизменённые артефакты Enterprise
    Clean,
    /// Проверить имена, типы и управляющий поток
    Check(AnalysisArgs),
    /// Показать типизированное промежуточное представление
    Hir(AnalysisArgs),
    /// Показать области видимости и символы
    Symbols(AnalysisArgs),
    /// Версия инструментов
    Version,
    /// Вывести токены исходного файла Enterprise BSL
    Lex { file: PathBuf },
    /// Построить синтаксическое дерево Enterprise BSL
    Parse {
        file: PathBuf,
        #[arg(long, value_enum, default_value = "tree")]
        format: Format,
    },
}

#[derive(clap::Args)]
struct AnalysisArgs {
    file: PathBuf,
    #[arg(long, value_enum, default_value = "tree")]
    format: Format,
    #[arg(long)]
    deny_warnings: bool,
}

fn main() -> ExitCode {
    let command = Cli::parse().command;
    let (file, format) = match &command {
        Command::Build(_)
        | Command::Run { .. }
        | Command::Mir { .. }
        | Command::Doctor
        | Command::Clean => return native::run(command),
        Command::Lex { file } => (file, None),
        Command::Parse { file, format } => (file, Some(*format)),
        Command::Check(args) | Command::Hir(args) | Command::Symbols(args) => (&args.file, None),
        Command::Version => {
            println!("enterprise {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
    };
    if !file
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("ebsl"))
    {
        eprintln!("{}: требуется файл .ebsl", file.display());
        return ExitCode::from(2);
    }
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("{}: ошибка чтения UTF-8 ({e})", file.display());
            return ExitCode::FAILURE;
        }
    };
    let source = Source::new(&text);
    if matches!(
        command,
        Command::Check(_) | Command::Symbols(_) | Command::Hir(_)
    ) {
        return analysis::run(&command, &text, &source);
    }
    let output = enterprise_lexer::lex(&text);
    for error in &output.errors {
        eprintln!("{}", source.render(file, error));
    }
    if let Some(format) = format {
        if !output.errors.is_empty() {
            return ExitCode::FAILURE;
        }
        let parsed = enterprise_parser::parse(&output.tokens, text.len());
        if !parsed.errors.is_empty() {
            for error in &parsed.errors {
                eprintln!("{}", source.render(file, error));
            }
            return ExitCode::FAILURE;
        }
        let mut out = io::stdout().lock();
        let result = match format {
            Format::Json => serde_json::to_writer(&mut out, &parsed.program)
                .map_err(io::Error::other)
                .and_then(|_| writeln!(out)),
            Format::Tree => serde_json::to_value(&parsed.program)
                .map_err(io::Error::other)
                .and_then(|value| tree::write(&mut out, &value, 0)),
        };
        if let Err(error) = result {
            eprintln!("Ошибка вывода AST: {error}");
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }
    for token in output.tokens {
        let pos = source.position(token.span.start);
        println!(
            "{}:{}\t{:?}\t{:?}\t{:?}",
            pos.line, pos.column, token.span, token.kind, token.text
        );
    }
    if output.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
