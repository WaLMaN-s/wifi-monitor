-- 0004_rules_settings.sql: Kategori, aturan domain, blocklist, jadwal, settings, admin
CREATE TABLE IF NOT EXISTS categories (
    id TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    is_monitored INTEGER NOT NULL DEFAULT 1,
    notify_dashboard INTEGER NOT NULL DEFAULT 0,
    notify_telegram INTEGER NOT NULL DEFAULT 0,
    is_blocked INTEGER NOT NULL DEFAULT 0,
    color TEXT NOT NULL DEFAULT '#64748b'
);

INSERT OR IGNORE INTO categories (id, display_name, is_monitored, notify_dashboard, notify_telegram, is_blocked, color) VALUES
    ('pornografi', 'Pornografi', 1, 1, 1, 0, '#ef4444'),
    ('judi_online', 'Judi Online', 1, 1, 1, 0, '#f97316'),
    ('malware_phishing', 'Malware & Phishing', 1, 1, 1, 0, '#dc2626'),
    ('sosmed', 'Media Sosial', 1, 0, 0, 0, '#3b82f6'),
    ('game', 'Game', 1, 0, 0, 0, '#8b5cf6'),
    ('streaming', 'Streaming', 1, 0, 0, 0, '#06b6d4'),
    ('lainnya', 'Lainnya', 1, 0, 0, 0, '#64748b');

CREATE TABLE IF NOT EXISTS domain_rules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    pattern TEXT NOT NULL UNIQUE,
    category TEXT NOT NULL,
    rule_type TEXT NOT NULL,
    note TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_domain_rules_type ON domain_rules(rule_type);

CREATE TABLE IF NOT EXISTS blocklist_sources (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    url TEXT NOT NULL,
    category TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    last_updated TEXT,
    domain_count INTEGER NOT NULL DEFAULT 0,
    last_error TEXT
);

CREATE TABLE IF NOT EXISTS schedules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    category TEXT NOT NULL,
    device_id INTEGER REFERENCES devices(id) ON DELETE CASCADE,
    days TEXT NOT NULL,
    start_time TEXT NOT NULL,
    end_time TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

INSERT OR IGNORE INTO settings (key, value, updated_at) VALUES
    ('retention_days', '30', datetime('now')),
    ('collector_interval_secs', '3', datetime('now')),
    ('alert_dedup_minutes', '10', datetime('now')),
    ('telegram_enabled', 'true', datetime('now')),
    ('telegram_admin_chat_ids', '', datetime('now')),
    ('sound_enabled', 'true', datetime('now')),
    ('tab_flash_enabled', 'true', datetime('now')),
    ('alert_on_new_device', 'true', datetime('now')),
    ('alert_on_randomized_mac', 'true', datetime('now')),
    ('alert_on_collector_error', 'true', datetime('now')),
    ('alert_on_bypass', 'true', datetime('now'));

CREATE TABLE IF NOT EXISTS admin_users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
