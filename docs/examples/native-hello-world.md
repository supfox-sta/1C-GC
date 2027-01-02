# Первый EXE в PowerShell

Для сборки инструментов на Windows x64 установите Rust и Visual Studio Build Tools с рабочей нагрузкой C++ и Windows SDK. Если они отсутствуют, выполните команды установки и откройте новый PowerShell.

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install Rustlang.Rustup
rustup default stable-x86_64-pc-windows-msvc
rustup component add clippy rustfmt
```

В корне репозитория выполните

```powershell
cargo build --workspace --release --locked
$ee = ".\target\release\enterprise.exe"
$f = "examples/hello_world/main.ebsl"
& $ee doctor
& $ee check $f
& $ee mir $f
& $ee build $f
& $ee run $f --release
& $ee build $f --release --output "Моя игра.exe"
& ".\Моя игра.exe"
& $ee build $f --emit mir
& $ee build $f --emit clif
& $ee build $f --emit obj
& $ee clean
```

Ожидаемый вывод EXE — «Привет из Enterprise BSL!». Режимы --emit останавливают сборку до компоновки. build/debug и build/release используют базовое имя файла, поэтому разные main.ebsl заменяют одноимённые результаты. Указывайте --output для сохранения нескольких программ. clean проверяет служебный файл .enterprise и отпечаток содержимого. Пользовательский --output остаётся на диске. Для запуска на другой машине при отсутствии VCRUNTIME140.dll установите Visual C++ Redistributable x64 через `winget install Microsoft.VCRedist.2015+.x64`.
