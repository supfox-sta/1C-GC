//! Enterprise console ABI v1. No engine state or compiler dependencies.
use std::io::{self, Write};

#[unsafe(no_mangle)]
pub extern "C" fn ee_runtime_init() -> i32 {
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn ee_runtime_shutdown() -> i32 {
    if io::stdout().flush().is_ok() { 0 } else { 2 }
}

fn line(args: std::fmt::Arguments<'_>) {
    if writeln!(io::stdout().lock(), "{args}").is_err() {
        ee_runtime_error(2)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ee_print_i64(x: i64) {
    line(format_args!("{x}"))
}
#[unsafe(no_mangle)]
pub extern "C" fn ee_print_f64(x: f64) {
    line(format_args!("{x}"))
}
#[unsafe(no_mangle)]
pub extern "C" fn ee_print_bool(x: u32) {
    line(format_args!("{}", if x == 0 { "Ложь" } else { "Истина" }))
}

/// Writes a borrowed UTF-8 literal.
///
/// # Safety
/// Caller provides a readable, immutable region for len bytes until return.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ee_print_string(ptr: *const u8, len: u64) {
    if len == 0 {
        return line(format_args!(""));
    }
    if ptr.is_null() || len > isize::MAX as u64 {
        ee_runtime_error(3)
    }
    // SAFETY: the ABI requires an immutable readable region, bounded above.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len as usize) };
    match std::str::from_utf8(bytes) {
        Ok(s) => line(format_args!("{s}")),
        Err(_) => ee_runtime_error(3),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ee_runtime_error(code: u32) -> ! {
    ee_runtime_error_at(code, 0, 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn ee_runtime_error_at(code: u32, line: u64, column: u64) -> ! {
    let msg = match code {
        1 => "Деление на ноль",
        2 => "Ошибка вывода",
        3 => "Некорректная строка",
        4 => "Переполнение Float",
        5 => "Ошибка инициализации",
        _ => "Недопустимая операция",
    };
    let _ = writeln!(io::stderr().lock(), "runtime error[R{code:04}]: {msg}");
    if line != 0 {
        let _ = writeln!(io::stderr().lock(), "  --> строка {line}, столбец {column}");
    }
    std::process::exit(1)
}

#[test]
fn lifecycle() {
    assert_eq!(ee_runtime_init(), 0);
    assert_eq!(ee_runtime_shutdown(), 0);
}
