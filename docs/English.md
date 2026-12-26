![SFT Dataset Studio · Rust · Tauri 2 · React · SQLite](brand/studio.svg)

<p align="center">
  <strong>A local desktop editor for multi-turn supervised fine-tuning datasets.</strong>
</p>

<p align="center">
  <a href="https://github.com/XRedMzK/sft-dataset-studio/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/XRedMzK/sft-dataset-studio/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="../CHANGELOG.md"><img alt="Studio 0.8.0" src="https://img.shields.io/badge/Studio-0.8.0-167865?labelColor=203039"></a>
  <a href="schema/studio-v1.schema.json"><img alt="JSON Schema v1" src="https://img.shields.io/badge/JSON%20Schema-v1-6554a1?labelColor=203039"></a>
  <a href="../LICENSE"><img alt="MIT" src="https://img.shields.io/badge/License-MIT-167865?labelColor=203039"></a>
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> &nbsp;·&nbsp;
  <a href="M7.md">Quality analysis (RU)</a> &nbsp;·&nbsp;
  <a href="M6.md">AI generation (RU)</a> &nbsp;·&nbsp;
  <a href="M5.md">Advanced features (RU)</a> &nbsp;·&nbsp;
  <a href="M4.md">Validation (RU)</a> &nbsp;·&nbsp;
  <a href="M3.md">Datasets and JSONL (RU)</a> &nbsp;·&nbsp;
  <a href="M2.md">Editor guide (RU)</a> &nbsp;·&nbsp;
  <a href="ROADMAP.md">Roadmap (RU)</a> &nbsp;·&nbsp;
  <a href="../README.md">Русский</a>
</p>

[![The three-pane editor showing a tool call, its JSON arguments, linked result and properties.](screenshots/m2-tool-call.png)](screenshots/m2-tool-call.png)

**SFT Dataset Studio 0.8.0** lets you manage multiple datasets, edit conversations block by block and exchange full datasets or selections as Native Studio JSONL v1. Data stays in local SQLite files. The editor works offline and needs no account or model API key.

The current desktop UI is in Russian. You can run the editor from source on Linux. Tool calls and results are inert records. Studio never executes tool calls or model output and does not train models. The internal JSON format remains at v1. The most recent completed M4 validation report for each dataset lives in a separate `validation.sqlite3` file.

## Dataset intelligence and quality

Open a dataset via **Корпуса → Качество** and select **Запустить анализ**. Inspect the current dataset or a saved M5 snapshot offline. Set optional targets, review the evidence for each score, browse similar pairs and compare reports in **История**. Scores and language guesses are heuristics. Changes in dataset statistics alone cannot establish model improvement.

Accepting a recommendation records a decision. For the live dataset you can send a selected group to M6 or run an optional AI review, classification or embedding search after preview and consent. Reviews and excerpts remain in dedicated tables in the local database. No source text is automatically edited or removed.

[Guide (RU)](M7.md) · [Verification and limitations (RU)](M7-verification.md) · [Dashboard](screenshots/m7-overview.png)

## AI-assisted dataset generation

Use the sparkles button or **Корпуса → AI**. Add one or more connections in **Модели**. Studio supports OpenAI-compatible Chat Completions, llama.cpp, Ollama and custom Chat Completions URLs. Keys use the OS credential store when available and otherwise stay in memory for the session.

**Генерация** previews outgoing JSON and requires confirmation. Check which server will receive the selected contents. Paid requests may incur charges. Set a request cap and an optional estimated USD budget. **Кандидаты** lets you compare, edit, reject or explicitly accept a candidate. Thinking Extraction adds a synthetic explanation of a known answer. Answer Regeneration creates a separate example. Review and retry unfinished items via **Журнал**. The local journal contains source text. Deleting a dataset removes its runs.

[Guide (RU)](M6.md) · [Verification and limitations (RU)](M6-verification.md) · [Request preview](screenshots/m6-preview.png) · [Candidate review](screenshots/m6-review.png)

## Advanced features

Open **Корпуса → Инструменты** or the layers icon in the editor. **Конвертация** previews local JSONL and JSON files, the current dataset or a selection. Use **Новый корпус Studio** to import into a separate dataset. [Profiles](Conversion-profiles.md) include Hugging Face Messages, Conversations, Prompt/Completion, structured Text, ShareGPT and a saved custom mapping. Compatibility varies by schema. The optional `_studio_v1` extension carries all original blocks and metadata, including Thinking. Review those fields before sharing a file.

**Шаблоны** includes seven built-in structures and editable user copies. **Статистика** computes Unicode length, role and provenance distributions, tool links and optional raw ByT5 token counts. **Версии** compares immutable snapshots and backs up the current state before restoring. Deleting a dataset also deletes its version history. See the [M5 verification report](M5-verification.md).

## Validation

Use **Проверка** in the editor or dataset workspace. Choose the active example, a selection or the whole dataset and a General, Reasoning, Agentic or Custom profile. Filter findings by severity or category and use **Открыть** to inspect a block. After manual edits, **Проверить изменения** reuses unchanged revisions and refreshes duplicate groups. The JSON and CSV buttons export the complete report. Validation leaves the source records unchanged.

[![Validation dashboard, grouped issues and paths for a selection](screenshots/m4-selection.png)](M4.md)

## Quick start

