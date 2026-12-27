CREATE TABLE run_queue (
    id              INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    project_id      TEXT NOT NULL,
    experiment_id   TEXT NOT NULL,
    chat_session_id TEXT,
    machine         TEXT,
    args_json       TEXT NOT NULL,
    needs_cpus      BIGINT NOT NULL DEFAULT 1,
    needs_gpus      BIGINT NOT NULL DEFAULT 0,
    gpu_devices     TEXT,
    commit_sha      TEXT,
    priority        BIGINT NOT NULL DEFAULT 1,
    rank            BIGINT NOT NULL,
    after_json      TEXT NOT NULL DEFAULT '[]',
    state           TEXT NOT NULL,
    reason          TEXT,
    run_id          TEXT,
    resumable       BOOLEAN NOT NULL DEFAULT 0,
    attempt         BIGINT NOT NULL DEFAULT 1,
    past_runs       TEXT NOT NULL DEFAULT '',
    copied_at       BIGINT,
    copy_error      TEXT,
    copy_done       BOOLEAN NOT NULL DEFAULT 0,
    told_lost_at    BIGINT,
    created_at      BIGINT NOT NULL,
    updated_at      BIGINT NOT NULL
);
CREATE INDEX idx_run_queue_state ON run_queue(state);
CREATE INDEX idx_run_queue_experiment ON run_queue(experiment_id);

CREATE TABLE machines (
    id             TEXT PRIMARY KEY NOT NULL,
    cpus           BIGINT,
    gpus           BIGINT,
    gpus_busy      TEXT,
    dedicated_cpus BIGINT,
    dedicated_gpus TEXT,
    sampled_at     BIGINT,
    on_from        BIGINT,
    on_until       BIGINT,
    held           BOOLEAN NOT NULL DEFAULT 0,
    suspends       BIGINT,
    updated_at BIGINT NOT NULL
);

CREATE TABLE scheduler_events (
    id       INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    at       BIGINT NOT NULL,
    entry_id BIGINT,
    machine  TEXT,
    kind     TEXT NOT NULL,
    detail   TEXT NOT NULL
);
CREATE INDEX idx_scheduler_events_at ON scheduler_events(at);

CREATE TABLE standbys (
    id         INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    target     TEXT NOT NULL UNIQUE,
    created_at BIGINT NOT NULL,
    copied_at  BIGINT,
    copy_error TEXT,
    copy_ms    BIGINT
);

CREATE TABLE home_state (
    id               INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    counter          BIGINT NOT NULL,
    name             TEXT NOT NULL,
    replaced_by      TEXT,
    replaced_counter BIGINT,
    replaced_at      BIGINT,
    rehome           BOOLEAN NOT NULL DEFAULT 0
);
