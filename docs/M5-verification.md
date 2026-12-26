# Проверка M5 · SFT Dataset Studio 0.6.0

26 декабря 2026 года · MIT · Linux x86-64 · [Руководство](M5.md) · [Совместимость](Adapters.md) · [Анализ потерь](Conversion-profiles.md) · [Версии](Versioning.md)

**216 проверок прошли**. В это число входят 85 тестов Vitest, 128 тестов Rust с настройками по умолчанию и 3 отдельных нагрузочных теста release. Дополнительные сборки без графического интерфейса и повторные измерения в итог повторно не включены. Переход к дальнейшей разработке ожидает проверки владельца.

Основа M4 — `9799450156def52b0b6dd64c8b368090f10f48e5`. Код M5 — `f5cf6933fb1520c1a25b0a8bb7b1c1fea8317bb6` в локальной ветке `milestone/m5-advanced-features`. Документация и снимки интерфейса оформлены отдельным коммитом. Результаты относятся к локальной сборке.

## Как проверяли

Ubuntu 26.04.1 LTS, AMD Ryzen 7 5700X, Rust 1.100.1, Node.js 24.19.0, npm 11.17.0, WebKitGTK 2.52.6. Использованы установленные зависимости проекта и локальные системные библиотеки разработки GTK/WebKitGTK. Для запуска окон на тестовой машине использовались Xvfb, сеанс D-Bus и временные каталоги XDG. Сетевые сервисы, модели и пользовательские корпуса не использовались. Тестовые записи содержат технические заполнители.

| Команда из корня проекта | Результат |
| --- | --- |
| `npm run format:check`, `npm run typecheck`, `npm run build` | Форматирование, TypeScript и сборка Vite прошли |
| `npm test` | 9 файлов, 85 тестов, 3,78 с |
| `npm run test:load` | Две компоновки по 4 096 блоков, 1,92 с |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | Без замечаний |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked --no-default-features` | 52 теста ядра и адаптеров |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked --no-default-features --features sqlite` | 125 тестов, 3 нагрузочных запущены отдельно |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings` | Предупреждений нет |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked` | 128 тестов, 3 нагрузочных запущены отдельно |
| `npm run --silent licenses` | 434 записи Cargo и 257 npm, без пометок REVIEW. Проверено наличие деклараций, перед распространением нужна проверка применимых лицензий и уведомлений |
| `npm run tauri build -- --no-bundle -- --locked` | Linux release успешно создан. Финальный этап Cargo занял 15,85 с с локальным кэшем |

Исполняемый файл `src-tauri/target/release/sft-dataset-studio`, размер 24 484 200 байт. SHA-256 этой сборки — `d590afa010f9a92c5358fcdaee2b6fb142adfdc98c1ff7364226dcef2c68a862`. Установщики, подпись, macOS и Windows не проверялись.

## Покрытие M5

| Сценарий | Проверено |
| --- | --- |
| [Форматы](../src-tauri/tests/formats.rs) | Messages, массивы частей, каналы, параллельные вызовы, роли и результаты, nullable-поля, Prompt/Completion в двух вариантах, Conversations, ShareGPT, ChatML, Custom Mapping, конфликт имён, неизвестные поля, большие числа и дубли ключей во вложенном JSON |
| [Анализ и запись](../src-tauri/tests/conversion.rs) | JSON-массив, BOM, Unicode, точные дроби, выборка, экспорт и повторный импорт в новую базу, повтор ID, повреждённые записи, лимит, несоответствие заголовка, блокировка без согласия, устаревшие ревизии и изменённый файл, запрет записи поверх источника, отмена при записи |
| [Целостность подготовленного результата](../src-tauri/src/database/store/conversion/mod.rs) | Подмена ID в корректном временном JSON после анализа приводит к отказу от публикации и откату транзакции импорта |
| [Шаблоны и версии](../src-tauri/tests/advanced.rs) | Семь структур, связанные вызовы, сохранение, редактирование, удаление, конфликт ревизий, новые ID, перезапуск, переход со схемы 3, защитные триггеры, разделение объектов, разные составы и позиции, восстановление заголовка, истории и порядка, конфликт открытого редактора, откат отмены и пустой корпус |
| [Статистика и метаданные](../src-tauri/tests/advanced.rs) | Среднее, медиана и максимум Unicode, роли и каналы, provenance, Approved и Rejected, инструменты и нарушенные связи, сохранность ревизий, конфликт ключей и перенос чисел без округления. Для ByT5 проверены точные ID, обратное преобразование, специальные ID и повреждённый UTF-8 |
| [Интерфейс](../tests/Advanced.test.tsx) | Обязательное согласие, блокировка, сброс подтверждения, повторное применение настройки, создание шаблона из открытого примера, копирование и редактирование, открытие нового примера, сравнение и подтверждение восстановления, выбор токенизатора и распределения |
| [Регрессия M0–M4](../src-tauri/tests/) | Открытие и миграции SQLite, JSON v1, редактор и автосохранение, менеджер, пакетные операции, обмен Native, дубликаты, диагностики, инкрементальная проверка и отчёты |

