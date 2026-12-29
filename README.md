# Enterprise Engine · v0.0.2 Parsing & Rendering

Инструменты самостоятельного диалекта Enterprise BSL и нативный 2D-рендерер на Rust. CLI строит дерево программы. Демонстрация работает на Rust и запускается отдельно. Исполнение .ebsl запланировано на будущие версии.

![Кадр Rendering Sandbox после перемещения вправо](docs/engine/sandbox.png)

## Windows x86_64 · PowerShell

Для сборки нужны Rust stable через rustup, установленный MSVC с компонентами C++ и Windows SDK. Для запуска демонстрации нужны рабочий стол и драйвер GPU. Команды выполняются в корне проекта. Если терминал ещё не видит Cargo, добавьте его в путь текущего сеанса.

```powershell
$env:Path = "$HOME\.cargo\bin;$env:Path"
[Console]::OutputEncoding = [Text.Encoding]::UTF8
cargo build --workspace --release --locked
.\target\release\moving-square.exe
```

WASD перемещает белый квадрат со скоростью 300 физических пикселей в секунду, Shift увеличивает скорость до 600. R возвращает квадрат в центр, Escape закрывает окно. Размер игрока 64×64. Объекты декора не препятствуют движению. Заголовок показывает частоту цикла, среднее время кадра и число примитивов, включая разметку.

## CLI

```powershell
$ee = ".\target\release\enterprise.exe"
& $ee version
& $ee help
& $ee lex .\examples\hello_world\main.ebsl
& $ee parse .\examples\hello_world\main.ebsl
& $ee parse .\examples\language\main.ebsl --format tree
$ast = & $ee parse .\examples\language\main.ebsl --format json | ConvertFrom-Json
$ast.module.body.statements.kind
& $ee parse .\sdk\cli\tests\syntax_errors.ebsl
$LASTEXITCODE  # ожидается 1
```

Lex показывает строку и колонку с единицы, диапазон байтов UTF-8, тип и исходную лексему. Parse печатает дерево по умолчанию. В JSON узлы имеют поля kind и span. При ошибках parse оставляет stdout пустым. Диагностика идёт в stderr. Код 0 означает успех, 1 — ошибку чтения, анализа или вывода, 2 — неверную команду, аргументы или расширение.

## Независимая разработка и тестирование

```powershell
cargo run -p enterprise-cli -- parse examples/hello_world/main.ebsl
cargo run -p moving-square --release
cargo run -p enterprise-window --release
cargo test --workspace --locked
cargo test -p enterprise-renderer --features gpu-tests
.\target\release\moving-square.exe --smoke
.\target\release\enterprise-window.exe --smoke
```

Прежний enterprise-window показывает только фон. Режим --smoke проверяет вывод при 1280×720 и 800×450, затем закрывает окно. Проверка gpu-tests читает пиксели внеэкранного буфера. Обычные тесты работают без графического устройства.

## Документация

- [Архитектура](ARCHITECTURE.md), [план](ROADMAP.md), [задачи](TASKS.md), [правила участия](CONTRIBUTING.md)
- [Лексика](docs/language/specification.md), [грамматика](docs/language/grammar.md), [операторы](docs/language/operators.md)
- [Парсер](docs/compiler/parser.md), [AST и формат JSON](docs/compiler/ast.md)
- [Цикл кадра](docs/engine/game-loop.md), [графика](docs/engine/rendering.md), [ввод](docs/engine/input.md), [время](docs/engine/time.md)
- [Текущее состояние](PROJECT_STATUS.md), [отчёт о v0.0.2](docs/reports/v0.0.2.md)
- [Проект ABI](docs/contracts/abi.md), [изменения](CHANGELOG.md), [лицензия GPL-3.0-only](LICENSE)

Copyright © 2026 kozlik, evxrst. Собственный код проекта распространяется на условиях GNU GPL версии 3.

[Эксперимент на платформе 1С](experiments/1c/README.md) хранится отдельно и в сборку Cargo не входит.
