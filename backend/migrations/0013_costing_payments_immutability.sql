-- Costing, tax, payments, and immutable sale documents.

-- ---------------------------------------------------------------- tax
CREATE TABLE IF NOT EXISTS tax_codes (
    id UUID PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    is_inclusive BOOLEAN NOT NULL DEFAULT TRUE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS tax_components (
    id UUID PRIMARY KEY,
    tax_code_id UUID NOT NULL REFERENCES tax_codes(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    rate_bps INTEGER NOT NULL CHECK (rate_bps >= 0),
    basis TEXT NOT NULL DEFAULT 'net' CHECK (basis IN ('net', 'net_plus_prior')),
    sort_order INTEGER NOT NULL DEFAULT 0,
    account_id UUID NOT NULL REFERENCES accounts(id),
    effective_from DATE NOT NULL,
    effective_to DATE NULL,
    CHECK (effective_to IS NULL OR effective_from <= effective_to)
);

CREATE INDEX IF NOT EXISTS tax_components_code_idx ON tax_components(tax_code_id, sort_order);

INSERT INTO tax_codes (id, code, name, is_inclusive)
VALUES ('44444444-0000-4000-8000-000000000001', 'GH_STANDARD', 'Ghana Standard Rate', TRUE)
ON CONFLICT (code) DO NOTHING;

INSERT INTO tax_components (id, tax_code_id, name, rate_bps, basis, sort_order, account_id, effective_from)
SELECT v.id, c.id, v.name, v.rate_bps, v.basis, v.sort_order, a.id, DATE '2020-01-01'
  FROM (VALUES
        ('55555555-0000-4000-8000-000000000001'::uuid, 'NHIL', 250, 'net', 1, '2110'),
        ('55555555-0000-4000-8000-000000000002'::uuid, 'GETFund', 250, 'net', 2, '2120'),
        ('55555555-0000-4000-8000-000000000003'::uuid, 'COVID-19 Levy', 100, 'net', 3, '2130'),
        ('55555555-0000-4000-8000-000000000004'::uuid, 'VAT', 1500, 'net_plus_prior', 4, '2100')
       ) AS v(id, name, rate_bps, basis, sort_order, account_code)
  JOIN tax_codes c ON c.code = 'GH_STANDARD'
  JOIN accounts a ON a.code = v.account_code
ON CONFLICT (id) DO NOTHING;

-- ---------------------------------------------------------------- product cost and tax
ALTER TABLE products ADD COLUMN IF NOT EXISTS cost_cents BIGINT NOT NULL DEFAULT 0;
ALTER TABLE products ADD COLUMN IF NOT EXISTS tax_code_id UUID NULL REFERENCES tax_codes(id);

-- ---------------------------------------------------------------- inventory value
ALTER TABLE stock_levels ADD COLUMN IF NOT EXISTS value_cents BIGINT NOT NULL DEFAULT 0;

UPDATE stock_levels sl
   SET value_cents = sl.quantity * GREATEST(p.cost_cents, 0)
  FROM products p
 WHERE p.id = sl.product_id
   AND sl.value_cents = 0;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'stock_levels_value_check') THEN
        ALTER TABLE stock_levels
            ADD CONSTRAINT stock_levels_value_check
            CHECK (value_cents >= 0 AND (quantity > 0 OR value_cents = 0));
    END IF;
END
$$;

ALTER TABLE stock_movement_items ADD COLUMN IF NOT EXISTS unit_cost_cents BIGINT NOT NULL DEFAULT 0;
ALTER TABLE stock_movement_items ADD COLUMN IF NOT EXISTS total_cost_cents BIGINT NOT NULL DEFAULT 0;

-- ---------------------------------------------------------------- payments
CREATE TABLE IF NOT EXISTS payment_methods (
    code TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    account_id UUID NOT NULL REFERENCES accounts(id),
    is_cash BOOLEAN NOT NULL DEFAULT FALSE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    sort_order INTEGER NOT NULL DEFAULT 0
);

INSERT INTO payment_methods (code, name, account_id, is_cash, sort_order)
SELECT v.code, v.name, a.id, v.is_cash, v.sort_order
  FROM (VALUES
        ('cash', 'Cash', '1000', TRUE, 1),
        ('bank', 'Bank Transfer', '1010', FALSE, 2),
        ('mobile_money', 'Mobile Money', '1020', FALSE, 3),
        ('card', 'Card', '1010', FALSE, 4)
       ) AS v(code, name, account_code, is_cash, sort_order)
  JOIN accounts a ON a.code = v.account_code
ON CONFLICT (code) DO NOTHING;

CREATE TABLE IF NOT EXISTS payments (
    id UUID PRIMARY KEY,
    sale_id UUID NOT NULL REFERENCES sales(id) ON DELETE RESTRICT,
    method_code TEXT NOT NULL REFERENCES payment_methods(code),
    amount_cents BIGINT NOT NULL,
    tendered_cents BIGINT NOT NULL DEFAULT 0,
    change_cents BIGINT NOT NULL DEFAULT 0,
    reference TEXT NOT NULL DEFAULT '',
    received_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    location_id UUID NOT NULL REFERENCES locations(id),
    staff_id UUID NULL REFERENCES staff(id) ON DELETE SET NULL,
    reverses_payment_id UUID NULL UNIQUE REFERENCES payments(id) ON DELETE RESTRICT,
    CHECK ((amount_cents > 0 AND reverses_payment_id IS NULL)
        OR (amount_cents < 0 AND reverses_payment_id IS NOT NULL))
);

CREATE INDEX IF NOT EXISTS payments_sale_idx ON payments(sale_id);

-- ---------------------------------------------------------------- sale immutability and totals
ALTER TABLE sales ADD COLUMN IF NOT EXISTS status TEXT NOT NULL DEFAULT 'posted';
ALTER TABLE sales ADD COLUMN IF NOT EXISTS voided_at TIMESTAMPTZ;
ALTER TABLE sales ADD COLUMN IF NOT EXISTS voided_by UUID NULL REFERENCES staff(id) ON DELETE SET NULL;
ALTER TABLE sales ADD COLUMN IF NOT EXISTS void_reason TEXT;
ALTER TABLE sales ADD COLUMN IF NOT EXISTS reversal_entry_id UUID NULL REFERENCES journal_entries(id);
ALTER TABLE sales ADD COLUMN IF NOT EXISTS journal_entry_id UUID NULL REFERENCES journal_entries(id);
ALTER TABLE sales ADD COLUMN IF NOT EXISTS invoice_number TEXT;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'sales_status_check') THEN
        ALTER TABLE sales ADD CONSTRAINT sales_status_check CHECK (status IN ('posted', 'voided'));
    END IF;
