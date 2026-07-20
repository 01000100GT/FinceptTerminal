CREATE TABLE IF NOT EXISTS security_audit_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL,
    event TEXT NOT NULL, detail TEXT DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_security_audit_ts ON security_audit_log(ts DESC);
