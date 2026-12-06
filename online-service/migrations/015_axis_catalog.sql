CREATE TABLE axis_catalog (
    id uuid PRIMARY KEY,
    revision integer NOT NULL DEFAULT 1 CHECK (revision > 0),
    axis jsonb NOT NULL,
    description text NOT NULL,
    published_at timestamptz NOT NULL DEFAULT CURRENT_TIMESTAMP
);
