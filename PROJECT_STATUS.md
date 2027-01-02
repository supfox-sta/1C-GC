# Enterprise Engine · v0.0.4 Native Code Generation & Sprite Rendering

2 января 2027 · Windows x86_64 · GPL-3.0-only · [архитектура](ARCHITECTURE.md) · [отчёт](docs/reports/v0.0.4.md)

## 14 пакетов Cargo Workspace

| Пакет | Назначение |
|---|---|
| enterprise-diagnostics | Диапазоны байтов UTF-8, строки и колонки |
| enterprise-lexer | Токены, кириллица и ключевые слова |
| enterprise-ast | Типизированное дерево синтаксиса, JSON |
| enterprise-parser | Рекурсивный спуск, выражения по Пратту, восстановление после ошибок |
| enterprise-semantic | Имена, области, вывод типов, управляющий поток, Typed HIR |
| enterprise-cli | version, help, lex, parse, check, hir, symbols, mir, build, run, doctor, clean и запуск компоновщика |
| enterprise-mir | Lowering, проверка графа, оптимизация |
| enterprise-codegen | Cranelift AOT, Windows x64 COFF |
| enterprise-runtime | Независимая консольная staticlib |
| sprite-sandbox | Пиксельный лес, спрайты, атлас и замеры |
| enterprise-renderer | Камера, преобразования, иерархия, wgpu, пакетная отрисовка в окно и текстуры |
| enterprise-window | Цикл winit, физический ввод, время и FrameStats |
| moving-square | Регрессионный пример пиксельного API |
| transform-sandbox | Мир на Rust, две камеры, выбор и перемещение, отсечение, отладка и замеры |

## Реализация

CLI анализирует один файл .ebsl. Поддержаны скалярные типы, переменные, процедуры, функции, ветвления, циклы, пять встроенных сигнатур. Анализ возвращает ссылки на символы, предупреждения и ошибки, при успехе — Typed HIR с числовыми преобразованиями. Игровые объекты доступны только на уровне синтаксиса.

Согласно [ADR 0003](docs/adr/engine-first-editor-second.md) графика и компилятор независимы. Тестовые миры обновляются отдельно от камеры. Сериализуется локальная поза. Вторая камера использует текстуру общего устройства. Оконный цикл пока обслуживает одну поверхность.

[Нативная сборка](docs/compiler/native-compilation.md) проверена на Windows x64 с MSVC и lld-link. Семь программ прошли сборку и запуск в двух профилях. Для исполнения нужны системные библиотеки Windows и Visual C++ Runtime. Консольная программа не зависит от Cargo, графики или платформы 1С.

Renderer2D выводит [спрайты](docs/engine/sprites.md) через общий индексированный конвейер. TextureManager загружает PNG и JPEG и кэширует привязки. Оригинальные PNG и генератор включены в [Sprite Sandbox](docs/examples/sprite-sandbox.md).

## Проверки и долг

Пройдены fmt, check, Clippy, release-сборка, 83 обычных теста и 3 дополнительных теста GPU. Все три окна проверены на Radeon RX 580 через Vulkan. Сохранены [15 измерений](docs/reports/v0.0.4-sprites.json).

Вывод типов мономорфный. Модульные инструкции, динамические строки, игровой ABI и вызовы графики из EBSL пока отсутствуют. Отсечение линейное по числу объектов. Другие GPU, смена DPI между мониторами и потеря устройства требуют проверки.

Следующая версия по [плану](ROADMAP.md) — v0.0.5 Runtime Expansion & Native ABI. [Задачи команды](TASKS.md).
