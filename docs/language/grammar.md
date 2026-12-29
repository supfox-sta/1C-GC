# Грамматика Enterprise BSL 0.0.2

Один файл образует модуль. Пробелы, переносы строк и комментарии между токенами пропускаются. Ключевые слова допускают любой регистр. Начальные символы `identifier`, `integer`, `float`, `string` задаёт [лексическая спецификация](specification.md). В EBNF фигурные скобки обозначают повторение, квадратные — необязательную часть.

```ebnf
program   = module ;
module    = { procedure | function | statement } ;
procedure = "Процедура", signature, block, "КонецПроцедуры", [ ";" ] ;
function  = "Функция", signature, block, "КонецФункции", [ ";" ] ;
signature = identifier, "(", [ identifier, { ",", identifier } ], ")", [ "Экспорт" ] ;
block     = { statement } ;
statement = ( variable | assignment | expression | return | conditional
            | while | for | "Прервать" | "Продолжить" ), ";" ;
variable  = "Перем", identifier ;
assignment = target, "=", expression ;
target    = identifier | postfix, ".", identifier | postfix, "[", expression, "]" ;
return    = "Возврат", [ expression ] ;
conditional = "Если", expression, "Тогда", block,
              { "ИначеЕсли", expression, "Тогда", block },
              [ "Иначе", block ], "КонецЕсли" ;
while     = "Пока", expression, "Цикл", block, "КонецЦикла" ;
for       = "Для", identifier, "=", expression, "По", expression,
            "Цикл", block, "КонецЦикла" ;

expression = prefix, { binary, prefix } ;
prefix    = ( "+" | "-" | "Не" ), prefix | postfix ;
postfix   = primary, { arguments | ".", identifier | "[", expression, "]" } ;
primary   = identifier | integer | float | string | "Истина" | "Ложь"
          | "Неопределено" | "(", expression, ")"
          | "Новый", identifier, [ arguments ] ;
arguments = "(", [ expression, { ",", expression } ], ")" ;
binary    = "+" | "-" | "*" | "/" | "%" | "=" | "<>" | "<" | ">"
          | "<=" | ">=" | "И" | "Или" ;
```

[Приоритеты и контекст знака равенства](operators.md) задают форму дерева выражения. После `Новый Имя` первая пара скобок относится к конструктору. Переменные объявляются по одной. Цикл `Для Каждого` пока отсутствует. Объявления процедур и функций разрешены только на уровне модуля. Проверка допустимости возврата и выхода из цикла в данном контексте отложена до анализа семантики.
