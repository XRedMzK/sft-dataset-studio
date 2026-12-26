-- Local user templates and append-only manifests. No changes to Studio JSON v1.
CREATE TABLE templates (
    id TEXT PRIMARY KEY NOT NULL, name TEXT NOT NULL, revision TEXT NOT NULL,
    body TEXT NOT NULL CHECK(json_valid(body))
) STRICT;

CREATE TABLE snapshots (
    id TEXT PRIMARY KEY NOT NULL,
    dataset TEXT NOT NULL REFERENCES datasets(id) ON DELETE CASCADE,
    title TEXT NOT NULL, description TEXT NOT NULL, created TEXT NOT NULL,
    source TEXT, header TEXT NOT NULL CHECK(json_valid(header)),
    size INTEGER NOT NULL CHECK(size>=0)
) STRICT;
CREATE INDEX snapshot_list ON snapshots(dataset,created);
CREATE TABLE snapshot_objects (
    digest BLOB PRIMARY KEY CHECK(length(digest)=32),
    body TEXT NOT NULL CHECK(json_valid(body))
) STRICT, WITHOUT ROWID;
-- Insert entries before publishing the parent, in one transaction.
CREATE TABLE snapshot_entries (
    version TEXT NOT NULL REFERENCES snapshots(id) ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED,
    pos INTEGER NOT NULL, example TEXT NOT NULL,
    digest BLOB NOT NULL REFERENCES snapshot_objects(digest),
    PRIMARY KEY(version,pos), UNIQUE(version,example)
) STRICT, WITHOUT ROWID;
CREATE INDEX snapshot_references ON snapshot_entries(digest);
CREATE TRIGGER freeze_header BEFORE UPDATE ON snapshots
BEGIN SELECT RAISE(ABORT,'immutable snapshot'); END;
CREATE TRIGGER freeze_entries BEFORE UPDATE ON snapshot_entries
BEGIN SELECT RAISE(ABORT,'immutable entries'); END;
CREATE TRIGGER freeze_insert BEFORE INSERT ON snapshot_entries
WHEN EXISTS(SELECT 1 FROM snapshots WHERE id=NEW.version)
BEGIN SELECT RAISE(ABORT,'sealed snapshot'); END;
CREATE TRIGGER freeze_objects BEFORE UPDATE ON snapshot_objects
BEGIN SELECT RAISE(ABORT,'immutable content'); END;
CREATE TRIGGER retain_version BEFORE DELETE ON snapshots
WHEN EXISTS(SELECT 1 FROM datasets WHERE id=OLD.dataset)
BEGIN SELECT RAISE(ABORT,'retained snapshot'); END;
CREATE TRIGGER retain_entry BEFORE DELETE ON snapshot_entries
WHEN EXISTS(SELECT 1 FROM snapshots WHERE id=OLD.version)
BEGIN SELECT RAISE(ABORT,'retained entries'); END;
CREATE TRIGGER release_objects AFTER DELETE ON snapshot_entries
BEGIN
    DELETE FROM snapshot_objects WHERE digest=OLD.digest
    AND NOT EXISTS(SELECT 1 FROM snapshot_entries WHERE digest=OLD.digest);
END;
