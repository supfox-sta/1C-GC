# Sprite Sandbox

![Лесная сцена из окна Sandbox](sprites.png)

Запускайте из рабочей копии. Пример использует PNG из examples/sprite_sandbox/assets по пути сборки. Там же находятся исходный генератор на стандартном Python 3 и JSON. Перегенерация для запуска не нужна.

```powershell
cargo build --release -p sprite-sandbox --locked
$app = ".\target\release\sprite-sandbox.exe"
& $app
& $app --smoke
foreach ($n in 100,1000,10000) {
    foreach ($mode in "atlas","single","multi") {
        & $app --objects $n --benchmark --duration 3 --no-vsync --mode $mode --output "benchmark-$mode-$n.json"
    }
    & $app --objects $n --benchmark --duration 3 --no-vsync --linear --output "benchmark-linear-$n.json"
    & $app --objects $n --benchmark --duration 3 --no-vsync --no-cull --output "benchmark-nocull-$n.json"
}
```

WASD двигает героя, Shift ускоряет. Колесо меняет масштаб, средняя кнопка сдвигает камеру. F переключает следование, R сбрасывает камеру. G показывает сетку, B границы, C отсечение, T фильтрацию, V синхронизацию при доступном Immediate. 1, 2, 3 выбирают 100, 1000, 10000 объектов. Escape закрывает окно. Используются физические клавиши. В режиме benchmark управление сценой отключено.

Atlas и multi используют одинаковую сцену с отдельным фоном. Single служит синтетической нагрузкой одной текстуры дерева без героя и фона. Счётчик visible показывает отправленные после отсечения спрайты. При отключении отсечения в него входят и объекты вне кадра. Измеряется интервал между вызовами presented после секунды прогрева. GPU timestamps не используются.
