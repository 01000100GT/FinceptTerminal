CREATE TABLE IF NOT EXISTS instruments (id INTEGER PRIMARY KEY AUTOINCREMENT, instrument_token INTEGER NOT NULL, exchange_token INTEGER NOT NULL DEFAULT 0, symbol TEXT NOT NULL, brsymbol TEXT NOT NULL, name TEXT NOT NULL DEFAULT '', exchange TEXT NOT NULL, brexchange TEXT NOT NULL DEFAULT '', expiry TEXT NOT NULL DEFAULT '', strike REAL NOT NULL DEFAULT 0, lot_size INTEGER NOT NULL DEFAULT 1, instrument_type TEXT NOT NULL DEFAULT 'EQ', tick_size REAL NOT NULL DEFAULT 0.05, broker_id TEXT NOT NULL, updated_at TEXT DEFAULT (datetime('now')), UNIQUE(instrument_token, broker_id));
CREATE INDEX IF NOT EXISTS idx_inst_symbol ON instruments(symbol, exchange, broker_id);
CREATE INDEX IF NOT EXISTS idx_inst_token ON instruments(instrument_token, broker_id);
CREATE INDEX IF NOT EXISTS idx_inst_brsymbol ON instruments(brsymbol, brexchange, broker_id);
CREATE INDEX IF NOT EXISTS idx_inst_exchange ON instruments(exchange, broker_id, instrument_type);
CREATE INDEX IF NOT EXISTS idx_inst_name ON instruments(name, broker_id);
