# Координатные пространства

- **Local**: точки прямоугольника до Pose.
- **World**: после локальной иерархии; хранится в Affine2.
- **View**: world после inverse позиции/вращения камеры и zoom.
- **Clip**: view-projection переводит экранные world-вершины в NDC WGSL.
- **Screen**: физические пиксели клиента, начало сверху слева.

`Renderer2D::world_rect` принимает world Affine2; `draw_rect`/`draw_transformed` и `draw_triangle` сохраняют прежний pixel-space API. Для каждого batch задаётся максимум одна Camera2D. Screen-space геометрия не зависит от камеры.
