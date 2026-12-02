CREATE TABLE IF NOT EXISTS business_settings (
    id BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (id),
    business_name TEXT NOT NULL DEFAULT 'Myvlon Supermarket Chain',
    receipt_farewell_message TEXT NOT NULL DEFAULT 'Thanks for your Business!',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO business_settings (id)
VALUES (TRUE)
ON CONFLICT (id) DO NOTHING;
