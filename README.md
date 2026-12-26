![SFT Dataset Studio · Rust · Tauri 2 · React · SQLite](docs/brand/studio.svg)

<p align="center">
  <strong>Настольный редактор многоходовых диалогов для supervised fine-tuning (SFT).</strong>
</p>

<p align="center">
  <a href="https://github.com/XRedMzK/sft-dataset-studio/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/XRedMzK/sft-dataset-studio/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="CHANGELOG.md"><img alt="Studio 0.8.0" src="https://img.shields.io/badge/Studio-0.8.0-167865?labelColor=203039"></a>
  <a href="docs/schema/studio-v1.schema.json"><img alt="JSON Schema v1" src="https://img.shields.io/badge/JSON%20Schema-v1-6554a1?labelColor=203039"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/License-MIT-167865?labelColor=203039"></a>
</p>

<p align="center">
  <a href="#быстрый-старт">Быстрый старт</a> &nbsp;·&nbsp;
  <a href="docs/M7.md">Качество корпуса</a> &nbsp;·&nbsp;
  <a href="docs/M6.md">AI-генерация</a> &nbsp;·&nbsp;
  <a href="docs/M5.md">Инструменты</a> &nbsp;·&nbsp;
  <a href="docs/M4.md">Проверка данных</a> &nbsp;·&nbsp;
  <a href="docs/M3.md">Корпуса и JSONL</a> &nbsp;·&nbsp;
  <a href="docs/M2.md">Редактор</a> &nbsp;·&nbsp;
  <a href="docs/ROADMAP.md">Дорожная карта</a> &nbsp;·&nbsp;
  <a href="docs/English.md">English</a>
</p>

[![Обзор качества корпуса в Studio](docs/screenshots/m7-overview.png)](docs/M7.md)

Соберите диалог по блокам, откройте его в составе корпуса или перенесите выборку между проектами через Native Studio JSONL v1. Данные хранятся на вашем компьютере в SQLite. Для работы редактора не нужны аккаунт, API-ключ или подключение к модели.

**0.8.0 · Dataset Intelligence & Quality Optimization.** Найдите слабые ответы и похожие диалоги, задайте целевые доли навыков и сравните два состояния корпуса. [Руководство M7](docs/M7.md) · [Проверки, точность и нагрузка](docs/M7-verification.md)

Интерфейс на русском языке. Studio отправляет запросы выбранному серверу по команде пользователя. Вызовы инструментов и ответы моделей остаются данными. Приложение не исполняет их и не обучает модели.

## Быстрый старт

