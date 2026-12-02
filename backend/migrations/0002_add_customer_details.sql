CREATE TABLE IF NOT EXISTS customer_details (
    id UUID PRIMARY KEY NOT NULL,
    customer_id UUID NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    detail_name TEXT NOT NULL,
    detail_value TEXT NOT NULL
);
