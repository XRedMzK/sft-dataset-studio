-- Independent, rebuildable report storage. No DDL or writes in main.
CREATE TABLE IF NOT EXISTS audit.reports (
    dataset TEXT PRIMARY KEY, summary TEXT NOT NULL
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS audit.records (
    dataset TEXT, id TEXT, seq INTEGER NOT NULL, revision TEXT NOT NULL,
    facts TEXT NOT NULL, digest BLOB, collision INTEGER NOT NULL,
    PRIMARY KEY(dataset,id)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS audit.records_digest ON records(dataset,digest,collision,seq);
CREATE TABLE IF NOT EXISTS audit.findings (
    n INTEGER PRIMARY KEY, dataset TEXT NOT NULL, id TEXT,
    seq INTEGER NOT NULL, code TEXT NOT NULL, category TEXT NOT NULL,
    level TEXT NOT NULL, payload TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS audit.issues_by_example ON findings(dataset,seq,n);
CREATE INDEX IF NOT EXISTS audit.issues_by_id ON findings(dataset,id);
CREATE INDEX IF NOT EXISTS audit.issues_by_level ON findings(dataset,level,seq);
CREATE INDEX IF NOT EXISTS audit.issues_by_category ON findings(dataset,category,seq);
PRAGMA audit.application_id = 1397118038;
PRAGMA audit.user_version = 1;