Install Git, [stable Rust](https://rustup.rs/), [Node.js 24 with npm](https://nodejs.org/) and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/). The project includes the Tauri CLI as a development dependency and builds SQLite with the app.

<details>
<summary><strong>Ubuntu 24.04 and 26.04 system packages</strong></summary>

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libwebkit2gtk-4.1-dev \
  libgtk-3-dev libdbus-1-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev
```

</details>

> [!IMPORTANT]
> **Before launching 0.8.0**, close Studio and back up the application data directory. Studio migrates `studio.sqlite3` to schema 6. Versions 0.1 through 0.7 cannot open the migrated file.

```bash
git clone https://github.com/XRedMzK/sft-dataset-studio.git
cd sft-dataset-studio
npm ci
npm run tauri dev
```

For subsequent launches use `npm run tauri dev`. Running Vite alone with `npm run dev` leaves the desktop bridge and database unavailable.

## Working with datasets

[![Dataset workspace with filters, paged rows, tags and export controls](screenshots/m3-workspace.png)](screenshots/m3-workspace.png)

1. Open **Корпуса**. Choose **Новый корпус** to create an empty dataset or **Импорт JSONL** to inspect a file. Use one v1 dataset header followed by one v1 example per physical line. The limit is 8 MiB per line. Conflicts default to **Skip**.
2. Click a dataset name to search by text or ID, filter by tag and metadata, or open a row in the editor. SQLite returns 50 summaries at a time.
3. Select rows across pages. Choose **Действия** to preview changes or **Экспорт** to save the selection or the entire dataset. Clear the selection to see **Статистика** and **Дубликаты**.
4. Duplicate detection checks complete ordered content. Review the JSON, choose which record to keep and confirm before deleting any copies.

The [dataset guide](M3.md) documents exact matching, conflict policies, rollback and format limits. See [adapter compatibility](Adapters.md) for external formats.

## Your first example

1. Studio creates a local dataset and opens a blank example on first launch. Choose **User** and enter a message.
2. Press <kbd>Ctrl</kbd> + <kbd>B</kbd> to add an **Assistant** block. Use the handles on the left to move blocks or entire turns.
3. Press <kbd>Ctrl</kbd> + <kbd>J</kbd> to inspect the full example. **Копировать JSON** copies the internal JSON v1 record.
4. Wait for **Сохранено** (saved), or press <kbd>Ctrl</kbd> + <kbd>S</kbd> to save immediately. Create another example with <kbd>Ctrl</kbd> + <kbd>N</kbd>.

| Thinking provenance | Full example preview |
| :---: | :---: |
| [![Generation metadata for a synthetic block](screenshots/m2-thinking.png)](screenshots/m2-thinking.png) | [![Read-only JSON preview](screenshots/m2-preview.png)](screenshots/m2-preview.png) |

### Editing and storage

- **Conversations.** Keep history, context, summaries and the current conversation separate. Edit metadata at the example, turn or block level.
- **Thinking.** Use multiple blocks per turn. Record whether each came from the original response, a manual edit or a separate synthetic explanation. Inspect the generator, parameters and review status for synthetic blocks.
- **Tools.** Format JSON arguments and jump between calls and results by `call_id`, including results received out of order.
- **Extensions.** Edit the JSON data of an unrecognized block while retaining its type, version and extra fields. The editor preserves numeric precision.
- **Recovery.** Studio saves after 650 ms of inactivity. If another window has written a newer revision, you can save a separate copy or reload from disk. Undo and redo cover up to 100 operations in the current editing session.

On Linux, the default database is `~/.local/share/studio.sftdataset.app/studio.sqlite3`. If set, `XDG_DATA_HOME` replaces `~/.local/share`. The app reopens the last selected example at startup.

## Development

The [Rust core](../src-tauri/src/core/) models **Dataset → Example → Turn → Block**. Each turn owns its role and scope, and every block has a kind, version and data. The [internal JSON schema](schema/studio-v1.schema.json) is independent of model providers and export formats. See the [example record](schema/example-extended.json) and [React editor](../src/features/editor/).

Run the core tests without Tauri, Node.js or a desktop environment. The SQLite configuration also needs a C compiler.

```bash
cargo test --manifest-path src-tauri/Cargo.toml --locked --no-default-features
cargo test --manifest-path src-tauri/Cargo.toml --locked --no-default-features --features sqlite
```

With desktop prerequisites and npm dependencies installed, run the full tests and build a release executable.

```bash
npm test
cargo test --manifest-path src-tauri/Cargo.toml --locked
npm run tauri build -- --no-bundle -- --locked
```

On Linux the binary is `src-tauri/target/release/sft-dataset-studio`. The [M2 report](M2-verification.md) covers 116 tests and two layouts with 4,096 blocks each. The [M3 report](M3-verification.md) includes a 100,000-example import and export, memory measurements and cancellation checks. The [M4 report](M4-verification.md) covers 100,000 validation findings, incremental scans and JSON and CSV export. [GitHub milestones](https://github.com/XRedMzK/sft-dataset-studio/milestones) track the roadmap.

[Report a bug](https://github.com/XRedMzK/sft-dataset-studio/issues/new?template=bug.yml) · [Request a feature](https://github.com/XRedMzK/sft-dataset-studio/issues/new?template=feature.yml) · [Contributing (RU)](../CONTRIBUTING.md) · [MIT license](../LICENSE)

Use fictional examples in public reports. Remove private data, credentials and real datasets from screenshots and logs.
