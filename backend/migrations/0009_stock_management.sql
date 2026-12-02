-- Locations (shops/warehouses)
CREATE TABLE IF NOT EXISTS locations (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    code TEXT NOT NULL UNIQUE,
    location_type TEXT NOT NULL CHECK (location_type IN ('shop', 'warehouse')),
    address TEXT NOT NULL DEFAULT '',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO locations (id, name, code, location_type, address)
VALUES ('11111111-1111-4111-8111-111111111111', 'Main Store', 'MAIN', 'shop', '')
ON CONFLICT (code) DO NOTHING;

-- Per-location stock
CREATE TABLE IF NOT EXISTS stock_levels (
    location_id UUID NOT NULL REFERENCES locations(id) ON DELETE RESTRICT,
    product_id UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    quantity BIGINT NOT NULL DEFAULT 0 CHECK (quantity >= 0),
    PRIMARY KEY (location_id, product_id)
);
CREATE INDEX IF NOT EXISTS stock_levels_product_idx ON stock_levels(product_id);

-- Move current stock into the default location; services do not track stock.
INSERT INTO stock_levels (location_id, product_id, quantity)
SELECT '11111111-1111-4111-8111-111111111111', id, GREATEST(stock, 0)
FROM products
WHERE product_type = 'physical_good'
ON CONFLICT (location_id, product_id) DO NOTHING;

UPDATE products SET stock = 0 WHERE product_type = 'service';

-- Keep products.stock as a derived total.
CREATE OR REPLACE FUNCTION refresh_product_stock() RETURNS TRIGGER AS $$
DECLARE
    pid UUID;
BEGIN
    pid := COALESCE(NEW.product_id, OLD.product_id);
    UPDATE products
       SET stock = COALESCE((SELECT SUM(quantity) FROM stock_levels WHERE product_id = pid), 0)
     WHERE id = pid;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS stock_levels_refresh_product_stock ON stock_levels;
CREATE TRIGGER stock_levels_refresh_product_stock
AFTER INSERT OR UPDATE OR DELETE ON stock_levels
FOR EACH ROW EXECUTE FUNCTION refresh_product_stock();

-- Staff location
ALTER TABLE staff ADD COLUMN IF NOT EXISTS location_id UUID REFERENCES locations(id) ON DELETE RESTRICT;
UPDATE staff
   SET location_id = '11111111-1111-4111-8111-111111111111'
 WHERE location_id IS NULL;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'staff_pos_location_check') THEN
        ALTER TABLE staff
            ADD CONSTRAINT staff_pos_location_check
            CHECK (role <> 'pos' OR location_id IS NOT NULL);
    END IF;
END
$$;

-- Sale location
ALTER TABLE sales ADD COLUMN IF NOT EXISTS location_id UUID REFERENCES locations(id) ON DELETE RESTRICT;
ALTER TABLE sale_items ADD COLUMN IF NOT EXISTS location_id UUID REFERENCES locations(id) ON DELETE RESTRICT;

UPDATE sales SET location_id = '11111111-1111-4111-8111-111111111111' WHERE location_id IS NULL;
UPDATE sale_items SET location_id = '11111111-1111-4111-8111-111111111111' WHERE location_id IS NULL;

ALTER TABLE sales ALTER COLUMN location_id SET NOT NULL;
ALTER TABLE sale_items ALTER COLUMN location_id SET NOT NULL;

-- Audit trail
CREATE TABLE IF NOT EXISTS stock_movements (
    id UUID PRIMARY KEY,
    movement_type TEXT NOT NULL CHECK (movement_type IN (
        'initial', 'transfer', 'adjust_increase', 'adjust_decrease', 'sale', 'sale_void'
    )),
    reason TEXT NOT NULL CHECK (length(trim(reason)) > 0),
    performed_by UUID NULL REFERENCES staff(id) ON DELETE SET NULL,
    performed_by_name TEXT NOT NULL,
    from_location_id UUID NULL REFERENCES locations(id) ON DELETE RESTRICT,
    to_location_id UUID NULL REFERENCES locations(id) ON DELETE RESTRICT,
    sale_id UUID NULL REFERENCES sales(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT stock_movement_locations_check CHECK (
        (movement_type = 'transfer' AND from_location_id IS NOT NULL AND to_location_id IS NOT NULL AND from_location_id <> to_location_id)
        OR (movement_type IN ('initial', 'adjust_increase') AND from_location_id IS NULL AND to_location_id IS NOT NULL)
        OR (movement_type IN ('adjust_decrease', 'sale', 'sale_void') AND from_location_id IS NOT NULL AND to_location_id IS NULL)
    )
);

CREATE TABLE IF NOT EXISTS stock_movement_items (
    id UUID PRIMARY KEY,
    movement_id UUID NOT NULL REFERENCES stock_movements(id) ON DELETE CASCADE,
    product_id UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    product_name TEXT NOT NULL,
    quantity BIGINT NOT NULL CHECK (quantity > 0)
);

CREATE INDEX IF NOT EXISTS stock_movements_created_idx ON stock_movements(created_at DESC);
CREATE INDEX IF NOT EXISTS stock_movements_sale_idx ON stock_movements(sale_id);
CREATE INDEX IF NOT EXISTS stock_movements_from_idx ON stock_movements(from_location_id);
CREATE INDEX IF NOT EXISTS stock_movements_to_idx ON stock_movements(to_location_id);
CREATE INDEX IF NOT EXISTS stock_movement_items_movement_idx ON stock_movement_items(movement_id);

-- Receipt uniqueness per location (used for idempotent sale submission).
DO $$
DECLARE
    duplicate_groups INTEGER;
BEGIN
    SELECT count(*) INTO duplicate_groups FROM (
        SELECT location_id, receipt_number
          FROM sales
         WHERE receipt_number <> ''
         GROUP BY location_id, receipt_number
        HAVING count(*) > 1
    ) duplicates;

    IF duplicate_groups > 0 THEN
        RAISE EXCEPTION 'Cannot add unique receipt index: % duplicate (location_id, receipt_number) groups exist', duplicate_groups;
    END IF;
END
$$;

CREATE UNIQUE INDEX IF NOT EXISTS sales_location_receipt_unique
    ON sales(location_id, receipt_number)
    WHERE receipt_number <> '';
