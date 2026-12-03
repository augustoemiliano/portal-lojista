-- Portal do Lojista: merchants, access, rate tables, sales, anticipations and ledger.
-- Money is BIGINT cents, rates are INTEGER basis points. Ids are opaque text with a prefix.
-- The checks mirror the rules of `core/domain`; the domain stays the place that computes.

CREATE TABLE rate_tables (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL CHECK (length(name) BETWEEN 3 AND 60),
    is_default  BOOLEAN NOT NULL DEFAULT FALSE,
    archived_at TIMESTAMPTZ,
    CHECK (NOT (is_default AND archived_at IS NOT NULL))
);
-- Exactly one Default table (used by portal sign-ups).
CREATE UNIQUE INDEX rate_tables_one_default ON rate_tables (is_default) WHERE is_default;

-- A version is immutable once in force; every sale records the one it used.
CREATE TABLE rate_table_versions (
    id                    TEXT PRIMARY KEY,
    rate_table_id         TEXT NOT NULL REFERENCES rate_tables (id),
    effective_from        DATE NOT NULL,
    debit_vm              INTEGER NOT NULL CHECK (debit_vm BETWEEN 1 AND 2000),
    debit_eh              INTEGER NOT NULL CHECK (debit_eh BETWEEN 1 AND 2000),
    credit_one_shot_vm    INTEGER NOT NULL CHECK (credit_one_shot_vm BETWEEN 1 AND 2000),
    credit_one_shot_eh    INTEGER NOT NULL CHECK (credit_one_shot_eh BETWEEN 1 AND 2000),
    credit_2_to_6_vm      INTEGER NOT NULL CHECK (credit_2_to_6_vm BETWEEN 1 AND 2000),
    credit_2_to_6_eh      INTEGER NOT NULL CHECK (credit_2_to_6_eh BETWEEN 1 AND 2000),
    credit_7_to_12_vm     INTEGER NOT NULL CHECK (credit_7_to_12_vm BETWEEN 1 AND 2000),
    credit_7_to_12_eh     INTEGER NOT NULL CHECK (credit_7_to_12_eh BETWEEN 1 AND 2000),
    pix                   INTEGER NOT NULL CHECK (pix BETWEEN 1 AND 2000),
    anticipation_monthly  INTEGER NOT NULL CHECK (anticipation_monthly BETWEEN 1 AND 2000),
    -- Two versions of one table cannot start on the same day.
    UNIQUE (rate_table_id, effective_from)
);

CREATE TABLE merchants (
    id                  TEXT PRIMARY KEY,
    store_name          TEXT NOT NULL CHECK (length(store_name) BETWEEN 2 AND 120),
    legal_name          TEXT NOT NULL,
    cnpj                TEXT NOT NULL CHECK (cnpj ~ '^[0-9]{14}$'),
    address             TEXT,
    city                TEXT,
    status              TEXT NOT NULL CHECK (status IN ('under_review', 'active', 'rejected')),
    signed_up_on        DATE NOT NULL,
    monthly_card_volume TEXT CHECK (monthly_card_volume IN ('up_to_20k', 'from_20k_to_50k', 'from_50k_to_100k', 'over_100k')),
    rate_table_id       TEXT REFERENCES rate_tables (id),
    bank_name           TEXT,
    bank_branch         TEXT,
    bank_account        TEXT,
    bank_holder         TEXT,
    rejection_reason    TEXT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- An active merchant always has a rate table.
    CHECK (status <> 'active' OR rate_table_id IS NOT NULL)
);
-- Duplicate CNPJs are allowed while under review: the back office sees them as an onboarding check.
CREATE INDEX merchants_cnpj ON merchants (cnpj);

CREATE TABLE users (
    id                  TEXT PRIMARY KEY,
    role                TEXT NOT NULL CHECK (role IN ('merchant', 'backoffice')),
    merchant_id         TEXT REFERENCES merchants (id),
    name                TEXT NOT NULL,
    email               TEXT NOT NULL CHECK (email = lower(email)),
    position            TEXT,
    password_hash       TEXT NOT NULL,
    password_changed_at TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((role = 'merchant') = (merchant_id IS NOT NULL))
);
CREATE UNIQUE INDEX users_email ON users (email);

