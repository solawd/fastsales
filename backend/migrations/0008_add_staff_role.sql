-- Add staff roles. Existing accounts default to POS, and the seeded system
-- administrator is promoted to the admin role.
ALTER TABLE staff ADD COLUMN IF NOT EXISTS role TEXT NOT NULL DEFAULT 'pos';
UPDATE staff SET role = 'admin' WHERE username = 'admin';
DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'staff_role_check'
    ) THEN
        ALTER TABLE staff
            ADD CONSTRAINT staff_role_check CHECK (role IN ('admin', 'pos'));
    END IF;
END
$$;
