CREATE TABLE intakes (
    id TEXT PRIMARY KEY NOT NULL,
    therapy_for TEXT NOT NULL CHECK (therapy_for IN ('self', 'couple')),
    step INTEGER NOT NULL CHECK (step BETWEEN 1 AND 3),
    completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1))
);