Установите Git, [Rust stable](https://rustup.rs/), [Node.js 24](https://nodejs.org/) с npm и [системные зависимости Tauri 2](https://v2.tauri.app/start/prerequisites/). Локальный Tauri CLI устанавливается вместе с зависимостями проекта. SQLite собирается вместе с приложением.

<details>
<summary><strong>Системные пакеты для Ubuntu 24.04 и 26.04</strong></summary>

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libwebkit2gtk-4.1-dev \
  libgtk-3-dev libdbus-1-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev
```

</details>

> [!IMPORTANT]
> **Перед первым запуском 0.8.0** закройте Studio и сохраните копию каталога данных. Первый запуск переведёт `studio.sqlite3` на схему 6. Версии 0.1–0.7 не откроют обновлённый файл. [Подробнее о миграциях](docs/SQLite.md).

```bash
git clone https://github.com/XRedMzK/sft-dataset-studio.git
cd sft-dataset-studio
npm ci
npm run tauri dev
```

Для повторного запуска достаточно `npm run tauri dev` в папке проекта. Команда `npm run dev` открывает только веб-интерфейс Vite без доступа к SQLite.

## Качество корпуса

1. Откройте **Корпуса**, выберите корпус и нажмите **Качество**. Выберите текущее состояние или снимок M5. Для первого анализа можно оставить цели пустыми. Нажмите **Запустить анализ**. Подключение к модели здесь не требуется.
2. Откройте **Слабые примеры** и отфильтруйте их по [категории](docs/Classification.md). Нажмите строку, чтобы увидеть [объяснение каждого балла](docs/Quality-Scoring.md). Проверьте [похожие пары](docs/Similarity-Engine.md) и отклонения от [целевых долей](docs/Dataset-Balance.md).
3. В **Рекомендациях** сохраните своё решение. Это оставит записи без изменений. Для текущей версии выберите группу в **Примерах**. **AI-проверка** запишет оценки отдельно. **В генерацию M6** откроет настройку генерации. Обе отправки требуют предпросмотра и отдельного подтверждения.
4. В **Истории** выберите отчёт A и сравните его с другим отчётом. Изменения статистики корпуса сами по себе не доказывают улучшения модели.

[Разбор примера](docs/screenshots/m7-scores.png) · [Баланс](docs/screenshots/m7-balance.png) · [Оценки модели](docs/screenshots/m7-results.png)

## Генерация и проверка

1. В редакторе нажмите кнопку с искрами или откройте **Корпуса → AI**. В разделе **Модели** добавьте [подключение](docs/AI-Providers.md) к llama.cpp, Ollama, OpenAI-совместимому серверу или HTTP-адресу с контрактом Chat Completions.
2. На вкладке **Генерация** выберите [задачу](docs/Generation-Tasks.md), [шаблон запроса](docs/Prompt-Templates.md) и примеры. Для первого запуска оставьте один пример и один вариант. Задайте лимиты.
3. Нажмите **Предпросмотр запросов**. Проверьте адрес, поля и JSON каждого запроса. Внешний сервис получит эти данные после подтверждения и может списать плату.
4. В **Кандидатах** сравните результат с исходными сообщениями. Проверьте текст и подтвердите добавление. **Журнал** сохраняет варианты и позволяет повторить неудачные запросы.

Thinking Extraction создаёт синтетическое объяснение готового ответа. При принятии Studio добавляет блок с [происхождением](docs/Generation-Provenance.md). Предыдущие объяснения и исходный ответ сохраняются. Answer Regeneration создаёт отдельный пример после подтверждения.

[Предпросмотр передачи](docs/screenshots/m6-preview.png) · [Результат в редакторе](docs/screenshots/m6-accepted.png)

## Конвертация и версии

1. Откройте **Инструменты → Конвертация**. Выберите локальный файл, текущий корпус или выделение. Для загрузки внешнего файла в SQLite выберите **Новый корпус Studio**.
2. Укажите [формат](docs/Adapters.md) и нажмите **Проверить совместимость**. Studio покажет первые записи, возможные потери и причину каждого ограничения. Поля можно сопоставить в **Форматы → Custom Mapping**.
3. Для обратимого переноса используйте Native Studio v1. Для внешнего формата доступно [расширение Studio](docs/Conversion-profiles.md), которое включает полный оригинал, в том числе Thinking и метаданные. Проверьте содержимое перед передачей файла.
4. Перед изменениями сделайте [снимок](docs/Versioning.md). В разделе **Шаблоны** выберите готовую структуру. Чтобы сохранить текущий пример как шаблон, откройте инструменты значком слоёв в редакторе.

| Профили и анализ потерь | Сравнение версий |
| :---: | :---: |
| [![Пример заблокированного экспорта](docs/screenshots/m5-conversion.png)](docs/Conversion-profiles.md) | [![Два снимка одного корпуса](docs/screenshots/m5-versions.png)](docs/Versioning.md) |

## Проверка данных

[![Проверка данных в тёмной теме, замечания и переходы к блокам](docs/screenshots/m4-report.png)](docs/M4.md)

1. В редакторе или на странице корпуса нажмите **Проверка**. Выберите область и [профиль](docs/Validation-profiles.md). Нажмите **Проверить**.
2. Отфильтруйте замечания по уровню и категории или найдите [код](docs/Validation-codes.md). Нажмите **Открыть** для перехода к указанному блоку. Все правки вносятся вручную.
3. Вернитесь в раздел и нажмите **Проверить изменения**. Studio обновит прежний отчёт, включая обе стороны совпадений. **Сводка** покажет распределения и происхождение Thinking.

[Руководство M4](docs/M4.md) · [Пример проверки выделения](docs/screenshots/m4-selection.png) · [Проверки и память](docs/M4-verification.md)

## Работа с корпусами

[![Корпус с фильтрами и постраничной навигацией](docs/screenshots/m3-workspace.png)](docs/M3.md)

1. Откройте **Корпуса** в верхней панели. Создайте пустой корпус или выберите **Импорт JSONL**. [Руководство M3](docs/M3.md) содержит минимальный файл и правила обработки повторов.
2. Нажмите название корпуса. Введите текст или ID, точный тег либо фрагмент метаданных и нажмите **Найти**. Чтобы отредактировать пример, откройте его строку.
3. Отметьте нужные строки или выберите все совпадения. В **Действиях** проверьте предварительный просмотр. **Экспорт** запишет весь корпус или выделение.
4. Для поиска точных совпадений и просмотра статистики снимите выделение. Удаление копий требует выбора сохраняемой записи и подтверждения.

| Локальная библиотека | Потоковый импорт |
| :---: | :---: |
| [![Карточки корпусов](docs/screenshots/m3-library.png)](docs/screenshots/m3-library.png) | [![Импорт и отмена](docs/screenshots/m3-import.png)](docs/screenshots/m3-import.png) |

## Первый пример

[![Визуальный редактор с аргументами и результатом вызова инструмента](docs/screenshots/m2-tool-call.png)](docs/screenshots/m2-tool-call.png)

1. В пустой базе Studio создаст корпус «Мои примеры» и откроет чистый пример. Выберите **User** и введите текст.
2. Нажмите <kbd>Ctrl</kbd> + <kbd>B</kbd>, добавьте **Assistant** и заполните ответ. Перетащите блок за точки слева, если нужно изменить порядок.
3. Откройте весь пример через <kbd>Ctrl</kbd> + <kbd>J</kbd>. Кнопка **Копировать JSON** скопирует внутреннюю запись v1.
4. Дождитесь пометки **Сохранено** или нажмите <kbd>Ctrl</kbd> + <kbd>S</kbd>. При следующем запуске Studio откроет последний выбранный пример.

[Все сочетания клавиш](docs/M2.md#горячие-клавиши) · [Снимки интерфейса](docs/M2-verification.md#снимки-релизного-окна)

## Что можно редактировать

| Раздел | Возможности |
| --- | --- |
| **Структура** | Разделяйте историю и основной диалог, меняйте роли ходов, переносите и дублируйте блоки. Контекст и сводки хранятся отдельно. |
| **Thinking** | В одном ответе может быть несколько каналов. У каждого блока своё происхождение. Для синтетического объяснения видны модель, параметры генерации и статус проверки. |
| **Инструменты** | Проверяйте синтаксис JSON-аргументов, добавляйте схему и переходите к результату по `call_id`, даже если ответы пришли в другом порядке. |
| **Расширения** | Неизвестный тип блока можно открыть и отредактировать как JSON. Дополнительные поля, порядок блоков и точные числа сохраняются. |

| Происхождение Thinking | Предпросмотр JSON |
| :---: | :---: |
| [![Параметры синтетического блока Thinking](docs/screenshots/m2-thinking.png)](docs/screenshots/m2-thinking.png) | [![Внутреннее представление примера в JSON](docs/screenshots/m2-preview.png)](docs/screenshots/m2-preview.png) |

### Где хранятся правки

Studio записывает изменения после паузы в 650 мс. Если другая копия программы успела изменить пример, редактор предложит сохранить правки отдельно или загрузить новую версию. Отмена и повтор доступны для 100 операций в текущем примере до его закрытия.

В Linux файл базы по умолчанию находится в `~/.local/share/studio.sftdataset.app/studio.sqlite3`. При заданном `XDG_DATA_HOME` приложение использует его вместо `~/.local/share`. Если база повреждена или её версия не поддерживается, Studio покажет ошибку и оставит файл на месте. Последний завершённый отчёт каждого корпуса хранится отдельно в `validation.sqlite3` рядом с основной базой.

## Разработка

[Ядро на Rust](src-tauri/src/core/) описывает **Dataset → Example → Turn → Block**. Роль и область принадлежат ходу. Тип и версия блока определяют содержимое `data`. Внутренний [JSON v1](docs/schema/studio-v1.schema.json) не зависит от формата экспорта. [Редактор на React и TypeScript](src/features/editor/) работает с одним примером через команды Tauri.

| Этап | Результат | Проверка |
| --- | --- | --- |
| [M0 · Project Foundation](docs/M0.md) | Оболочка приложения и диагностика хранилища | [Окружение и сборка](docs/M0-verification.md) |
| [M1 · Data Core](docs/M1.md) | Модель, SQLite, миграции и [пример записи](docs/schema/example-extended.json) | [Проверки ядра](docs/M1-verification.md) |
| [M2 · Visual Editor](docs/M2.md) | Визуальный редактор 0.3.0 | [116 тестов и проверка на 4096 блоках](docs/M2-verification.md) |
| [M3 · Dataset Manager](docs/M3.md) | Работа с корпусами и обмен Native Studio JSONL v1, 0.4.0 | [Проверки, нагрузка и память](docs/M3-verification.md) |
| [M4 · Validation Engine](docs/M4.md) | Проверки качества, сводка и отчёты, 0.5.0 | [Тесты, сборка и ограничения](docs/M4-verification.md) |
| [M5 · Advanced Features](docs/M5.md) | Форматы, конвертация, статистика, шаблоны, версии и метаданные, 0.6.0 | [Тесты, скорость и память](docs/M5-verification.md) |
| [M6 · AI-Assisted Dataset Generation](docs/M6.md) | Модели, промпты, очередь, кандидаты и журнал, 0.7.0 | [Тесты и ограничения](docs/M6-verification.md) |
| [M7 · Dataset Intelligence & Quality Optimization](docs/M7.md) | Анализ, оценки, сходство, баланс, рекомендации и сравнение версий, 0.8.0 | [Точность и нагрузка](docs/M7-verification.md) |

[M7 готов к проверке](docs/M7-verification.md). [Критерии M0–M7](docs/ROADMAP.md) · [GitHub Milestones](https://github.com/XRedMzK/sft-dataset-studio/milestones) · [История версий](CHANGELOG.md)

<details>
<summary><strong>Проверить Data Core без графической среды</strong></summary>

Для первой команды достаточно Rust stable и системного компоновщика. Вторая подключает SQLite и требует компилятора C. Node.js, Tauri и WebKitGTK для этих проверок не нужны.

```bash
cargo test --manifest-path src-tauri/Cargo.toml --locked --no-default-features
cargo test --manifest-path src-tauri/Cargo.toml --locked --no-default-features --features sqlite
```

[Пример в памяти](src-tauri/src/lib.rs) и [пример с SQLite](src-tauri/src/database/store/mod.rs) выполняются в тестах документации.

</details>

<details>
<summary><strong>Собрать исполняемый файл без установщика</strong></summary>

После `npm ci` выполните команду из корня проекта.

```bash
npm run tauri build -- --no-bundle -- --locked
```

На Linux приложение появится в `src-tauri/target/release/sft-dataset-studio`.

</details>

## Участие в проекте

[Сообщить об ошибке](https://github.com/XRedMzK/sft-dataset-studio/issues/new?template=bug.yml) · [Предложить функцию](https://github.com/XRedMzK/sft-dataset-studio/issues/new?template=feature.yml) · [Подготовить pull request](CONTRIBUTING.md)

Для воспроизведения ошибки используйте вымышленный пример. Перед отправкой удалите из снимков и журналов личные данные, ключи и содержимое рабочих корпусов.

Код SFT Dataset Studio распространяется по [лицензии MIT](LICENSE). Условия сторонних компонентов указаны в их пакетах.
