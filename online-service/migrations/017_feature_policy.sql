CREATE TABLE feature_policy (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    revision integer NOT NULL DEFAULT 1 CHECK (revision > 0),
    rules jsonb NOT NULL
);

INSERT INTO feature_policy (rules) VALUES ('[]');
