CREATE TABLE IF NOT EXISTS family_groups (
    name TEXT PRIMARY KEY NOT NULL,
    family_id TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS family_groups_family ON family_groups(family_id);

CREATE TABLE IF NOT EXISTS audio_assets (
    name TEXT PRIMARY KEY NOT NULL,
    data BLOB NOT NULL
);

CREATE TABLE IF NOT EXISTS words (
    id TEXT PRIMARY KEY NOT NULL,
    word TEXT NOT NULL COLLATE NOCASE,
    pos TEXT NOT NULL COLLATE NOCASE,
    ipa TEXT NOT NULL,
    meaning TEXT NOT NULL,
    usages TEXT NOT NULL DEFAULT '[]',
    keywords TEXT NOT NULL DEFAULT '',
    family_id TEXT,
    audio_file TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE(word, pos)
);
CREATE INDEX IF NOT EXISTS words_family ON words(family_id);
CREATE INDEX IF NOT EXISTS words_audio ON words(audio_file);

CREATE TABLE IF NOT EXISTS examples (
    id TEXT PRIMARY KEY NOT NULL,
    word_id TEXT NOT NULL REFERENCES words(id) ON DELETE CASCADE,
    sentence TEXT NOT NULL,
    translation TEXT,
    usage_id TEXT
);
CREATE INDEX IF NOT EXISTS examples_word ON examples(word_id);