## Нагрузка и память

Запуск из каталога `src-tauri` на временных файлах в Linux tmpfs. Первый вызов выполняет все три сценария последовательно, второй изолирует M5 для измерения пика памяти. Для измерения самого процесса теста использовался путь `executable` из `cargo test --no-run --message-format json` для цели `volume` и `/usr/bin/time -v`. Время компиляции исключено.

```bash
cargo test --locked --release --no-default-features --features sqlite \
  --test volume -- --ignored --nocapture --test-threads=1
cargo test --locked --release --no-default-features --features sqlite \
  --test volume -- advanced_hundred_thousand_records --exact --ignored --nocapture
```

[Сценарии](../src-tauri/tests/volume.rs) используют 100 000 примеров, 200 000 ходов и 200 000 блоков. Общий прогон занял 53,25 с. В проверке M3 импорт занял 2,998 с, экспорт 1,657 с, загрузка последней страницы вместе со списком последних примеров 0,006 с. В M4 проверка со сводкой заняла 3,670 с, правка и пересчёт изменений 0,406 с. Оба сценария проверяют отмену с откатом.

**Отдельный прогон M5** занял 29,23 с. Значения времени ниже относятся к отдельным шагам, а VmHWM показывает накопленный пик резидентной памяти процесса к концу шага.

| Операция | Время, с | VmHWM, КиБ |
| --- | ---: | ---: |
| Загрузка исходного Native JSONL в SQLite | 3,021 | 10 184 |
| Отмена пробного анализа при 4 096 записях | 0,164 | 10 440 |
| Преобразование в Messages с расширением и подготовка отчёта | 3,755 | 10 440 |
| Повторная проверка источника и публикация файла | 0,106 | 10 440 |
| Чтение Messages и подготовка Native v1 | 4,309 | 11 592 |
| Импорт в отдельную базу | 3,081 | 13 080 |
| Два экспорта и сравнение каждой строки | 3,324 | 13 080 |
| Статистика с токенизатором ByT5 | 1,893 | 17 088 |
| Первый снимок | 4,673 | 17 108 |
| Второй снимок, сравнение и подсчёт объектов | 4,823 | 17 156 |

- Исходный экспорт Native занял 39 166 803 байта. Messages с полной копией v1 — 68 333 483 байта. После обратного импорта в отдельную базу побайтово совпали заголовок и все 100 000 записей повторных экспортов Native. Проверены и концы файлов. Для обычных внешних форматов без расширения действуют [ограничения профилей](Conversion-profiles.md).
- Получено 2 988 890 токенов ByT5 без специальных токенов. Средняя длина хода — 11,44445 кодовых точки, медиана 9,5, максимум 14. Два одинаковых снимка использовали 100 000 объектов и 200 000 ссылок. Сравнение не нашло изменений.
- Пиковая память процесса Rust по `/proc/self/status` составила 17 156 КиБ, или 16,75 МиБ. GNU time сообщил 17 112 КиБ. В тесте проверяется порог 128 МиБ. Эти значения не включают WebView, файловый кэш и размещённые в tmpfs файлы. Нужен запас дискового пространства под SQLite, подготовленный результат и временную копию при записи. Скорость на физическом накопителе и пиковая память при крупных отдельных записях могут отличаться.
- В ходе разработки первый запрос сравнения с FULL OUTER JOIN занял вместе со вторым снимком 542,079 с. Два прохода с индексом `(version,example)` сократили время того же шага до 4,823 с. Проверка результата и числа сохранённых объектов осталась в нагрузочном тесте.
- В jsdom с 4 096 блоками смонтировано 17 строк. Для одного хода и для 1 024 ходов соответственно получены времена открытия 131/66 мс, навигации 86/37 мс, редактирования 32/20 мс, перемещения с тестовым сохранением 120/84 мс и предпросмотра 398/49 мс. Это тесты виртуализации React. Замеры работы с реальной SQLite приведены отдельно выше.

## Проверка окна release

Окно запускалось в изолированном окружении на копии базы M4 с четырьмя техническими корпусами. Начальная миграция сохранила 100 211 примеров. Проверены светлая и тёмная темы, размеры 1280 × 820 и 640 × 540.

