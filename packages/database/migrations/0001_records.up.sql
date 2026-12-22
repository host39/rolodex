-- The whole schema of Rolodex. Until 1.0.0 a change edits this file. RSAuth keeps its own tables
-- in the schema `auth`.

CREATE TABLE histories (
  revision bigint NOT NULL DEFAULT 0,
  user_id  uuid   PRIMARY KEY REFERENCES auth.users (id) ON DELETE CASCADE,
  id       uuid   NOT NULL DEFAULT gen_random_uuid()
);

COMMENT ON COLUMN histories.revision IS 'Revision of the latest change in the account. The row is locked while an account changes';
COMMENT ON COLUMN histories.id IS 'Part of every cursor. A new id makes every device read all of its records again';

CREATE TABLE records (
  stored_at timestamptz NOT NULL DEFAULT now(),
  revision  bigint      NOT NULL,
  user_id   uuid        NOT NULL REFERENCES auth.users (id) ON DELETE CASCADE,
  id        uuid        NOT NULL,
  kid       text,
  sealed    text        CHECK ((sealed IS NULL) = (kid IS NULL)),
  PRIMARY KEY (user_id, id),
  UNIQUE (user_id, revision)
);

COMMENT ON COLUMN records.kid IS 'Id of the key that encrypted the record';
COMMENT ON COLUMN records.sealed IS 'The encrypted contact, or null once it is deleted';

CREATE TABLE files (
  stored_at timestamptz NOT NULL DEFAULT now(),
  size      bigint      NOT NULL GENERATED ALWAYS AS (octet_length(content)) STORED,
  user_id   uuid        NOT NULL REFERENCES auth.users (id) ON DELETE CASCADE,
  id        uuid        NOT NULL,
  kid       text        NOT NULL,
  content   bytea       NOT NULL,
  PRIMARY KEY (user_id, id)
);

-- Encrypted content does not get smaller.
ALTER TABLE files ALTER COLUMN content SET STORAGE EXTERNAL;
ALTER TABLE records ALTER COLUMN sealed SET STORAGE EXTERNAL;

COMMENT ON COLUMN files.content IS 'An encrypted photo or file. Its name and type are in the encrypted contact';

CREATE TABLE record_files (
  user_id   uuid NOT NULL,
  record_id uuid NOT NULL,
  file_id   uuid NOT NULL,
  PRIMARY KEY (user_id, record_id, file_id),
  FOREIGN KEY (user_id, record_id) REFERENCES records (user_id, id) ON DELETE CASCADE,
  FOREIGN KEY (user_id, file_id) REFERENCES files (user_id, id) ON DELETE CASCADE
);

CREATE INDEX record_files_user_id_file_id_idx ON record_files (user_id, file_id);
