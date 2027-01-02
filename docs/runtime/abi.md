# Консольный ABI v1

Windows x64, extern "C", значения фиксированной ширины. Контракт пока внутренний. Компилятор и staticlib берутся из одной сборки.

| Символ | Параметры | Возврат |
|---|---|---|
| ee_runtime_init | нет | i32, 0 при успехе |
| ee_runtime_shutdown | нет | i32, 0 или 2 |
| ee_print_i64 | i64 | void |
| ee_print_f64 | f64 | void |
| ee_print_bool | u32, 0 или 1 | void |
| ee_print_string | const u8*, u64 | void |
| ee_runtime_error | u32 | не возвращается |
| ee_runtime_error_at | u32, строка u64, колонка u64 | не возвращается |

Через границу не передаются структуры Rust. extern "C" запрещает раскрутку стека через FFI. Единственное преобразование указателя в срез изолировано в ee_print_string. Черновик игрового ABI ведётся [отдельно](../contracts/abi.md).
