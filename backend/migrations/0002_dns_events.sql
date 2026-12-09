-- 0002_dns_events.sql: Log query DNS terklasifikasi
CREATE TABLE IF NOT EXISTS dns_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp TEXT NOT NULL,
    last_seen TEXT NOT NULL,
    device_id INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    client_ip TEXT NOT NULL,
    domain TEXT NOT NULL,
    query_type TEXT NOT NULL DEFAULT 'A',
    category TEXT NOT NULL DEFAULT 'lainnya',
    status TEXT NOT NULL DEFAULT 'allowed',
    category_source TEXT NOT NULL DEFAULT 'none',
    hit_count INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX IF NOT EXISTS idx_dns_events_timestamp ON dns_events(timestamp DESC);
CREATE INDEX IF NOT EXISTS idx_dns_events_device_time ON dns_events(device_id, timestamp DESC);
CREATE INDEX IF NOT EXISTS idx_dns_events_cat_time ON dns_events(category, timestamp DESC);
CREATE INDEX IF NOT EXISTS idx_dns_events_domain ON dns_events(domain);
