-- 0006_marketplace.sql: Tabel pack Marketplace terpasang & pengaturan registry GitHub
CREATE TABLE IF NOT EXISTS marketplace_installed (
    pack_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    pack_type TEXT NOT NULL,
    category TEXT NOT NULL,
    version TEXT NOT NULL,
    author TEXT NOT NULL,
    source_url TEXT,
    blocklist_source_id INTEGER REFERENCES blocklist_sources(id) ON DELETE SET NULL,
    installed_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

INSERT OR IGNORE INTO settings (key, value, updated_at) VALUES
    ('marketplace_registry_url', 'https://raw.githubusercontent.com/WaLMaN-s/wifi-monitor/main/marketplace/index.json', datetime('now')),
    ('marketplace_auto_sync', 'true', datetime('now'));
