-- Who may message a bot through a gateway (PRD 2.0 §9, #528). In
-- `pairing` mode an unknown sender gets a pairing code to approve in the
-- app; in `allowlist` mode only senders already paired are answered.
ALTER TABLE gateways ADD COLUMN access TEXT NOT NULL DEFAULT 'pairing';

-- The senders allowed to message a gateway's bot.
CREATE TABLE gateway_senders (
    gateway_id TEXT NOT NULL,
    sender TEXT NOT NULL,
    name TEXT NOT NULL,
    paired_at INTEGER NOT NULL,
    PRIMARY KEY (gateway_id, sender)
);

-- Pairing codes sent to unknown senders, waiting for the owner's approval.
CREATE TABLE gateway_pairings (
    gateway_id TEXT NOT NULL,
    sender TEXT NOT NULL,
    name TEXT NOT NULL,
    chat TEXT NOT NULL,
    code TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (gateway_id, sender)
);
