CREATE TABLE IF NOT EXISTS shop_settings (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    shop_name TEXT NOT NULL DEFAULT 'My Shop',
    receipt_tagline TEXT NOT NULL DEFAULT 'Thank you for your business!',
    shop_logo_url TEXT
);

-- Insert default row
INSERT INTO shop_settings (id, shop_name, receipt_tagline, shop_logo_url)
VALUES (1, 'My Shop', 'Thank you for your business!', NULL)
ON CONFLICT(id) DO NOTHING;
