ALTER TABLE trials ADD COLUMN unlocked INTEGER CHECK (unlocked IN (0, 1));
