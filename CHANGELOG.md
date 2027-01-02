# Изменения

## 0.0.3 Semantic Analysis & 2D Transformations

- Добавлены semantic name resolution, scope/symbol tables, type inference, diagnostics и Typed HIR; CLI check/hir/symbols.
- Добавлены Pose/Hierarchy, Camera2D, world rendering, culling, shared GraphicsContext/TextureTarget и transform sandbox с preview второй камеры.
- Сохранён moving-square; добавлены техническая документация и benchmark режим без фиктивных результатов.

## 0.0.2 Parsing & Rendering

- Добавлены enterprise-ast и enterprise-parser, синтаксическая диагностика с восстановлением и команда parse с выводом дерева или JSON.
- В enterprise-window выделены общий цикл, ввод и время. Прежняя программа очистки экрана доступна отдельно.
- Добавлены пакетный 2D-рендерер, WGSL, sRGB, прозрачность, преобразования и демонстрация moving-square.
- Появились тесты парсера, CLI, геометрии, WGSL, управления и времени, опциональное чтение пикселей GPU и проекты контрактов ABI.

## 0.0.1 Foundation

- Cargo Workspace из пяти пакетов, проверки Windows в GitHub Actions.
- Команды version, help, lex, пример Enterprise BSL и диагностика UTF-8.
- Независимое окно winit, очистка через wgpu, смена размера и режим --smoke.
- Ранний прототип платформы 1С перенесён в experiments/1c.
