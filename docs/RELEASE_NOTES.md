## Русский

В разделе **Assets** выберите архив для своей системы. В каждом есть шесть редактируемых примеров и оба руководства.

| Система | Архив | Запуск после распаковки |
|---|---|---|
| Windows x64 | [windows-x64.zip](https://github.com/MrDenlol/XOR-112/releases/download/v2.6.0/XOR-112-v2.6.0-windows-x64.zip) | Откройте `xor-112.exe`. |
| Linux x86-64 | [linux-x64.tar.gz](https://github.com/MrDenlol/XOR-112/releases/download/v2.6.0/XOR-112-v2.6.0-linux-x64.tar.gz) | Выполните `./xor-112` в папке `XOR-112`. |
| macOS на Apple Silicon | [macos-arm64.zip](https://github.com/MrDenlol/XOR-112/releases/download/v2.6.0/XOR-112-v2.6.0-macos-arm64.zip) | Перенесите `XOR-112.app` в «Программы». |

Приложение macOS имеет локальную подпись без нотариального заверения Apple. Система может заблокировать первый запуск. Сборка Linux рассчитана на Ubuntu 22.04 и совместимые системы с glibc 2.35 или новее. Для запуска нужен графический рабочий стол с OpenGL. Если в Ubuntu с X11 не хватает библиотеки клавиатуры, установите её командой `sudo apt install libxkbcommon-x11-0`.

- **Логика** строит схемы по таблице истинности, ищет варианты с меньшим числом вентилей, сравнивает две схемы и переводит их в базис NAND или NOR. Для выбранного выхода доступны СДНФ, СКНФ и пошаговый разбор законов булевой алгебры.
- **Таблица АЛУ** показывает до 64 комбинаций на странице. Укажите двоичные A и B, выберите операцию, проверьте флаги и примените строку к АЛУ на 32 или 64 бита.
- **Файлы**. Сохраняйте редактируемый проект в привычном `.binary` или новом двоичном формате `.bin`. Для симуляции и синтеза доступен экспорт Verilog-2001 в `.v`.

[Руководство](https://github.com/MrDenlol/XOR-112/blob/v2.6.0/docs/USER_GUIDE.ru.md)

## English

Choose your package under **Assets**. Each includes six editable examples and both user guides.

| Platform | Archive | After extraction |
|---|---|---|
| Windows x64 | [windows-x64.zip](https://github.com/MrDenlol/XOR-112/releases/download/v2.6.0/XOR-112-v2.6.0-windows-x64.zip) | Open `xor-112.exe`. |
| Linux x86-64 | [linux-x64.tar.gz](https://github.com/MrDenlol/XOR-112/releases/download/v2.6.0/XOR-112-v2.6.0-linux-x64.tar.gz) | Run `./xor-112` from the `XOR-112` directory. |
| macOS on Apple Silicon | [macos-arm64.zip](https://github.com/MrDenlol/XOR-112/releases/download/v2.6.0/XOR-112-v2.6.0-macos-arm64.zip) | Move `XOR-112.app` to Applications. |

The macOS app is ad hoc signed and has not been notarized by Apple. macOS may block the first launch. The Linux build targets Ubuntu 22.04 and compatible systems with glibc 2.35 or later. A graphical desktop and OpenGL are required. If the X11 keyboard library is missing on Ubuntu, run `sudo apt install libxkbcommon-x11-0`.

- **Logic** builds circuits from truth tables, searches for smaller equivalents, compares two circuits and converts gates to NAND or NOR. Inspect canonical forms and follow Boolean laws step by step.
- **ALU truth tables** show up to 64 combinations per page. Enter binary A and B, select an operation, inspect the flags and apply a row to the 32-bit or 64-bit ALU.
- **Files**. Save editable projects in the existing `.binary` format or the new native `.bin` format. Export structural Verilog-2001 as `.v` for simulation and synthesis.

[User guide](https://github.com/MrDenlol/XOR-112/blob/v2.6.0/docs/USER_GUIDE.en.md)
