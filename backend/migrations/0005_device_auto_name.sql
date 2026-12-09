-- 0005_device_auto_name.sql: Tandai nama kustom admin vs nama otomatis dari merek perangkat
ALTER TABLE devices ADD COLUMN is_custom_name INTEGER NOT NULL DEFAULT 0;

UPDATE devices
SET is_custom_name = 1
WHERE name IS NOT NULL AND TRIM(name) != '';
