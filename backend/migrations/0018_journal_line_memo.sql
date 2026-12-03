-- Free-text explanation carried on each journal line for audit drill-down.
ALTER TABLE journal_lines ADD COLUMN IF NOT EXISTS memo TEXT;
