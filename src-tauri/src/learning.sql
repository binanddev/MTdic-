ALTER TABLE words ADD COLUMN note TEXT NOT NULL DEFAULT '';
ALTER TABLE words ADD COLUMN lookup_count INTEGER NOT NULL DEFAULT 0;
ALTER TABLE words ADD COLUMN suggestions_enabled INTEGER NOT NULL DEFAULT 1;

CREATE TABLE study_suggestions (
    batch_id TEXT NOT NULL,
    word_id TEXT NOT NULL REFERENCES words(id) ON DELETE CASCADE,
    suggested_at INTEGER NOT NULL,
    position INTEGER NOT NULL,
    PRIMARY KEY (batch_id, word_id)
);
CREATE INDEX suggestions_word_time ON study_suggestions(word_id, suggested_at);
CREATE INDEX suggestions_time ON study_suggestions(suggested_at);
