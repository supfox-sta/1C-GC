# Консольный Runtime

runtime/core собирает enterprise_runtime.lib как staticlib и rlib для Rust. Зависимостей от компилятора, окна и GPU нет. CRT запускает сгенерированный main, который проверяет ee_runtime_init, вызывает Главную и отдаёт результат ee_runtime_shutdown системе. Инициализация пока не требует ресурсов. Завершение сбрасывает stdout.

Библиотека статически входит в приложение. На целевой машине нужны Windows x64, UCRT и VCRUNTIME140.dll. Устанавливать Rust, 1С и Enterprise CLI для запуска не требуется. См. [ABI](abi.md), [строки](strings.md) и [ошибки](errors.md).
