CREATE TABLE IF NOT EXISTS sales (
    id UUID PRIMARY KEY,
    customer_id UUID REFERENCES customers(id),
    date_and_time TIMESTAMPTZ NOT NULL,
    total_cents BIGINT NOT NULL,
    discount BIGINT NOT NULL,
    total_resolved BIGINT NOT NULL,
    sales_channel TEXT NOT NULL,
    staff_responsible UUID NOT NULL,
    company_branch TEXT NOT NULL,
    car_number TEXT NOT NULL,
    receipt_number TEXT NOT NULL
);

ALTER TABLE sale_items ADD COLUMN sale_id UUID;
