use super::{Command, ExitCode, Format, Source};
use enterprise_semantic::Issue;
use serde_json::json;

pub(super) fn run(command: &Command, text: &str, source: &Source<'_>) -> ExitCode {
    let (Command::Check(args) | Command::Hir(args) | Command::Symbols(args)) = command else {
        return ExitCode::from(2);
    };
    let (result, issues) = frontend(text);
    let ok = issues.iter().all(|d| d.warning && !args.deny_warnings);
    let position = |index| {
        let p = source.position(index);
        json!({"line":p.line,"column":p.column})
    };
    let json_mode = matches!(args.format, Format::Json);
    let diagnostics:Vec<_>=issues.iter().map(|d|{
        let level=if d.warning{"warning"}else{"error"};
        let start=source.position(d.span.start);
        if !json_mode{
            eprintln!("{level}[{}]: {}\n --> {}:{}:{}",d.code,d.message,args.file.display(),start.line,start.column);
            if let Some(span)=&d.related{
                let p=source.position(span.start);
                eprintln!(" = Объявление: {}:{}",p.line,p.column);
            }
        }
        json!({"severity":level,"code":d.code,"message":d.message,"file":args.file.to_string_lossy(),"span":d.span,
            "start":position(d.span.start),"end":position(d.span.end),"related":d.related.as_ref().map(|r|json!({"span":r,"start":position(r.start)}))})
    }).collect();
    let mut output = json!({"ok":ok,"diagnostics":diagnostics});
    match command {
        Command::Hir(_) => {
            if json_mode {
                output["hir"] = json!(result.hir);
            } else if let Some(hir) = result.hir {
                println!("{hir:#?}");
            }
        }
        Command::Symbols(_) => {
            if json_mode {
                output["symbols"] = json!(result.symbols);
                output["scopes"] = json!(result.scopes);
            } else {
                for s in result.symbols {
                    println!(
                        "#{} {} {:?} {:?} scope={} params={:?}",
                        s.id, s.name, s.category, s.ty, s.scope, s.parameters
                    );
                }
            }
        }
        _ => {
            if !json_mode && ok {
                println!("Проверка пройдена");
            }
        }
    }
    if json_mode {
        println!("{output}");
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

pub fn frontend(text: &str) -> (enterprise_semantic::Analysis, Vec<Issue>) {
    let lex = enterprise_lexer::lex(text);
    let parsed = enterprise_parser::parse(&lex.tokens, text.len());
    let mut result = enterprise_semantic::analyze(&parsed.program);
    let mut issues: Vec<_> = lex
        .errors
        .into_iter()
        .chain(parsed.errors)
        .map(|d| Issue {
            code: d.code,
            message: format!("{} {}", d.message, d.hint),
            span: d.span,
            related: None,
            warning: false,
        })
        .collect();
    if issues.is_empty() {
        issues.append(&mut result.diagnostics);
    } else {
        result.hir = None;
    }
    (result, issues)
}
