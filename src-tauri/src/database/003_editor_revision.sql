-- Storage-only compare-and-swap token, independent of user-supplied timestamps.
ALTER TABLE examples ADD COLUMN revision TEXT NOT NULL DEFAULT '';
UPDATE examples SET revision = lower(hex(randomblob(16)));

CREATE TRIGGER examples_revision_insert AFTER INSERT ON examples
BEGIN
    UPDATE examples SET revision = lower(hex(randomblob(16))) WHERE sequence = NEW.sequence;
END;

-- The M1 store updates the header and all children in one transaction.
-- Updating just the token does not fire this trigger recursively.
CREATE TRIGGER examples_revision_update
AFTER UPDATE OF updated_at, tags, meta, extra ON examples
BEGIN
    UPDATE examples SET revision = lower(hex(randomblob(16))) WHERE sequence = NEW.sequence;
END;
