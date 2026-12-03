-- Per-component tax detail so the journal, receipt, and VAT return agree to the cent.
CREATE TABLE IF NOT EXISTS sale_item_taxes (
    id UUID PRIMARY KEY,
    sale_item_id UUID NOT NULL REFERENCES sale_items(id) ON DELETE RESTRICT,
    component_name TEXT NOT NULL,
    account_id UUID NOT NULL REFERENCES accounts(id),
    amount_cents BIGINT NOT NULL CHECK (amount_cents >= 0)
);

CREATE INDEX IF NOT EXISTS sale_item_taxes_item_idx ON sale_item_taxes(sale_item_id);
CREATE INDEX IF NOT EXISTS sale_item_taxes_account_idx ON sale_item_taxes(account_id);
