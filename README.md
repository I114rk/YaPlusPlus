# Ya++

Язык для небольших консольных программ. Переменные не требуют указания типа, как в Python. Блоки в фигурных скобках, `using` и `Console.WriteLine` знакомы по C#. Компилятор, виртуальная машина и языковой сервер написаны на Rust.

[Скачать Ya++ для Windows x64](https://github.com/I114rk/YaPlusPlus/releases/download/v0.1.0/YaPlusPlus-0.1.0-windows-x64.zip) · [Расширение для Zed](https://github.com/I114rk/YaPlusPlus/releases/download/v0.1.0/YaPlusPlus-0.1.0-zed.zip) · [Релиз и SHA-256](https://github.com/I114rk/YaPlusPlus/releases/tag/v0.1.0)

```csharp
using System;

fn square(x) {
    return x * x;
}

for n in range(1, 4) {
    Console.WriteLine(n + "² = " + square(n));
}
```

```text
1² = 1
2² = 4
3² = 9
```

## Установка на Windows

Распакуйте архив `windows-x64` в `C:\Tools\YaPlusPlus`. Добавьте папку, где лежит `ya++.exe`, в пользовательскую переменную `Path` и заново откройте терминал. В текущем окне PowerShell путь можно добавить так:

```powershell
$env:Path = "C:\Tools\YaPlusPlus;$env:Path"
ya++ --version
```

Если запускаете прямо из папки с компилятором без настройки `Path`, пишите `.\ya++.exe` вместо `ya++`. Для использования готовой сборки не нужны Rust, Python или .NET.

## Первый проект

```powershell
mkdir Hello
cd Hello
ya++ new
ya++ run
ya++ run -- Марк Анна
ya++ check
ya++ compile
.\bin\Hello.exe Марк
```

`new` создаст в текущей папке два файла: `main.ya` с программой-приветствием и `ya.toml` с настройками. Если один из них уже есть, команда остановится до записи. Для своей программы замените содержимое `main.ya`.

```toml
name = "Hello"
entry = "main.ya"
```

`name` задаёт имя готовой программы: можно использовать буквы, цифры, `_`, `-`, `+`. Если имя папки не подходит, `new` выберет `HelloYa`. `entry` — путь к исходнику относительно папки проекта. Без `ya.toml` команды ищут `main.ya`. Явно указанный файл имеет приоритет над настройками проекта.

## Все команды

| Команда | Что делает | Пример |
|---|---|---|
| `ya++ new` | Создаёт проект здесь | `ya++ new` |
| `ya++ new <папка>` | Создаёт проект в указанной папке | `ya++ new MyApp` |
| `ya++ run [файл]` | Компилирует в памяти и сразу запускает | `ya++ run examples/hello.ya` |
| `ya++ run [файл] -- <аргументы>` | Передаёт всё после `--` в `args()` | `ya++ run -- "Анна Мария" Олег` |
| `ya++ check [файл]` | Проверяет синтаксис, имена, импорты и число аргументов без выполнения | `ya++ check main.ya` |
| `ya++ compile [файл]` | Создаёт `bin/<имя>.exe` | `ya++ compile examples/hello.ya` |
| `ya++ compile [файл] -o <путь>` | Задаёт выходной путь. Также работает `--output` | `ya++ compile -o "build/My App.exe"` |
| `ya++ lsp` | Запускает языковой сервер через stdin/stdout для редактора | `ya++ lsp` |
| `ya++ --help` | Выводит справку. Сокращения: `-h`, `help` | `ya++ -h` |
| `ya++ --version` | Выводит версию. Сокращения: `-V`, `version` | `ya++ -V` |

`run` и `compile` используют один компилятор байткода. `compile` упаковывает байткод и виртуальную машину в один исполняемый файл для системы сборки. Его можно перенести без компилятора, `ya.toml` и исходников. Внешние файлы, которые читает сама программа, нужно переносить отдельно. При повторной сборке Ya++ заменяет свои программы и отказывается перезаписывать посторонний файл.

При ошибке процесс возвращает код `1` и выводит `файл:строка:столбец: сообщение`. `check` не исполняет программу, поэтому, например, деление на ноль обнаруживается при запуске.

## Zed и автодополнение

1. Установите компилятор и проверьте `ya++ --version` в терминале.
2. Закройте Zed. Распакуйте `YaPlusPlus-0.1.0-zed.zip` в `%LOCALAPPDATA%\Zed\extensions\installed`. В результате должен существовать файл `%LOCALAPPDATA%\Zed\extensions\installed\yaplusplus\extension.toml`.
3. Откройте в Zed папку проекта и `main.ya`. В строке состояния появится **Ya++**. Сервер `ya++ lsp` запускается автоматически.

Введите `Console.` или нажмите **Ctrl+Пробел**. Появятся `WriteLine`, `Write` и `ReadLine`. Сервер также подсказывает `Math.`, `File.`, `.Length`, ключевые слова, функции, параметры и переменные. При наведении показывает сигнатуру, **F12** переходит к объявлению в текущем файле. Первая ошибка компиляции подсвечивается при редактировании, без запуска программы.

**Автоимпорт.** Наберите `con` и выберите `Console` из списка: редактор добавит `using System;` в начало файла. Это работает и при выборе `WriteLine` после `console.` — сервер заодно исправит регистр. `Math` подключает `System`, `File` — `System.IO`. Если вызов написан целиком вручную, поставьте курсор на эту строку и выберите действие **Ctrl+. → Добавить using**.

Расширение добавляет подсветку Tree-sitter, парные скобки, отступы, список функций и шаблоны. Наберите префикс, выберите шаблон из подсказок и переходите по полям клавишей **Tab**.

| Префикс | Шаблон |
|---|---|
| `yamain` | Программа с `using System;` |
| `cw`, `read` | Вывод и ввод |
| `fn` | Функция с параметром |
| `if`, `ife` | Условие без `else` и с ним |
| `for`, `fori`, `while` | Перебор, счётчик, цикл с условием |

Если Zed не видит `ya++` в `Path`, укажите путь вручную в `settings.json`:

```json
{
  "lsp": {
    "yaplusplus": {
      "binary": {
        "path": "C:\\Tools\\YaPlusPlus\\ya++.exe",
        "arguments": ["lsp"]
      }
    }
  }
}
```

Для разработки расширения можно вместо ZIP выбрать `zed: install dev extension` и указать папку `editors/zed` из этого репозитория. Потребуются Git и Rust через rustup. Zed загрузит инструменты для сборки грамматики.

## Справочник языка

В версии 0.1 программа состоит из одного UTF-8-файла `.ya`. Инструкции верхнего уровня выполняются по порядку. Функции объявляются на верхнем уровне и вызываются явно. Можно вызывать функцию до объявления и использовать рекурсию. Точка с запятой необязательна в конце строки и перед `}`.

### Значения и переменные

```csharp
var имя = "Марк"       // изменяемая переменная
let score = 10         // то же, что var
const limit = 100      // нельзя присвоить другое значение
score += 5
var done = score >= limit
var result = null
print(имя, score, done, result)
/* Это многострочный
   комментарий. */
```

Числа — `f64`, десятичный разделитель — точка. Строки пишутся в одинарных или двойных кавычках. Экранирование: `\n`, `\t`, `\r`, `\\`, `\"`, `\'`. Имена чувствительны к регистру. Переменные внутри блока видны только в этом блоке и вложенных блоках.

| Операции | Синтаксис |
|---|---|
| Арифметика | `+` `-` `*` `/` `%` и скобки |
| Соединение строк | `"Счёт: " + 42` |
| Сравнения | `==` `!=` для значений, `<` `<=` `>` `>=` для чисел |
| Логика | `!` `&&` `\|\|` с коротким замыканием |
| Присваивание | `=` `+=` `-=` `*=` `/=` `%=` |
| Изменение на единицу | `i++` и `i--` как отдельные инструкции |

### Условия, циклы, функции

```csharp
fn sumEven(values) {
    var total = 0;
    for value in values {
        if (value % 2 != 0) { continue; }
        total += value;
    }
    return total;
}

print(sumEven(range(1, 7))); // 12

for (var i = 0; i < 3; i++) {
    print(i);
}

var n = 3;
while n > 0 {
    if n == 1 { break; }
    n--;
}

if (n == 1) {
    print("Один");
} else if (n == 0) {
    print("Ноль");
} else {
    print(n);
}
```

Условие должно давать `true` или `false`. Скобки вокруг условия необязательны, фигурные скобки блока обязательны. `continue` переходит к следующей итерации, `break` завершает ближайший цикл. Без явного `return` функция возвращает `null`.

### Списки и строки

```csharp
var names = ["Аня", "Олег"];
names[0] = "Маша";
push(names, "Лена");
print(names.Length, names[0]); // 3 Маша
print(pop(names));             // Лена
print("Привет"[1]);            // р
```

Индексы начинаются с нуля. Строки неизменяемы, индекс и длина считаются в символах Unicode. Списки передаются и сравниваются по ссылке. `const` запрещает заменить саму переменную, но не запрещает менять элементы списка.

### Встроенные функции

| Вызов | Результат |
|---|---|
| `print("x =", 3)` | Печатает значения через пробел и переводит строку |
| `input()`, `input("Имя: ")` | Строка без завершающего перевода строки или `null` при конце ввода |
| `args()` | Список аргументов без имени программы |
| `len("Я")`, `len([1, 2])` | Длина строки или списка, также доступна `.Length` |
| `range(4)`, `range(2, 5)`, `range(6, 0, -2)` | Списки `[0, 1, 2, 3]`, `[2, 3, 4]`, `[6, 4, 2]`. Правая граница исключена, максимум 1 000 000 элементов |
| `push(items, x)`, `pop(items)` | Добавление в конец и снятие последнего элемента |
| `str(42)`, `number("3.5")`, `int(3.9)` | `"42"`, `3.5`, `3` |

### Модули

`using System;` открывает `Console` и `Math`. `using System.IO;` открывает `File`. Это встроенные модули Ya++, произвольные библиотеки .NET не импортируются.

```csharp
using System;
using System.IO;

Console.Write("Ваше имя: ");
var name = Console.ReadLine();
Console.WriteLine("Привет, " + name);

print(Math.Abs(-5), Math.Sqrt(9), Math.Pow(2, 3));
print(Math.Min(1, 2), Math.Max(1, 2));
print(Math.Round(1.6), Math.Floor(1.6), Math.Ceiling(1.6));

if (!File.Exists("hello.txt")) {
    File.WriteAllText("hello.txt", "Привет!");
}
print(File.ReadAllText("hello.txt"));
```

`Console.Write` печатает без перевода строки. `File.WriteAllText` заменяет содержимое файла. Файлы читаются и записываются в UTF-8, относительные пути отсчитываются от рабочего каталога запущенной программы.

## Готовые программы

```powershell
ya++ run examples/hello.ya -- Мир
ya++ run examples/calculator.ya
ya++ run examples/fibonacci.ya
ya++ run examples/files.ya
```

Последний пример создаёт `message.txt`, если такого файла ещё нет.

## Сборка из исходников

Windows x64: Rust stable, Visual Studio Build Tools с C++ и Windows SDK. Запустите команды из корня репозитория в **Developer PowerShell for VS** с окружением x64.

```powershell
cargo test --locked --release
cargo build --locked --release
Copy-Item target/release/yaplusplus.exe target/release/ya++.exe
.\target\release\ya++.exe --version
```

Чтобы собрать оба ZIP-архива, установите WASI SDK и укажите его папку в `WASI_SDK_PATH`. Сгенерированный парсер уже в репозитории. После изменения `grammar.js` выполните `tree-sitter generate` в `tree-sitter-yaplusplus` и обновите `rev` в `editors/zed/extension.toml`.

```powershell
rustup target add wasm32-wasip2
cargo build --locked --release --manifest-path editors/zed/Cargo.toml --target wasm32-wasip2
& "$env:WASI_SDK_PATH/bin/clang.exe" -fPIC -shared -Os "-Wl,--export=tree_sitter_yaplusplus" -I tree-sitter-yaplusplus/src tree-sitter-yaplusplus/src/parser.c -o target/yaplusplus.wasm
.\scripts\package.ps1 -GrammarWasm target/yaplusplus.wasm
```
