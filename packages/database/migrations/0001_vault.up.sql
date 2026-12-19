CREATE TABLE records (
    revision bigint NOT NULL CHECK (revision > 0),
    id uuid PRIMARY KEY,
    ciphertext bytea NOT NULL CHECK (octet_length(ciphertext) BETWEEN 28 AND 16777216)
);
