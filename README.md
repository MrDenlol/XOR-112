<p align="center"><img src="docs/images/banner.svg" alt="XOR-112" width="100%"></p>

<p align="center">
  <a href="https://github.com/MrDenlol/XOR-112/releases/latest"><img src="https://img.shields.io/github/v/release/MrDenlol/XOR-112" alt="Release" height="20"></a>
  <a href="https://github.com/MrDenlol/XOR-112/actions/workflows/build.yml"><img src="https://github.com/MrDenlol/XOR-112/actions/workflows/build.yml/badge.svg" alt="Desktop builds" height="20"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-16834a" alt="MIT license" height="20"></a>
  <img src="https://img.shields.io/badge/Rust-2021-orange" alt="Rust 2021" height="20">
  <img src="https://img.shields.io/badge/interface-RU%20%2F%20EN-blue" alt="Russian and English" height="20">
  <a href="https://hub.xerj.org/contributors/MrDenlol"><img src="https://hub.xerj.org/contributors/MrDenlol/badge.svg" alt="XERJ Corpus Hub contributor" height="20"></a>
</p>

<p align="center"><strong>Русский</strong> &nbsp; / &nbsp; <a href="README.en.md">English</a> &nbsp; | &nbsp; <a href="https://github.com/MrDenlol/XOR-112/releases/download/v2.4.0/XOR-112-v2.4.0-windows-x64.zip"><strong>Скачать 2.4.0 для Windows x64</strong></a> &nbsp; | &nbsp; <a href="docs/USER_GUIDE.ru.md">Руководство</a> &nbsp; | &nbsp; <a href="https://github.com/MrDenlol/XOR-112/issues">Обратная связь</a></p>

**XOR-112** — настольный редактор комбинационных логических схем на Rust. Собирайте схемы из вентилей, переключайте входы между `0` и `1` и следите за сигналом от входа до выхода. Встроенные АЛУ на 32 и 64 бита можно разобрать до отдельного провода.

![Полусумматор в XOR-112 2.4.0 со светлой зелёной темой](docs/images/home.png)

## Первый запуск

1. Скачайте [архив для Windows x64](https://github.com/MrDenlol/XOR-112/releases/download/v2.4.0/XOR-112-v2.4.0-windows-x64.zip), распакуйте его и запустите **xor-112.exe**. Устанавливать Rust не нужно.
2. В открытом полусумматоре включите оба входа. На выходе «Сумма» появится `0`, на выходе «Перенос» — `1`.
3. Нажмите **«Таблица»** и сравните все четыре комбинации. Сохраните редактируемую схему через **Ctrl+S** в формате `.binary`.

[Страница релиза 2.4.0](https://github.com/MrDenlol/XOR-112/releases/tag/v2.4.0) содержит архив с шестью примерами и [контрольную сумму SHA-256](https://github.com/MrDenlol/XOR-112/releases/download/v2.4.0/SHA256SUMS.txt).

## Что нового в 2.4.0

| Задача | Как это сделать |
|---|---|
| Перенести фрагмент схемы | Обведите элементы мышью. Перетащите группу или используйте **Ctrl+C**, **Ctrl+V** и **Ctrl+D**. Внутренние провода сохраняются. |
| Повторно использовать свою схему | В разделе «Пользовательские схемы» нажмите «Добавить свою схему…». Записи можно переименовывать, удалять и переставлять мышью. |
| Обойти вентиль проводом | Включите «Прямоугольные провода» или перетащите участок вручную. **Ctrl + щелчок** разделяет участок. |
| Проверить несколько схем на холсте | Выберите нужную часть в окне таблицы истинности. Для каждой независимой схемы с выходом доступно до **48 входов** и до **256 строк на страницу**. |
| Сохранить иллюстрацию | Откройте стрелку рядом с «Сохранить» и выберите PNG всей схемы или видимой области. Максимальная сторона — 4096 пикселей. |
| Настроить рабочее место | Меняйте ширину библиотеки и скрывайте боковые панели. В «Настройки → Тема» тёмный режим сочетается с зелёным, синим или серым цветом. |

[Все изменения](CHANGELOG.md) &nbsp; | &nbsp; [Интерфейс в тёмном режиме](docs/images/home-blue-en.png)

## От вентиля до АЛУ

На холсте доступны входы, выходы и восемь типов вентилей — **AND, OR, NOT, NAND, NOR, XOR, XNOR, BUF**. Перетащите мышью пустой участок холста для выделения, нажмите **F** для обзора схемы или **F1** для справки. Для перемещения холста удерживайте среднюю или правую кнопку мыши.

В разделе «Готовые схемы» есть полусумматор, полный сумматор, функция большинства от трёх переменных и мультиплексор 8:1. Выберите пример и нажмите на холст, чтобы вставить редактируемую копию. Два примера АЛУ открываются через меню со стрелкой рядом с «Сохранить».

| Пример | Элементы, включая входы и выходы | Однобитные провода |
|---|---:|---:|
| АЛУ 32 бита | 18 777 | 37 263 |
| АЛУ 64 бита | 73 617 | 146 671 |

АЛУ работают с беззнаковыми двоичными числами. Выберите участок в библиотеке и нажмите на вентиль или провод, чтобы приглушить остальные связи. Для старых схем доступна команда «Упорядочить провода АЛУ». Изменение размещения отменяется через **Ctrl+Z**.

| Код | Операция | Что читать на выходе |
|---|---|---|
| `000` | Сложение | Сумма R и перенос |
| `001` | Вычитание | Разность R и заём |
| `010` | Умножение | Полное произведение HI:R |
| `011` | Целое деление | Частное R и остаток REM |
| `100` | Квадратный корень из A | Целый корень R с округлением вниз и остаток REM |

При делении на ноль срабатывает отдельный флаг. Модель не учитывает задержки и не поддерживает обратные связи, триггеры и память. Для большого АЛУ удобнее экспортировать в PNG увеличенный участок.

## Сборка из исходников

Понадобятся стабильный Rust и средства сборки для вашей ОС. В Windows используйте Visual Studio Build Tools с C++ и Windows SDK либо MinGW-w64. В macOS установите Xcode Command Line Tools. Для Ubuntu и Debian установите зависимости командой

```sh
sudo apt install build-essential pkg-config libx11-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev libxcursor-dev libxi-dev libxrandr-dev xdg-desktop-portal xdg-desktop-portal-gtk
```

Из корня проекта выполните

```sh
cargo build --release --locked
cargo run --release --locked
cargo test --release --locked
```

Исполняемый файл находится в `target/release/`. Команда `cargo run --release --locked --example export_examples` создаёт все шесть схем в `examples/circuits/`. Состояние сборок Windows, Linux и macOS можно проверить в [GitHub Actions](https://github.com/MrDenlol/XOR-112/actions/workflows/build.yml).

## Документация и участие

[Руководство](docs/USER_GUIDE.ru.md) &nbsp; | &nbsp; [Устройство проекта](docs/ARCHITECTURE.md) &nbsp; | &nbsp; [Проверки](docs/TESTING.md) &nbsp; | &nbsp; [Как помочь](CONTRIBUTING.md) &nbsp; | &nbsp; [Сообщить об ошибке](https://github.com/MrDenlol/XOR-112/issues/new/choose)

Проект представлен в [XERJ Corpus Hub](https://hub.xerj.org/contributors/MrDenlol). Лицензия проекта — [MIT](LICENSE). [Лицензии зависимостей](THIRD_PARTY_NOTICES.txt).
