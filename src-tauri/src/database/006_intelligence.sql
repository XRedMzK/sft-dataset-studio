-- Report rows are kept across example edits. Only deleting a dataset cascades.
CREATE TABLE quality_runs (
    id TEXT PRIMARY KEY NOT NULL,
    dataset TEXT NOT NULL REFERENCES datasets(id) ON DELETE CASCADE,
    snapshot TEXT, title TEXT NOT NULL, created TEXT NOT NULL,
    settings TEXT NOT NULL CHECK(json_valid(settings)),
    summary TEXT NOT NULL CHECK(json_valid(summary))
) STRICT;
CREATE INDEX quality_history ON quality_runs(dataset,created);
CREATE TABLE quality_rows (
    id INTEGER PRIMARY KEY,
    run TEXT NOT NULL REFERENCES quality_runs(id) ON DELETE CASCADE,
    example TEXT NOT NULL, revision TEXT, category TEXT NOT NULL, task TEXT NOT NULL,
    complexity TEXT NOT NULL, length TEXT NOT NULL, thinking INTEGER NOT NULL,
    multi INTEGER NOT NULL, agent INTEGER NOT NULL, calls INTEGER NOT NULL,
    pending INTEGER NOT NULL, errors INTEGER NOT NULL, score INTEGER NOT NULL,
    weak INTEGER NOT NULL, repeated INTEGER NOT NULL DEFAULT 0, preview TEXT NOT NULL,
    evidence TEXT NOT NULL CHECK(json_valid(evidence)), UNIQUE(run,example)
) STRICT;
CREATE INDEX quality_filter ON quality_rows(run,category,weak);
CREATE INDEX quality_order ON quality_rows(run,score);
CREATE TABLE quality_decisions (
    run TEXT NOT NULL REFERENCES quality_runs(id) ON DELETE CASCADE,
    code TEXT NOT NULL, decision TEXT NOT NULL CHECK(decision IN ('accepted','rejected')),
    updated TEXT NOT NULL, PRIMARY KEY(run,code)
) STRICT;
CREATE TABLE quality_reviews (
    id TEXT PRIMARY KEY NOT NULL, run TEXT NOT NULL REFERENCES quality_runs(id) ON DELETE CASCADE,
    created TEXT NOT NULL, task TEXT NOT NULL, provider TEXT NOT NULL, model TEXT NOT NULL,
    config TEXT NOT NULL CHECK(json_valid(config)), status TEXT NOT NULL, total INTEGER NOT NULL
) STRICT;
CREATE INDEX quality_reviews_history ON quality_reviews(run,created);
CREATE TABLE quality_results (
    review TEXT NOT NULL REFERENCES quality_reviews(id) ON DELETE CASCADE,
    example TEXT NOT NULL, created TEXT NOT NULL, digest TEXT NOT NULL,
    result TEXT CHECK(result IS NULL OR json_valid(result)), error TEXT,
    PRIMARY KEY(review,example)
) STRICT;
CREATE TABLE quality_pairs (
    run TEXT NOT NULL REFERENCES quality_runs(id) ON DELETE CASCADE,
    a INTEGER NOT NULL REFERENCES quality_rows(id) ON DELETE CASCADE,
    b INTEGER NOT NULL REFERENCES quality_rows(id) ON DELETE CASCADE,
    method TEXT NOT NULL, field TEXT NOT NULL, similarity REAL NOT NULL,
    review TEXT REFERENCES quality_reviews(id) ON DELETE CASCADE, CHECK(a<b)
) STRICT;
CREATE INDEX quality_pairs_run ON quality_pairs(run,method,field);
CREATE INDEX quality_pairs_a ON quality_pairs(a);
CREATE INDEX quality_pairs_b ON quality_pairs(b);
CREATE INDEX quality_pairs_review ON quality_pairs(review);