-- Only a SHA-256 of the session id is stored; the id itself lives in the cookie.
CREATE TABLE sessions (
    id_hash      BYTEA PRIMARY KEY,
    user_id      TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    csrf_token   TEXT NOT NULL,
    remember_me  BOOLEAN NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL,
    last_seen_at TIMESTAMPTZ NOT NULL,
    expires_at   TIMESTAMPTZ NOT NULL
);
CREATE INDEX sessions_user ON sessions (user_id);

-- Single use, 30 minutes, stored hashed. A new request deletes the previous token.
CREATE TABLE password_resets (
    token_hash BYTEA PRIMARY KEY,
    user_id    TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at    TIMESTAMPTZ
);
CREATE INDEX password_resets_user ON password_resets (user_id);

-- Sign-up drafts. The id is a bearer token for step 2, so only its hash is stored.
CREATE TABLE signups (
    id_hash             BYTEA PRIMARY KEY,
    status              TEXT NOT NULL CHECK (status IN ('pending_store', 'under_review')),
    owner_name          TEXT NOT NULL,
    email               TEXT NOT NULL CHECK (email = lower(email)),
    password_hash       TEXT NOT NULL,
    cnpj                TEXT CHECK (cnpj ~ '^[0-9]{14}$'),
    store_name          TEXT,
    monthly_card_volume TEXT,
    merchant_id         TEXT REFERENCES merchants (id),
    created_at          TIMESTAMPTZ NOT NULL,
    expires_at          TIMESTAMPTZ NOT NULL,
    CHECK (status = 'pending_store' OR (cnpj IS NOT NULL AND store_name IS NOT NULL AND monthly_card_volume IS NOT NULL))
);

CREATE TABLE sales (
    id                    TEXT PRIMARY KEY,
    merchant_id           TEXT NOT NULL REFERENCES merchants (id),
    sold_at               TIMESTAMPTZ NOT NULL,
    -- The São Paulo calendar day of `sold_at`: picks the rate version and the due dates.
    sale_date             DATE NOT NULL,
    brand                 TEXT NOT NULL CHECK (brand IN ('visa', 'mastercard', 'elo', 'hipercard', 'pix')),
    payment_method        TEXT NOT NULL CHECK (payment_method IN ('credit', 'debit', 'pix')),
    product               TEXT NOT NULL CHECK (product IN ('debit', 'credit_one_shot', 'credit_2_to_6', 'credit_7_to_12', 'pix')),
    installment_count     INTEGER NOT NULL CHECK (installment_count BETWEEN 1 AND 12),
    gross                 BIGINT NOT NULL CHECK (gross > 0),
    fee_bp                INTEGER NOT NULL CHECK (fee_bp BETWEEN 1 AND 2000),
    fee                   BIGINT NOT NULL CHECK (fee >= 0),
    net                   BIGINT NOT NULL,
    rate_table_version_id TEXT NOT NULL REFERENCES rate_table_versions (id),
    UNIQUE (id, merchant_id),
    CHECK (net = gross - fee),
    CHECK (sale_date = (sold_at AT TIME ZONE 'America/Sao_Paulo')::date),
    CHECK ((brand = 'pix') = (payment_method = 'pix')),
    CHECK (payment_method = 'credit' OR installment_count = 1)
);
CREATE INDEX sales_merchant_sold_at ON sales (merchant_id, sold_at DESC, id DESC);

CREATE TABLE anticipations (
    id              TEXT PRIMARY KEY,
    merchant_id     TEXT NOT NULL REFERENCES merchants (id),
    created_at      TIMESTAMPTZ NOT NULL,
    credited_on     DATE NOT NULL,
    installment_count INTEGER NOT NULL CHECK (installment_count >= 1),
    face_value      BIGINT NOT NULL CHECK (face_value > 0),
    cost            BIGINT NOT NULL CHECK (cost >= 0),
    net             BIGINT NOT NULL,
    monthly_rate_bp INTEGER NOT NULL CHECK (monthly_rate_bp BETWEEN 1 AND 2000),
    status          TEXT NOT NULL CHECK (status IN ('simulated', 'settled')),
    -- Idempotency of the confirmation (null for history imported by the seed).
    idempotency_key UUID,
    simulation_id   TEXT,
    UNIQUE (id, merchant_id),
    UNIQUE (merchant_id, idempotency_key),
    CHECK (net = face_value - cost),
    CHECK ((idempotency_key IS NULL) = (simulation_id IS NULL))
);
CREATE INDEX anticipations_merchant_created ON anticipations (merchant_id, created_at DESC, id DESC);

