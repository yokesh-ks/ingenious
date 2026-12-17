-- Where a secret's value lives (ADR 0028): `store` keeps it encrypted in
-- this table; `keychain` keeps it in the OS keychain and leaves the nonce
-- and ciphertext empty.
ALTER TABLE secrets ADD COLUMN location TEXT NOT NULL DEFAULT 'store';
