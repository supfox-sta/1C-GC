use std::process::Command;
fn run(cmd: &str, file: &str, deny: bool) -> (bool, serde_json::Value) {
    let mut cli = Command::new(env!("CARGO_BIN_EXE_enterprise"));
    cli.args([cmd, file, "--format", "json"]);
    if deny {
        cli.arg("--deny-warnings");
    }
    let out = cli.output().unwrap();
    assert!(out.stderr.is_empty());
    let data: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(data["ok"], out.status.success());
    (out.status.success(), data)
}
#[test]
fn diagnostics() {
    let (ok, d) = run("check", "tests/semantic.ebsl", false);
    assert!(!ok);
    assert_eq!(d["diagnostics"][0]["code"], "S0001");
    assert_eq!(d["diagnostics"][0]["start"]["column"], 10);
    assert_eq!(d["diagnostics"][1]["code"], "S0010");
    assert_eq!(
        run("check", "tests/broken.ebsl", false).1["diagnostics"][0]["code"],
        "E0001"
    );
}
#[test]
fn warnings() {
    assert!(run("check", "tests/warning.ebsl", false).0);
    assert!(!run("check", "tests/warning.ebsl", true).0);
}
#[test]
fn inspection() {
    let f = "../../examples/semantic/main.ebsl";
    assert!(run("check", f, false).0);
    assert_eq!(
        run("hir", f, false).1["hir"]["routines"][0]["result"],
        "Integer"
    );
    assert_eq!(run("symbols", f, false).1["symbols"][5]["name"], "Сложить");
}
