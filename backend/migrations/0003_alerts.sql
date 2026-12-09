-- 0003_alerts.sql: Riwayat notifikasi dashboard dan Telegram
CREATE TABLE IF NOT EXISTS alerts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    device_id INTEGER REFERENCES devices(id) ON DELETE CASCADE,
    alert_type TEXT NOT NULL,
    category TEXT NOT NULL,
    domain TEXT NOT NULL,
    category_source TEXT NOT NULL DEFAULT 'none',
    message TEXT NOT NULL,
    hit_count INTEGER NOT NULL DEFAULT 1,
    telegram_sent INTEGER NOT NULL DEFAULT 0,
    is_read INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_alerts_read_time ON alerts(is_read, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_alerts_dedup ON alerts(device_id, alert_type, category, domain, updated_at DESC);