1. В [статистике](screenshots/m5-statistics.png) результат на 100 000 примерах совпал с тестом Rust. В режиме строгой [конвертации](screenshots/m5-conversion.png) экспорт остановился на неизвестном атрибуте текста. С расширением Studio системный диалог сохранил 100 000 строк.
2. Созданы [исходная и производная версии](screenshots/m5-versions.png). После сравнения и восстановления в SQLite сохранились четыре снимка, включая автоматический и восстановленный, 400 000 ссылок и 100 000 объектов.
3. После перезапуска через системный диалог выбран полученный файл. [Предпросмотр](screenshots/m5-import.png) распознал Messages и расширение на всех записях. Импорт создал отдельный корпус с новым ID. Сравнение SQL EXCEPT подтвердило наличие всех исходных примеров, ходов и блоков в копии с учётом замены родительского ID и служебных ревизий.
4. Из [Agentic Trajectory](screenshots/m5-templates.png) создан один пример в копии. Текущий пример сохранён как пользовательский шаблон из шести ходов. Сопоставление `conversations/from/value` сохранилось [после перезапуска](screenshots/m5-formats.png). В итоговой временной базе `quick_check` вернул `ok`, `foreign_key_check` не нашёл нарушений.

## Ограничения

Поддерживаются локальные JSON и JSONL с одной схемой на файл. Для обновления существующего корпуса используйте промежуточный Native и импорт M3. Доступно одно сохранённое Custom Mapping. Лимит записи 8 МиБ включает расширение. При передаче файла с `_studio_v1` получатель видит все исходные атрибуты, включая Thinking. Сторонний редактор может удалить расширение или сделать его несогласованным. Неподдерживаемые диалекты и неоднозначные ссылки требуют ручного решения.

Статистика относится к текстовым блокам, а токенизация к словарю ByT5 без служебной разметки. Сравнение версий показывает позиции, ID, изменение записи и заголовки без построчного сравнения текстов. Удаление корпуса удаляет его историю. Перед обновлением сохраните копию закрытой базы. Тесты не охватывают все платформы или все возможные сочетания внешних схем.

## Изменённые файлы

[Миграция 004 и индексы](SQLite.md#инструменты-m5) · [Граница адаптеров](Adapters.md#преобразование-в-data-core) · [Восстановление](Versioning.md#хранение-и-восстановление)

Статус `A` означает новый файл, `M` — изменение существующего. Список относительно M4 включает документацию, этот отчёт и снимки интерфейса.

```text
M  .github/ISSUE_TEMPLATE/bug.yml
M  CHANGELOG.md
M  CONTRIBUTING.md
M  README.md
A  docs/Adapters.md
A  docs/Conversion-profiles.md
M  docs/English.md
A  docs/M5-verification.md
A  docs/M5.md
M  docs/ROADMAP.md
M  docs/SQLite.md
A  docs/Versioning.md
A  docs/screenshots/m5-conversion.png
A  docs/screenshots/m5-formats.png
A  docs/screenshots/m5-import.png
A  docs/screenshots/m5-statistics.png
A  docs/screenshots/m5-templates.png
A  docs/screenshots/m5-versions.png
M  package-lock.json
M  package.json
M  src-tauri/Cargo.lock
M  src-tauri/Cargo.toml
A  src-tauri/src/commands/advanced.rs
M  src-tauri/src/commands/manager.rs
M  src-tauri/src/commands/mod.rs
A  src-tauri/src/database/004_advanced.sql
M  src-tauri/src/database/migrations.rs
A  src-tauri/src/database/store/conversion/mod.rs
A  src-tauri/src/database/store/conversion/stream.rs
M  src-tauri/src/database/store/exchange.rs
M  src-tauri/src/database/store/mod.rs
M  src-tauri/src/database/store/operations.rs
A  src-tauri/src/database/store/statistics.rs
A  src-tauri/src/database/store/templates.rs
A  src-tauri/src/database/store/versions.rs
A  src-tauri/src/formats/decode.rs
A  src-tauri/src/formats/encode.rs
A  src-tauri/src/formats/loss.rs
A  src-tauri/src/formats/mod.rs
M  src-tauri/src/lib.rs
A  src-tauri/src/templates.rs
A  src-tauri/src/tokenizer.rs
M  src-tauri/src/validator/mod.rs
A  src-tauri/tests/advanced.rs
A  src-tauri/tests/conversion.rs
M  src-tauri/tests/editor.rs
A  src-tauri/tests/formats.rs
M  src-tauri/tests/storage.rs
M  src-tauri/tests/volume.rs
A  src/features/advanced/Advanced.tsx
A  src/features/advanced/Conversion.tsx
A  src/features/advanced/Formats.tsx
A  src/features/advanced/Metrics.tsx
A  src/features/advanced/Statistics.tsx
A  src/features/advanced/Templates.tsx
A  src/features/advanced/Versions.tsx
A  src/features/advanced/advanced.css
M  src/features/datasets/Datasets.tsx
M  src/features/datasets/Forms.tsx
M  src/features/datasets/useManager.ts
M  src/features/editor/TopBar.tsx
M  src/features/editor/Workspace.tsx
A  src/lib/advanced.ts
M  src/lib/datasets.ts
M  src/main.tsx
A  tests/Advanced.test.tsx
```
