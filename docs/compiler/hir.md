# Typed HIR

Typed HIR реализован внутри `enterprise-semantic::hir`, отдельный crate не нужен. Он независим от CPU/GPU и MIR. `SymbolId` ссылается на `Analysis.symbols`; выражения и инструкции содержат `Type` и исходный UTF-8 byte span. HIR содержит функции/процедуры, control flow, loads, calls, константы и явный `CastFloat`.

Группировка AST уже свёрнута. Member/index/new пока не имеют runtime-типа и завершаются диагностикой, не порождая фиктивной операции HIR. HIR возвращается только без ошибок; при ошибках доступны частичные symbols/scopes и diagnostics. JSON CLI сериализует структуру, текстовый `hir` пока использует Debug-представление и не является стабильным interchange format.
