CREATE TABLE users (
    id BIGINT PRIMARY KEY,
    username TEXT NOT NULL,
    email TEXT NOT NULL,
    display_name TEXT,
    status TEXT NOT NULL DEFAULT 'active',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT users_id_positive CHECK (id > 0),
    CONSTRAINT users_username_format CHECK (
        username = lower(btrim(username))
        AND char_length(username) BETWEEN 3 AND 32
        AND username ~ '^[a-z0-9][a-z0-9._-]{2,31}$'
    ),
    CONSTRAINT users_email_format CHECK (
        email = lower(btrim(email))
        AND char_length(email) BETWEEN 5 AND 254
        AND email ~ '^[a-z0-9][^[:space:]@]*@[a-z0-9][^[:space:]@]*\.[a-z]{2,}$'
    ),
    CONSTRAINT users_display_name_format CHECK (
        display_name IS NULL
        OR (
            display_name = btrim(display_name)
            AND char_length(display_name) BETWEEN 1 AND 100
        )
    ),
    CONSTRAINT users_status_valid CHECK (status IN ('active', 'disabled')),
    CONSTRAINT users_username_key UNIQUE (username),
    CONSTRAINT users_email_key UNIQUE (email)
);

CREATE TABLE user_credentials (
    id BIGINT PRIMARY KEY,
    user_id BIGINT NOT NULL,
    credential_type TEXT NOT NULL,
    credential_hash TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT user_credentials_id_positive CHECK (id > 0),
    CONSTRAINT user_credentials_user_id_positive CHECK (user_id > 0),
    CONSTRAINT user_credentials_type_valid CHECK (credential_type IN ('password')),
    CONSTRAINT user_credentials_hash_format CHECK (
        char_length(credential_hash) BETWEEN 1 AND 512
        AND credential_hash LIKE '$argon2id$%'
    ),
    CONSTRAINT user_credentials_user_id_fkey
        FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE RESTRICT,
    CONSTRAINT user_credentials_user_type_key UNIQUE (user_id, credential_type)
);

-- Deployment roles are provisioned before migrations. Keep user deletion out
-- of runtime DML and make immutable identity columns non-updatable.
DO $$ BEGIN
 IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'iam_runtime') THEN
  REVOKE ALL ON users FROM iam_runtime;
  GRANT SELECT, INSERT ON users TO iam_runtime;
  GRANT UPDATE (email, display_name, status, updated_at) ON users TO iam_runtime;
  REVOKE ALL ON user_credentials FROM iam_runtime;
  GRANT SELECT, INSERT, DELETE ON user_credentials TO iam_runtime;
  GRANT UPDATE (credential_hash, updated_at) ON user_credentials TO iam_runtime;
 END IF;
END $$;
