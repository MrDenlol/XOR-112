# XOR-112 2.1.0

## Русский

- Исправлен скачок схемы при скрытии и возврате боковых панелей.
- Добавлено переподключение существующих проводов с выбором нового источника или приёмника, отменой через Esc и возвратом через Ctrl+Z.
- Таблицы истинности поддерживают до 24 входов вместо 8; просмотр и копирование по 256 строк на странице.
- Соединения АЛУ 32/64 стали читаемее: подписанные короткие подключения, полный список получателей, выделение одного полного провода и переход к его концам.
- Оптимизированы отрисовка АЛУ и обработка мыши. В одинаковом автоматическом тесте интерфейса время кадра снизилось с 38 до 5–6 мс для АЛУ 32 бит и с 181–208 до 19–20 мс для АЛУ 64 бит. Это замер обработки интерфейса, не гарантия FPS на другом компьютере.
- Все вентили и соединения остаются редактируемыми. Формат `.binary`, языки и темы сохранены.

Для Windows распакуйте ZIP и запустите `xor-112.exe`. В архив включены шесть примеров и документация. Главная страница репозитория и обе версии README оставлены без изменений.

## English

- Fixed canvas jumps when hiding or restoring either sidebar.
- Added existing-wire reconnection, including source/destination selection, Escape cancellation and undo/redo.
- Truth tables support up to 24 inputs instead of 8, with 256-row pages and page copying.
- Readable 32/64-bit ALU wiring: labeled stubs, complete connection lists, single-wire tracing and endpoint navigation.
- Optimized ALU rendering and pointer handling. In the same automated UI workload, frame processing fell from 38 to 5–6 ms for 32-bit and from 181–208 to 19–20 ms for 64-bit ALUs. These are UI processing measurements, not guaranteed native-window FPS.
- Gates and wires remain editable; `.binary` compatibility, languages and themes are preserved.

On Windows, extract the ZIP and run `xor-112.exe`. Six example circuits and documentation are included. Both repository READMEs and the repository landing-page assets are unchanged.
