# Компоновка Windows x64

В sdk/cli/src/native.rs find-msvc-tools получает команду link.exe и окружение Visual Studio, включая LIB для SDK и CRT. Если MSVC не найден, ищется lld-link.exe в PATH. Для явного выбора задайте $env:ENTERPRISE_LINKER абсолютным путём к доверенному файлу. Без Visual Studio дополнительно настройте LIB. doctor проверяет файлы библиотек и Runtime. Полная проверка совместимости возможна только через build.

Объект, enterprise_runtime.lib и библиотеки из LIBS передаются отдельными аргументами Command. Список сверяется через `cargo rustc -p enterprise-runtime -- --print native-static-libs`. Используются /machine:x64, /subsystem:console, /incremental:no и /opt:ref. CRT выбирает стандартный startup по символу main. Выходной файл сначала создаётся во временном каталоге рядом с целью. Только успешный код завершения и наличие нового файла позволяют заменить предыдущий EXE. E0410 означает отсутствие инструмента, E0411 сообщает об ошибке компоновки.

Внешний SDK в поставку не входит. Для распространения проверяйте зависимости командой dumpbin /dependents в Developer PowerShell.
