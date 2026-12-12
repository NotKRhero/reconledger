PRAGMA foreign_keys = ON;

CREATE TABLE targets (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL UNIQUE,
    scope       TEXT NOT NULL DEFAULT '',
    notes       TEXT NOT NULL DEFAULT '',
    created_at  TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE subdomains (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    target_id   INTEGER NOT NULL REFERENCES targets(id) ON DELETE CASCADE,
    host        TEXT NOT NULL,
    source      TEXT NOT NULL DEFAULT '',
    alive       INTEGER NOT NULL DEFAULT 0,
    tech        TEXT NOT NULL DEFAULT '[]',
    first_seen  TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(target_id, host)
);
CREATE INDEX idx_sub_target ON subdomains(target_id);

CREATE TABLE endpoints (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    target_id      INTEGER NOT NULL REFERENCES targets(id) ON DELETE CASCADE,
    subdomain_id   INTEGER REFERENCES subdomains(id) ON DELETE SET NULL,
    url            TEXT NOT NULL,
    method         TEXT NOT NULL DEFAULT 'GET',
    status         INTEGER,
    content_length INTEGER,
    first_seen     TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(target_id, url, method)
);
CREATE INDEX idx_ep_target ON endpoints(target_id);

CREATE TABLE params (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    endpoint_id  INTEGER NOT NULL REFERENCES endpoints(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    kind         TEXT NOT NULL DEFAULT 'query',
    sample       TEXT NOT NULL DEFAULT '',
    UNIQUE(endpoint_id, name, kind)
);

CREATE TABLE notes (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    target_id   INTEGER NOT NULL REFERENCES targets(id) ON DELETE CASCADE,
    title       TEXT NOT NULL DEFAULT '',
    body_md     TEXT NOT NULL DEFAULT '',
    created_at  TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at  TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE http_raw (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    target_id    INTEGER NOT NULL REFERENCES targets(id) ON DELETE CASCADE,
    endpoint_id  INTEGER REFERENCES endpoints(id) ON DELETE CASCADE,
    request      BLOB NOT NULL,
    response     BLOB NOT NULL,
    captured_at  TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE screenshots (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    target_id    INTEGER NOT NULL REFERENCES targets(id) ON DELETE CASCADE,
    url          TEXT NOT NULL,
    image_png    BLOB NOT NULL,
    captured_at  TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE findings (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    target_id   INTEGER NOT NULL REFERENCES targets(id) ON DELETE CASCADE,
    title       TEXT NOT NULL,
    severity    TEXT NOT NULL DEFAULT 'info',
    cvss        REAL,
    status      TEXT NOT NULL DEFAULT 'open',
    body_md     TEXT NOT NULL DEFAULT '',
    created_at  TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX idx_find_target ON findings(target_id);
