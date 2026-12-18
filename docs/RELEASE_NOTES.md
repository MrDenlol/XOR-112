## Русский

В XOR-112 2.4.0 можно собрать фрагмент схемы один раз, сохранить его в своей библиотеке и использовать в других проектах.

- Выделяйте элементы рамкой и перемещайте, копируйте или дублируйте их вместе с внутренними проводами.
- Импортируйте файлы `.binary` в «Пользовательские схемы». Перетаскивайте, переименовывайте и удаляйте записи.
- Перемещайте участки провода мышью. Ctrl + щелчок делит участок, а команда «Автоматическая форма провода» возвращает автоматическую прокладку.
- Переключайте таблицы истинности независимых схем на одном холсте. Поддерживается до 48 входов на таблицу и до 256 строк на страницу.
- В АЛУ на 32 и 64 бита видны полные маршруты проводов. Выделение помогает проследить сигнал, а повторное использование геометрии ускоряет отрисовку.
- Экспортируйте всю схему или видимую область в PNG через стрелку рядом с «Сохранить». Для редактирования по-прежнему используйте `.binary`.
- Включайте тёмное оформление в разделе «Настройки → Тема» с любым из трёх цветов. Исправлены контуры вентилей и индикатор «Рамки элементов».

**Windows x64** — распакуйте `XOR-112-v2.4.0-windows-x64.zip` и запустите `xor-112.exe`. В архиве шесть примеров. Контрольная сумма находится в `SHA256SUMS.txt`.

## English

XOR-112 2.4.0 lets you build a circuit once, keep it in your library and reuse it across projects.

- Drag a selection box to move, copy or duplicate a group with its internal wires.
- Import `.binary` files into Custom circuits. Drag to reorder entries, rename them or remove them.
- Drag wire segments, Ctrl-click to split a segment or choose Reset wire routing to restore automatic routing.
- Switch between truth tables for disconnected circuits on the same canvas. Each table supports up to 48 inputs and 256 rows per page.
- Trace complete wire paths in both expanded ALUs. Selection isolates a signal and cached geometry speeds up rendering.
- Export the entire circuit or the visible area as PNG from the arrow beside Save. Keep the `.binary` file for editing.
- Choose Dark mode alongside any of the three colors in Settings → Theme. Gate outlines and the Element frames indicator have also been corrected.

**Windows x64** — extract `XOR-112-v2.4.0-windows-x64.zip` and run `xor-112.exe`. The archive contains six examples. Check the download against `SHA256SUMS.txt`.