END
$$;

ALTER TABLE sale_items ADD COLUMN IF NOT EXISTS tax_code_id UUID NULL REFERENCES tax_codes(id);
ALTER TABLE sale_items ADD COLUMN IF NOT EXISTS gross_cents BIGINT NOT NULL DEFAULT 0;
ALTER TABLE sale_items ADD COLUMN IF NOT EXISTS net_cents BIGINT NOT NULL DEFAULT 0;
ALTER TABLE sale_items ADD COLUMN IF NOT EXISTS tax_cents BIGINT NOT NULL DEFAULT 0;
ALTER TABLE sale_items ADD COLUMN IF NOT EXISTS unit_cost_cents BIGINT NOT NULL DEFAULT 0;
ALTER TABLE sale_items ADD COLUMN IF NOT EXISTS cost_total_cents BIGINT NOT NULL DEFAULT 0;
ALTER TABLE sale_items ADD COLUMN IF NOT EXISTS voided_at TIMESTAMPTZ;
ALTER TABLE sale_items ADD COLUMN IF NOT EXISTS voided_reason TEXT;
ALTER TABLE sale_items ADD COLUMN IF NOT EXISTS replaces_item_id UUID NULL REFERENCES sale_items(id);

UPDATE sale_items
   SET gross_cents = total_cents,
       net_cents = total_cents,
       tax_cents = 0
 WHERE gross_cents = 0 AND total_cents <> 0;

