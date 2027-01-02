# Enterprise Engine · v0.0.4 Native Code Generation & Sprite Rendering

Enterprise BSL компилируется в консольный Windows x64 EXE через Cranelift. В [инструкции](docs/examples/native-hello-world.md) описана установка инструментов и сборка первой программы. Графические демонстрации работают отдельно на Rust. [Sprite Sandbox](docs/examples/sprite-sandbox.md) показывает загрузку PNG, сортировку и пакетный вывод спрайтов.

![Sprite Sandbox](docs/examples/sprites.png)

## Windows x86_64 · PowerShell

Для сборки нужны Rust stable через rustup, установленный MSVC с компонентами C++ и Windows SDK. Для запуска демонстрации нужны рабочий стол и драйвер GPU. Команды выполняются в корне проекта. Если терминал ещё не видит Cargo, добавьте его в путь текущего сеанса.

```powershell
$env:Path = "$HOME\.cargo\bin;$env:Path"
[Console]::OutputEncoding = [Text.Encoding]::UTF8
cargo build --workspace --release --locked
.\target\release\sprite-sandbox.exe
.\target\release\transform-sandbox.exe --objects 1000
.\target\release\moving-square.exe
```

В [Transform Sandbox](docs/examples/transform-sandbox.md) WASD перемещает игрока, Shift ускоряет его. Стрелки перемещают камеру, колесо меняет масштаб, Q/E вращают камеру, R сбрасывает её. Левая кнопка мыши позволяет выбрать и перетащить объект. Клавиши 1–3 переключают нагрузку. В прежнем moving-square клавиша R возвращает квадрат 64×64 в центр. Escape закрывает оба примера.

## CLI

```powershell
$ee = ".\target\release\enterprise.exe"
& $ee version
& $ee doctor
& $ee mir examples/hello_world/main.ebsl
& $ee build examples/hello_world/main.ebsl --release
& $ee run examples/game_logic/main.ebsl
& $ee help
& $ee lex .\examples\hello_world\main.ebsl
& $ee parse .\examples\hello_world\main.ebsl
& $ee parse .\examples\language\main.ebsl --format tree
& $ee check .\examples\semantic\main.ebsl --deny-warnings
& $ee hir .\examples\semantic\main.ebsl --format json
& $ee symbols .\examples\semantic\main.ebsl --format json
$ast = & $ee parse .\examples\language\main.ebsl --format json | ConvertFrom-Json
$ast.module.body.statements.kind
& $ee parse .\sdk\cli\tests\syntax_errors.ebsl
$LASTEXITCODE  # ожидается 1
```

Lex показывает строку и колонку с единицы, диапазон байтов UTF-8, тип и исходную лексему. Parse печатает дерево по умолчанию. В JSON узлы имеют поля kind и span. При ошибках parse оставляет stdout пустым. Диагностика идёт в stderr. Код 0 означает успех, 1 — ошибку чтения, анализа или вывода, 2 — неверную команду, аргументы или расширение.

## Независимая разработка и тестирование

Для check, hir и symbols флаг --format json помещает диагностику и результат в один объект stdout. Предупреждения блокируют успешный код выхода только с --deny-warnings.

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
- [Лексика](docs/language/specification.md), [грамматика](docs/language/grammar.md), [операторы](docs/language/operators.md), [типы](docs/language/types.md), [области](docs/language/scopes.md), [функции](docs/language/functions.md)
- [Парсер](docs/compiler/parser.md), [семантика](docs/compiler/semantic-analysis.md), [символы](docs/compiler/symbol-table.md), [типы](docs/compiler/type-system.md), [HIR](docs/compiler/hir.md)
- [Камера](docs/engine/camera2d.md), [трансформации](docs/engine/transforms.md), [пространства координат](docs/engine/coordinate-spaces.md), [culling](docs/engine/culling.md), [Sandbox](docs/examples/transform-sandbox.md)
- [Текущее состояние](PROJECT_STATUS.md), [отчёт v0.0.4](docs/reports/v0.0.4.md), [отчёт v0.0.3](docs/reports/v0.0.3.md), [отчёт v0.0.2](docs/reports/v0.0.2.md)
- [Проект ABI](docs/contracts/abi.md), [изменения](CHANGELOG.md), [лицензия GPL-3.0-only](LICENSE)

Copyright © 2026 kozlik, evxrst. Собственный код проекта распространяется на условиях GNU GPL версии 3.

[Эксперимент на платформе 1С](experiments/1c/README.md) хранится отдельно и в сборку Cargo не входит.
