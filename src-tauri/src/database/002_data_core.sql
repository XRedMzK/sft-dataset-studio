-- One row per entity. JSON is limited to per-entity extensions and block payloads.
CREATE TABLE datasets (
    id TEXT PRIMARY KEY NOT NULL CHECK (id <> ''),
    schema_version INTEGER NOT NULL CHECK (schema_version = 1),
    name TEXT NOT NULL,
    description TEXT,
    created_at TEXT,
    updated_at TEXT,
    example_count INTEGER CHECK (example_count >= 0),
    tags TEXT CHECK (json_valid(tags) OR tags IS NULL),
    meta TEXT CHECK (json_valid(meta) OR meta IS NULL),
    extra TEXT NOT NULL CHECK (json_valid(extra))
) STRICT;

CREATE TABLE examples (
    sequence INTEGER PRIMARY KEY,
    dataset_id TEXT NOT NULL REFERENCES datasets(id) ON DELETE CASCADE,
    id TEXT NOT NULL CHECK (id <> ''),
    schema_version INTEGER NOT NULL CHECK (schema_version = 1),
    created_at TEXT,
    updated_at TEXT,
    tags TEXT CHECK (json_valid(tags) OR tags IS NULL),
    meta TEXT CHECK (json_valid(meta) OR meta IS NULL),
    extra TEXT NOT NULL CHECK (json_valid(extra)),
    UNIQUE (dataset_id, id)
) STRICT;

CREATE INDEX examples_by_dataset ON examples(dataset_id, sequence);

CREATE TABLE turns (
    dataset_id TEXT NOT NULL,
    example_id TEXT NOT NULL,
    id TEXT NOT NULL CHECK (id <> ''),
    position INTEGER NOT NULL CHECK (position >= 0),
    scope TEXT NOT NULL CHECK (scope IN ('history', 'main')),
    role TEXT CHECK (role <> ''),
    meta TEXT CHECK (json_valid(meta) OR meta IS NULL),
    extra TEXT NOT NULL CHECK (json_valid(extra)),
    PRIMARY KEY (dataset_id, example_id, id),
    UNIQUE (dataset_id, example_id, position),
    FOREIGN KEY (dataset_id, example_id) REFERENCES examples(dataset_id, id) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE TABLE blocks (
    dataset_id TEXT NOT NULL,
    example_id TEXT NOT NULL,
    turn_id TEXT NOT NULL,
    id TEXT NOT NULL CHECK (id <> ''),
    position INTEGER NOT NULL CHECK (position >= 0),
    kind TEXT NOT NULL CHECK (kind <> ''),
    -- Decimal text also accommodates unsigned versions above SQLite's signed range.
    version TEXT NOT NULL CHECK (version GLOB '[1-9]*' AND version NOT GLOB '*[^0-9]*'),
    data TEXT NOT NULL CHECK (json_valid(data)),
    meta TEXT CHECK (json_valid(meta) OR meta IS NULL),
    extra TEXT NOT NULL CHECK (json_valid(extra)),
    PRIMARY KEY (dataset_id, example_id, id),
    UNIQUE (dataset_id, example_id, turn_id, position),
    FOREIGN KEY (dataset_id, example_id, turn_id)
        REFERENCES turns(dataset_id, example_id, id) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;
