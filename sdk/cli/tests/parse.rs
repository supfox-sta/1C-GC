use std::process::Command;

fn parse(file: &str, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_enterprise"))
        .args(["parse", file])
        .args(args)
        .output()
        .unwrap()
}

const EXAMPLE: &str = "../../examples/language/main.ebsl";

#[test]
fn language_examples() {
    let result = parse(EXAMPLE, &["--format", "json"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(result.stderr.is_empty());
    let ast: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(ast["kind"], "Program");
    let statements = &ast["module"]["body"]["statements"];
    assert_eq!(statements[0]["name"]["name"], "Главная");
    assert_eq!(statements[0]["export"], true);
    assert_eq!(statements[3]["value"]["right"]["operator"], "*");
    assert_eq!(statements[6]["kind"], "FunctionDeclaration");
    assert_eq!(statements[7]["kind"], "IfStatement");
    assert_eq!(statements[8]["kind"], "WhileStatement");
    assert_eq!(statements[9]["kind"], "ForStatement");
    assert_eq!(
        statements[10]["body"]["statements"][1]["value"]["kind"],
        "NewExpression"
    );
    assert_eq!(statements[12]["name"]["name"], "Отрисовка");
}

#[test]
fn default_tree() {
    let result = parse(EXAMPLE, &[]);
    assert!(result.status.success());
    assert_eq!(result.stdout, parse(EXAMPLE, &["--format", "tree"]).stdout);
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.starts_with("Program\n"));
    assert!(text.contains("Identifier: Главная"));
    assert!(text.contains("BinaryExpression: *"));
}

#[test]
fn errors_only_on_stderr() {
    let result = parse("tests/syntax_errors.ebsl", &["--format", "json"]);
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    let text = String::from_utf8(result.stderr).unwrap();
    for line in 1..=3 {
        assert!(
            text.contains(&format!("syntax_errors.ebsl:{line}:")),
            "{text}"
        );
    }
    assert!(text.contains("error[P"));
    assert_eq!(
        parse(EXAMPLE, &["--format", "invalid"]).status.code(),
        Some(2)
    );
    let lexical = parse("tests/broken.ebsl", &["--format", "json"]);
    assert!(lexical.stdout.is_empty());
    assert_eq!(lexical.status.code(), Some(1));
}
