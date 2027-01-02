#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    sync::Once,
    time::Duration,
};
use wait_timeout::ChildExt;
const CLI: &str = env!("CARGO_BIN_EXE_enterprise");
fn check(text: &str, out: &str, error: bool) {
    static BUILD: Once = Once::new();
    BUILD.call_once(|| {
        if !Path::new(CLI)
            .with_file_name("enterprise_runtime.lib")
            .exists()
        {
            let mut cargo = Command::new(env!("CARGO"));
            cargo.args(["build", "--locked", "-p", "enterprise-runtime"]);
            if !cfg!(debug_assertions) {
                cargo.arg("--release");
            }
            assert!(cargo.status().unwrap().success());
        }
    });
    let dir = tempfile::Builder::new()
        .prefix("тест EBSL ")
        .tempdir()
        .unwrap();
    fs::write(dir.path().join("игра 1.ebsl"), text).unwrap();
    for profile in ["debug", "release"] {
        let mut cli = Command::new(CLI);
        cli.current_dir(dir.path()).args(["build", "игра 1.ebsl"]);
        if profile == "release" {
            cli.arg("--release");
        }
        let result = cli.output().unwrap();
        assert!(result.status.success(), "{result:?}");
        let base = dir.path().join("build").join(profile).join("игра 1");
        assert_eq!(
            &fs::read(base.with_extension("obj")).unwrap()[..2],
            &[0x64, 0x86]
        );
        let exe = base.with_extension("exe");
        assert_eq!(&fs::read(&exe).unwrap()[..2], b"MZ");
        let mut child = Command::new(exe)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if child
            .wait_timeout(Duration::from_secs(5))
            .unwrap()
            .is_none()
        {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("timeout")
        }
        let result = child.wait_with_output().unwrap();
        assert_eq!(result.status.code(), Some(i32::from(error)), "{result:?}");
        assert_eq!(String::from_utf8(result.stdout).unwrap(), out);
        if error {
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert!(
                stderr.contains("R0001") && stderr.contains("строка 2, столбец 10"),
                "{stderr}"
            )
        } else {
            assert!(result.stderr.is_empty())
        }
    }
}
macro_rules! example {
    ($name:ident,$out:literal) => {
        #[test]
        fn $name() {
            check(
                include_str!(concat!(
                    "../../../examples/",
                    stringify!($name),
                    "/main.ebsl"
                )),
                $out,
                false,
            )
        }
    };
}
example!(hello_world, "Привет из Enterprise BSL!\n");
example!(arithmetic, "500\n");
example!(conditions, "Игрок здоров\n");
example!(functions, "300\n");
example!(loops, "5050\n");
example!(recursion, "3628800\n");
example!(game_logic, "Оставшееся здоровье:\n60\n");
#[test]
fn control() {
    check(
        r#"Процедура Главная() Экспорт
 Сообщить(Ложь И (1 / 0 > 0));
 Сообщить(Истина Или (1 % 0 = 0));
 X = 0;
 Пока X < 10 Цикл
 X = X + 1;
 Если X = 1 Тогда Продолжить; КонецЕсли;
 Сообщить(Минус(X));
 Прервать;
 КонецЦикла;
 Сообщить("");
 Сообщить(25.5);
 Сообщить((-9223372036854775807 - 1) % (-1));
 КонецПроцедуры
 Функция Минус(A)
 Возврат -A;
 КонецФункции"#,
        "Ложь\nИстина\n-2\n\n25.5\n0\n",
        false,
    )
}
#[test]
fn runtime_error() {
    check(
        "Процедура Главная() Экспорт\nСообщить(1 / 0); КонецПроцедуры",
        "",
        true,
    )
}
#[test]
fn diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    for (s, needle) in [
        ("X = ;", "frontend"),
        (
            "Процедура Главная() Экспорт X = Истина + 1; КонецПроцедуры",
            "frontend",
        ),
        ("Процедура А() КонецПроцедуры", "E0403"),
        ("Процедура Главная() КонецПроцедуры", "E0402"),
        (
            "Процедура Главная() Экспорт Сообщить(Неопределено); КонецПроцедуры",
            "E0401",
        ),
        (
            include_str!("../../../examples/hello_world/main.ebsl"),
            "E0410",
        ),
    ] {
        fs::write(dir.path().join("x.ebsl"), s).unwrap();
        let r = Command::new(CLI)
            .current_dir(dir.path())
            .env("ENTERPRISE_LINKER", "missing.exe")
            .args(["build", "x.ebsl"])
            .output()
            .unwrap();
        assert!(
            !r.status.success() && String::from_utf8_lossy(&r.stderr).contains(needle),
            "{r:?}"
        )
    }
}

#[test]
fn clean_preserves_foreign_files() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let run = |args: &[&str]| {
        Command::new(CLI)
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap()
            .status
            .success()
    };
    fs::write(
        dir.join("test.ebsl"),
        include_str!("../../../examples/hello_world/main.ebsl"),
    )
    .unwrap();
    assert!(run(&["build", "test.ebsl", "--emit", "obj"]));
    assert!(run(&["build", "test.ebsl", "--emit", "mir"]));
    let out = dir.join("build/debug");
    fs::write(out.join("other.exe"), "user").unwrap();
    fs::write(out.join("test.mir"), "edited").unwrap();
    assert!(run(&["clean"]));
    assert!(!out.join("test.obj").exists());
    assert!(
        out.join("other.exe").exists()
            && out.join("test.mir").exists()
            && dir.join("test.ebsl").exists()
    )
}
#[test]
fn calls_and_strings() {
    check(
        r#"Процедура Главная() Экспорт
    Текст = "Тест";
    Печать(Текст, Истина, 12, 0.5);
    Если 2 > 3 Тогда Сообщить(0); ИначеЕсли Не Ложь Тогда Сообщить(42); КонецЕсли;
    Для Ид = 9223372036854775807 По 9223372036854775807 Цикл
        Сообщить(Ид + 1);
    КонецЦикла;
 КонецПроцедуры
 Процедура Печать(Т, Б, Ц, В)
    Сообщить(Т);
    Сообщить(Б);
    Сообщить(Ц + В);
 КонецПроцедуры"#,
        "Тест\nИстина\n12.5\n42\n-9223372036854775808\n",
        false,
    )
}
