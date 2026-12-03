-- Double-entry general ledger: chart of accounts, fiscal periods, journal.
-- Posting is intentionally disabled until an operator prices products and posts opening balances.

CREATE TABLE IF NOT EXISTS accounts (
    id UUID PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    account_type TEXT NOT NULL CHECK (account_type IN ('asset', 'liability', 'equity', 'revenue', 'expense')),
    normal_side TEXT NOT NULL CHECK (normal_side IN ('debit', 'credit')),
    parent_id UUID NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    is_postable BOOLEAN NOT NULL DEFAULT TRUE,
    currency TEXT NOT NULL DEFAULT 'GHS',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS fiscal_periods (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    start_date DATE NOT NULL,
    end_date DATE NOT NULL,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'closed')),
    closed_at TIMESTAMPTZ,
    closed_by UUID NULL REFERENCES staff(id) ON DELETE SET NULL,
    CHECK (start_date <= end_date)
);

CREATE TABLE IF NOT EXISTS journal_entries (
    id UUID PRIMARY KEY,
    entry_no BIGSERIAL UNIQUE,
    entry_date DATE NOT NULL,
    period_id UUID NOT NULL REFERENCES fiscal_periods(id) ON DELETE RESTRICT,
    source_type TEXT NOT NULL,
    source_id UUID NOT NULL,
    kind TEXT NOT NULL DEFAULT 'original' CHECK (kind IN ('original', 'reversal')),
    memo TEXT NOT NULL DEFAULT '',
    reversal_of_id UUID NULL REFERENCES journal_entries(id) ON DELETE RESTRICT,
    posted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    posted_by UUID NULL REFERENCES staff(id) ON DELETE SET NULL,
    UNIQUE (source_type, source_id, kind)
);

CREATE TABLE IF NOT EXISTS journal_lines (
    id UUID PRIMARY KEY,
    entry_id UUID NOT NULL REFERENCES journal_entries(id) ON DELETE RESTRICT,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    debit_cents BIGINT NOT NULL DEFAULT 0 CHECK (debit_cents >= 0),
    credit_cents BIGINT NOT NULL DEFAULT 0 CHECK (credit_cents >= 0),
    location_id UUID NULL REFERENCES locations(id) ON DELETE SET NULL,
    customer_id UUID NULL REFERENCES customers(id) ON DELETE SET NULL,
    product_id UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    staff_id UUID NULL REFERENCES staff(id) ON DELETE SET NULL,
    CHECK ((debit_cents > 0) <> (credit_cents > 0))
);

