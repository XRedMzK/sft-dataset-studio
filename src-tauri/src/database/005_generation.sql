-- Generation is opt-in. Only an explicit review transaction touches an example.
CREATE TABLE ai_providers (
    id TEXT PRIMARY KEY NOT NULL,
    config TEXT NOT NULL CHECK(json_valid(config)),
    slot TEXT,
    credential TEXT CHECK (credential IS NULL OR credential IN ('vault','session'))
) STRICT;
CREATE TABLE ai_prompts (
    id TEXT NOT NULL,
    version INTEGER NOT NULL CHECK(version > 0),
    template TEXT NOT NULL CHECK(json_valid(template)),
    PRIMARY KEY(id, version)
) STRICT;
CREATE TRIGGER freeze_prompt BEFORE UPDATE ON ai_prompts BEGIN
    SELECT RAISE(ABORT,'immutable prompt');
END;
CREATE TRIGGER retain_prompt BEFORE DELETE ON ai_prompts BEGIN
    SELECT RAISE(ABORT,'immutable prompt');
END;
CREATE TABLE ai_runs (
    id TEXT PRIMARY KEY NOT NULL,
    dataset TEXT NOT NULL REFERENCES datasets(id) ON DELETE CASCADE,
    started TEXT NOT NULL,
    finished TEXT,
    status TEXT NOT NULL CHECK(status IN ('running','completed','partial','cancelled','stopped','interrupted','budget')),
    config TEXT NOT NULL CHECK(json_valid(config)),
    total INTEGER NOT NULL,
    examples INTEGER NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX ai_runs_dataset ON ai_runs(dataset,started);
CREATE TABLE ai_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run TEXT NOT NULL REFERENCES ai_runs(id) ON DELETE CASCADE,
    example TEXT NOT NULL,
    revision TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'queued' CHECK(state IN ('queued','failed','pending','rejected','approved')),
    error TEXT,
    attempts INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER,
    generated_at TEXT,
    input TEXT CHECK(input IS NULL OR json_valid(input)),
    result TEXT CHECK(result IS NULL OR json_valid(result)),
    edited TEXT,
    edit_version INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX ai_queue ON ai_items(run,state,id);
CREATE INDEX ai_sources ON ai_items(run,example);
