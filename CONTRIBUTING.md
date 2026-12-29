# Работа вдвоём

Ветка main хранит проверенные изменения. Начинайте отдельную ветку от актуальной main. Открывайте небольшие pull request с описанием наблюдаемого результата, командами проверки и ограничениями. Второй участник выполняет ревью. Используйте Conventional Commits, например `test(lexer): cover CRLF recovery`. Не используйте force push.

| Участник | Каталоги | Ближайшая работа |
|---|---|---|
| A · язык и инструменты | compiler, sdk, docs/language | Покрывать новые случаи грамматики и диагностики, проверять совместимость JSON |
| B · окно и графика | native, examples/moving_square | Проверять DPI, сворачивание, восстановление и GPU на разных адаптерах |

Согласуйте изменения корневого Cargo.toml и Cargo.lock перед параллельной работой. Добавляйте версии в workspace.dependencies, фиксируйте Cargo.lock. Учитывайте лицензию, поддержку, стоимость сборки и возможность замены. Код Rust и пути называйте по-английски. Документацию и сообщения для авторов игр пишите по-русски.

## Проверки PowerShell

При изменении архитектуры или реализации обновите [PROJECT_STATUS.md](PROJECT_STATUS.md) вместе с кодом. Для выпуска сохраните результаты проверок и ограничения в отдельном файле `docs/reports/vX.Y.Z.md`. Собственный код проекта распространяется по [GPL-3.0-only](LICENSE).

```powershell
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo test -p enterprise-renderer --features gpu-tests
.\target\release\moving-square.exe --smoke
```

Последние две команды требуют графического адаптера, запуск окна также требует рабочего стола. Для быстрого цикла A использует `cargo test -p enterprise-lexer -p enterprise-cli -p enterprise-diagnostics -p enterprise-parser`, B — `cargo test -p enterprise-renderer -p enterprise-window -p moving-square` и запуск окна. К исправлению ошибки добавляйте тест воспроизведения.
