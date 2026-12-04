-- The accountant role shipped in the Rust models but the original check constraint
-- only allowed admin and pos, so the role could never be stored.
ALTER TABLE staff DROP CONSTRAINT IF EXISTS staff_role_check;
ALTER TABLE staff
    ADD CONSTRAINT staff_role_check CHECK (role IN ('admin', 'pos', 'accountant'));
