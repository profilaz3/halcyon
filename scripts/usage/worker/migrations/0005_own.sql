-- Our own computers and test machines, which the public numbers leave out
-- (docs/adr/0046-own-computers.md). IDs are added by hand, never in this repository.
CREATE TABLE own (
  id TEXT PRIMARY KEY CHECK (length(id) = 64), -- installations.id
  note TEXT NOT NULL
) STRICT, WITHOUT ROWID;