CREATE TABLE IF NOT EXISTS accounting_settings (
    id BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (id),
    posting_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    go_live_date DATE,
    fiscal_year_start_month INTEGER NOT NULL DEFAULT 1 CHECK (fiscal_year_start_month BETWEEN 1 AND 12),
    retained_earnings_account_id UUID NULL REFERENCES accounts(id),
    opening_equity_account_id UUID NULL REFERENCES accounts(id),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by UUID NULL REFERENCES staff(id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS journal_lines_account_idx ON journal_lines(account_id, entry_id);
CREATE INDEX IF NOT EXISTS journal_lines_entry_idx ON journal_lines(entry_id);
CREATE INDEX IF NOT EXISTS journal_lines_location_idx ON journal_lines(location_id);
CREATE INDEX IF NOT EXISTS journal_entries_date_idx ON journal_entries(entry_date);
CREATE INDEX IF NOT EXISTS journal_entries_period_idx ON journal_entries(period_id);
CREATE INDEX IF NOT EXISTS journal_entries_source_idx ON journal_entries(source_type, source_id);

-- Every entry must balance. Deferred so multiple lines can be inserted.
CREATE OR REPLACE FUNCTION assert_journal_entry_balanced() RETURNS TRIGGER AS $$
DECLARE
    total_debit BIGINT;
    total_credit BIGINT;
BEGIN
    SELECT COALESCE(SUM(debit_cents), 0), COALESCE(SUM(credit_cents), 0)
      INTO total_debit, total_credit
      FROM journal_lines
     WHERE entry_id = NEW.entry_id;

    IF total_debit <> total_credit THEN
        RAISE EXCEPTION 'Journal entry % is unbalanced: debit % credit %',
            NEW.entry_id, total_debit, total_credit;
    END IF;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS journal_lines_balanced ON journal_lines;
CREATE CONSTRAINT TRIGGER journal_lines_balanced
AFTER INSERT ON journal_lines
DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION assert_journal_entry_balanced();

-- The journal is append-only.
CREATE OR REPLACE FUNCTION reject_journal_mutation() RETURNS TRIGGER AS $$
BEGIN
    RAISE EXCEPTION 'Journal records are append-only and cannot be modified or deleted';
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS journal_entries_append_only ON journal_entries;
CREATE TRIGGER journal_entries_append_only
BEFORE UPDATE OR DELETE ON journal_entries
FOR EACH ROW EXECUTE FUNCTION reject_journal_mutation();

DROP TRIGGER IF EXISTS journal_lines_append_only ON journal_lines;
CREATE TRIGGER journal_lines_append_only
BEFORE UPDATE OR DELETE ON journal_lines
FOR EACH ROW EXECUTE FUNCTION reject_journal_mutation();

-- Chart of accounts (flat, postable).
INSERT INTO accounts (id, code, name, account_type, normal_side) VALUES
    (gen_random_uuid(), '1000', 'Cash on Hand', 'asset', 'debit'),
    (gen_random_uuid(), '1010', 'Bank', 'asset', 'debit'),
    (gen_random_uuid(), '1020', 'Mobile Money', 'asset', 'debit'),
    (gen_random_uuid(), '1100', 'Accounts Receivable', 'asset', 'debit'),
    (gen_random_uuid(), '1200', 'Inventory', 'asset', 'debit'),
    (gen_random_uuid(), '2000', 'Accounts Payable', 'liability', 'credit'),
    (gen_random_uuid(), '2100', 'VAT Payable', 'liability', 'credit'),
    (gen_random_uuid(), '2110', 'NHIL Payable', 'liability', 'credit'),
    (gen_random_uuid(), '2120', 'GETFund Payable', 'liability', 'credit'),
    (gen_random_uuid(), '2130', 'COVID-19 Levy Payable', 'liability', 'credit'),
    (gen_random_uuid(), '3000', 'Opening Balance Equity', 'equity', 'credit'),
    (gen_random_uuid(), '3100', 'Retained Earnings', 'equity', 'credit'),
    (gen_random_uuid(), '4000', 'Sales Revenue', 'revenue', 'credit'),
    (gen_random_uuid(), '4100', 'Sales Discounts', 'revenue', 'debit'),
    (gen_random_uuid(), '5000', 'Cost of Goods Sold', 'expense', 'debit'),
    (gen_random_uuid(), '5200', 'Inventory Adjustments', 'expense', 'debit'),
    (gen_random_uuid(), '6000', 'Rent Expense', 'expense', 'debit'),
    (gen_random_uuid(), '6100', 'Salaries Expense', 'expense', 'debit'),
    (gen_random_uuid(), '6200', 'Utilities Expense', 'expense', 'debit'),
    (gen_random_uuid(), '6300', 'Transport Expense', 'expense', 'debit'),
    (gen_random_uuid(), '6400', 'Bank Charges', 'expense', 'debit')
ON CONFLICT (code) DO NOTHING;

-- Monthly periods for last year, this year, and next year.
INSERT INTO fiscal_periods (id, name, start_date, end_date, status)
SELECT gen_random_uuid(),
       to_char(month_start, 'YYYY-MM'),
       month_start::date,
       (month_start + INTERVAL '1 month - 1 day')::date,
       'open'
  FROM generate_series(
        date_trunc('year', CURRENT_DATE) - INTERVAL '1 year',
        date_trunc('year', CURRENT_DATE) + INTERVAL '1 year',
        INTERVAL '1 month'
       ) AS month_start
ON CONFLICT (name) DO NOTHING;

INSERT INTO accounting_settings (id) VALUES (TRUE) ON CONFLICT (id) DO NOTHING;

UPDATE accounting_settings
   SET retained_earnings_account_id = (SELECT id FROM accounts WHERE code = '3100'),
       opening_equity_account_id = (SELECT id FROM accounts WHERE code = '3000'),
       go_live_date = COALESCE(go_live_date, CURRENT_DATE)
 WHERE id;
