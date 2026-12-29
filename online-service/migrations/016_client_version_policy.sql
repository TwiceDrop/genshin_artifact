CREATE TABLE client_version_policy (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    revision integer NOT NULL DEFAULT 1 CHECK (revision > 0),
    mode text NOT NULL CHECK (mode IN ('off', 'minimum', 'latest')),
    version text,
    CHECK ((mode = 'off') = (version IS NULL))
);

INSERT INTO client_version_policy (mode) VALUES ('off');
