CREATE TABLE licenses (
  digest TEXT PRIMARY KEY,
  provider TEXT NOT NULL,
  reference TEXT NOT NULL,
  created INTEGER NOT NULL,
  checked INTEGER NOT NULL DEFAULT 0,
  sent INTEGER NOT NULL DEFAULT 0,
  revoked INTEGER NOT NULL DEFAULT 0,
  UNIQUE (provider, reference)
);
CREATE TABLE trials (device TEXT PRIMARY KEY, started INTEGER NOT NULL);
CREATE TABLE pairings (
  code TEXT PRIMARY KEY,
  secret TEXT NOT NULL,
  device TEXT NOT NULL,
  expires INTEGER NOT NULL,
  license TEXT
);
CREATE TABLE recoveries (who TEXT PRIMARY KEY, at INTEGER NOT NULL);