-- Posted sales keep their identity. Financial changes require a new journal entry,
-- and the only status transition allowed is to 'voided'.
CREATE OR REPLACE FUNCTION guard_sales_update() RETURNS TRIGGER AS $$
BEGIN
    IF NEW.status IS DISTINCT FROM OLD.status AND NEW.status <> 'voided' THEN
        RAISE EXCEPTION 'Sales can only transition to voided';
    END IF;

    IF NEW.customer_id IS DISTINCT FROM OLD.customer_id
       OR NEW.date_and_time IS DISTINCT FROM OLD.date_and_time
       OR NEW.sales_channel IS DISTINCT FROM OLD.sales_channel
       OR NEW.staff_responsible IS DISTINCT FROM OLD.staff_responsible
       OR NEW.receipt_number IS DISTINCT FROM OLD.receipt_number
       OR NEW.location_id IS DISTINCT FROM OLD.location_id
    THEN
        RAISE EXCEPTION 'Posted sales are immutable; use a reversal instead';
    END IF;

    IF (NEW.total_cents IS DISTINCT FROM OLD.total_cents
        OR NEW.discount IS DISTINCT FROM OLD.discount
        OR NEW.total_resolved IS DISTINCT FROM OLD.total_resolved)
       AND NEW.journal_entry_id IS NOT DISTINCT FROM OLD.journal_entry_id
       AND NEW.reversal_entry_id IS NOT DISTINCT FROM OLD.reversal_entry_id
    THEN
        RAISE EXCEPTION 'Changing sale totals requires a new journal entry';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS sales_immutable ON sales;
CREATE TRIGGER sales_immutable
BEFORE UPDATE ON sales
FOR EACH ROW EXECUTE FUNCTION guard_sales_update();

-- Sale lines are void-and-replace, never edited in place.
CREATE OR REPLACE FUNCTION guard_sale_item_update() RETURNS TRIGGER AS $$
BEGIN
    IF NEW.product_id IS DISTINCT FROM OLD.product_id
       OR NEW.quantity IS DISTINCT FROM OLD.quantity
       OR NEW.discount IS DISTINCT FROM OLD.discount
       OR NEW.total_cents IS DISTINCT FROM OLD.total_cents
       OR NEW.total_resolved IS DISTINCT FROM OLD.total_resolved
       OR NEW.gross_cents IS DISTINCT FROM OLD.gross_cents
       OR NEW.net_cents IS DISTINCT FROM OLD.net_cents
       OR NEW.tax_cents IS DISTINCT FROM OLD.tax_cents
       OR NEW.unit_cost_cents IS DISTINCT FROM OLD.unit_cost_cents
       OR NEW.cost_total_cents IS DISTINCT FROM OLD.cost_total_cents
    THEN
        RAISE EXCEPTION 'Sale lines are immutable; void the line and insert a replacement';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS sale_items_immutable ON sale_items;
CREATE TRIGGER sale_items_immutable
BEFORE UPDATE ON sale_items
FOR EACH ROW EXECUTE FUNCTION guard_sale_item_update();

-- ---------------------------------------------------------------- invoice numbering
CREATE TABLE IF NOT EXISTS invoice_sequences (
    location_id UUID NOT NULL REFERENCES locations(id) ON DELETE RESTRICT,
    fiscal_year INTEGER NOT NULL,
    document_type TEXT NOT NULL CHECK (document_type IN ('invoice', 'credit_note')),
    next_number BIGINT NOT NULL DEFAULT 1,
    PRIMARY KEY (location_id, fiscal_year, document_type)
);

-- ---------------------------------------------------------------- business identity
ALTER TABLE business_settings ADD COLUMN IF NOT EXISTS tin TEXT NOT NULL DEFAULT '';
ALTER TABLE business_settings ADD COLUMN IF NOT EXISTS vat_number TEXT NOT NULL DEFAULT '';
ALTER TABLE business_settings ADD COLUMN IF NOT EXISTS address TEXT NOT NULL DEFAULT '';
ALTER TABLE business_settings ADD COLUMN IF NOT EXISTS phone TEXT NOT NULL DEFAULT '';
ALTER TABLE business_settings ADD COLUMN IF NOT EXISTS email TEXT NOT NULL DEFAULT '';
ALTER TABLE business_settings ADD COLUMN IF NOT EXISTS timezone TEXT NOT NULL DEFAULT 'Africa/Accra';
ALTER TABLE business_settings ADD COLUMN IF NOT EXISTS tax_enabled BOOLEAN NOT NULL DEFAULT TRUE;
ALTER TABLE business_settings ADD COLUMN IF NOT EXISTS tax_enabled_from DATE;
ALTER TABLE business_settings ADD COLUMN IF NOT EXISTS tax_enabled_updated_at TIMESTAMPTZ;
ALTER TABLE business_settings ADD COLUMN IF NOT EXISTS tax_enabled_updated_by UUID NULL REFERENCES staff(id) ON DELETE SET NULL;
