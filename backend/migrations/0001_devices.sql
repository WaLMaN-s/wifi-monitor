-- 0001_devices.sql: Tabel perangkat jaringan WiFi rumah
CREATE TABLE IF NOT EXISTS devices (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    identifier TEXT NOT NULL UNIQUE,
    mac TEXT UNIQUE,
    name TEXT,
    last_ip TEXT NOT NULL,
    vendor TEXT,
    first_seen TEXT NOT NULL,
    last_seen TEXT NOT NULL,
    is_monitored INTEGER NOT NULL DEFAULT 1,
    is_randomized_mac INTEGER NOT NULL DEFAULT 0,
    notes TEXT
);

CREATE INDEX IF NOT EXISTS idx_devices_last_seen ON devices(last_seen DESC);
CREATE INDEX IF NOT EXISTS idx_devices_last_ip ON devices(last_ip);
