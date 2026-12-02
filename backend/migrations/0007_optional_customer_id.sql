-- Make customer_id optional in sale_items.

CREATE TABLE IF NOT EXISTS sale_items_new (
    id UUID PRIMARY KEY,
    sale_id UUID,
    product_id UUID NOT NULL,
    customer_id UUID,
    date_of_sale TIMESTAMPTZ NOT NULL,
    quantity BIGINT NOT NULL,
    discount BIGINT NOT NULL,
    total_cents BIGINT NOT NULL,
    total_resolved BIGINT NOT NULL,
    note TEXT,
    product_name TEXT,
    price_per_item BIGINT
);

-- Copy data
INSERT INTO sale_items_new (id, sale_id, product_id, customer_id, date_of_sale, quantity, discount, total_cents, total_resolved, note, product_name, price_per_item)
SELECT id, sale_id, product_id, customer_id, date_of_sale, quantity, discount, total_cents, total_resolved, note, product_name, price_per_item
FROM sale_items;

-- Swap tables
DROP TABLE sale_items;
ALTER TABLE sale_items_new RENAME TO sale_items;