CREATE TABLE installments (
    id                TEXT PRIMARY KEY,
    sale_id           TEXT NOT NULL,
    merchant_id       TEXT NOT NULL,
    number            INTEGER NOT NULL CHECK (number >= 1),
    installment_count INTEGER NOT NULL CHECK (installment_count BETWEEN 1 AND 12),
    due_date          DATE NOT NULL,
    status            TEXT NOT NULL CHECK (status IN ('expected', 'received', 'anticipated')),
    gross             BIGINT NOT NULL CHECK (gross > 0),
    fee               BIGINT NOT NULL CHECK (fee >= 0),
    net               BIGINT NOT NULL CHECK (net > 0),
    anticipation_id   TEXT,
    -- The installment belongs to a sale of the same merchant.
    FOREIGN KEY (sale_id, merchant_id) REFERENCES sales (id, merchant_id),
    FOREIGN KEY (anticipation_id, merchant_id) REFERENCES anticipations (id, merchant_id),
    UNIQUE (sale_id, number),
    CHECK (number <= installment_count),
    CHECK (fee = gross - net),
    CHECK ((status = 'anticipated') = (anticipation_id IS NOT NULL))
);
CREATE INDEX installments_merchant_due ON installments (merchant_id, due_date);

-- A simulation lives 10 minutes; the confirmation references it so the merchant pays the cost they saw.
CREATE TABLE simulations (
    id              TEXT PRIMARY KEY,
    merchant_id     TEXT NOT NULL REFERENCES merchants (id),
    created_at      TIMESTAMPTZ NOT NULL,
    expires_at      TIMESTAMPTZ NOT NULL,
    today           DATE NOT NULL,
    monthly_rate_bp INTEGER NOT NULL CHECK (monthly_rate_bp BETWEEN 1 AND 2000),
    UNIQUE (id, merchant_id)
);

CREATE TABLE simulation_items (
    simulation_id  TEXT NOT NULL REFERENCES simulations (id) ON DELETE CASCADE,
    installment_id TEXT NOT NULL REFERENCES installments (id),
    due_date       DATE NOT NULL,
    days_ahead     INTEGER NOT NULL CHECK (days_ahead >= 1),
    face_value     BIGINT NOT NULL CHECK (face_value > 0),
    cost           BIGINT NOT NULL CHECK (cost >= 0),
    net            BIGINT NOT NULL,
    PRIMARY KEY (simulation_id, installment_id),
    CHECK (net = face_value - cost)
);

-- Statement: append-only, `seq` gives the posting order, `balance_after` the running balance.
CREATE SEQUENCE ledger_entries_seq;
CREATE TABLE ledger_entries (
    seq             BIGINT PRIMARY KEY DEFAULT nextval('ledger_entries_seq'),
    id              TEXT NOT NULL UNIQUE GENERATED ALWAYS AS (
                        'led_' || CASE WHEN seq < 10000 THEN lpad(seq::text, 4, '0') ELSE seq::text END
                    ) STORED,
    merchant_id     TEXT NOT NULL REFERENCES merchants (id),
    posted_on       DATE NOT NULL,
    kind            TEXT NOT NULL CHECK (kind IN ('installment_settlement', 'anticipation_credit', 'anticipation_fee')),
    description     TEXT NOT NULL,
    detail          TEXT NOT NULL,
    amount          BIGINT NOT NULL,
    balance_after   BIGINT NOT NULL,
    sale_id         TEXT,
    installment_id  TEXT REFERENCES installments (id),
    anticipation_id TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY (sale_id, merchant_id) REFERENCES sales (id, merchant_id),
    FOREIGN KEY (anticipation_id, merchant_id) REFERENCES anticipations (id, merchant_id),
    CHECK (CASE kind WHEN 'anticipation_fee' THEN amount < 0 ELSE amount > 0 END),
    CHECK ((kind = 'installment_settlement') = (installment_id IS NOT NULL)),
    CHECK ((kind = 'installment_settlement') = (anticipation_id IS NULL))
);
ALTER SEQUENCE ledger_entries_seq OWNED BY ledger_entries.seq;
CREATE INDEX ledger_merchant_posted ON ledger_entries (merchant_id, posted_on, seq);
CREATE INDEX ledger_sale ON ledger_entries (sale_id) WHERE sale_id IS NOT NULL;
