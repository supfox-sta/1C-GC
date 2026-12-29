use std::{path::Path, process::Command};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_enterprise"))
}

#[test]
fn version_and_help() {
    for arg in ["version", "help"] {
        let result = cli().arg(arg).output().unwrap();
        assert!(result.status.success());
        let text = String::from_utf8(result.stdout).unwrap();
        assert!(text.contains(if arg == "version" {
            env!("CARGO_PKG_VERSION")
        } else {
            "lex"
        }));
    }
}

#[test]
fn example() {
    let result = cli()
        .args(["lex", "../../examples/hello_world/main.ebsl"])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .contains("1:1\t0..18\tKeyword\t\"Процедура\"")
    );
}

#[test]
fn invalid_source() {
    let result = cli().args(["lex", "tests/broken.ebsl"]).output().unwrap();
    assert_eq!(result.status.code(), Some(1));
    let errors = String::from_utf8(result.stderr).unwrap();
    assert!(errors.contains("broken.ebsl:1:5"));
    assert!(errors.contains("E0001") && errors.contains("E0002"));
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .contains("Возврат")
    );
}

#[test]
fn file_errors() {
    for (path, code) in [("missing.ebsl", 1), ("Cargo.toml", 2)] {
        let result = cli().arg("lex").arg(Path::new(path)).output().unwrap();
        assert_eq!(result.status.code(), Some(code));
    }
}
