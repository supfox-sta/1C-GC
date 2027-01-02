# Cranelift AOT

enterprise-codegen выбирает x86_64-pc-windows-msvc через isa::lookup. Triple определяет Windows Fastcall и COFF. Параметр opt_level равен none или speed. ObjectModule объявляет main, импорт Runtime и локальные ebsl_fn_N по порядку подпрограмм. Так кириллица остаётся в MIR и отсутствуют конфликты с ee_*.

FunctionBuilder преобразует переменные в SSA, после формирования рёбер запечатывает блоки. Тип Boolean в слоте равен I32, сравнение расширяет результат до I32. Данные строк объявляются в ObjectModule. Перед define_function выполняется verify_function. При ошибке генерация объекта прекращается. Вывод --emit clif содержит все тела вместе с main. LLVM и JIT в цепочке отсутствуют.
