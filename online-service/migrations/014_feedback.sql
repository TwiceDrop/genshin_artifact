-- 玩家反馈。和账号、使用统计的表没有任何关联：不存 UID、账号、匿名安装 ID 或 IP。
-- 附件直接存库里：API 容器的文件系统是只读的，备份也一起带上。
CREATE TABLE feedback (
    id integer GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    created_at timestamptz NOT NULL,
    category text NOT NULL,
    description text NOT NULL,
    expected text NOT NULL,
    contact text NOT NULL,
    version text NOT NULL,
    patch text NOT NULL,
    platform text NOT NULL,
    status text NOT NULL DEFAULT 'new',
    note text NOT NULL DEFAULT '',
    updated_at timestamptz NOT NULL,
    closed_at timestamptz,
    purged_at timestamptz
);
CREATE INDEX feedback_status ON feedback(status, id DESC);
CREATE TABLE feedback_attachments (
    id integer GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    feedback_id integer NOT NULL REFERENCES feedback(id) ON DELETE CASCADE,
    kind text NOT NULL,
    name text NOT NULL,
    mime text NOT NULL,
    size integer NOT NULL,
    data bytea NOT NULL
);
CREATE INDEX feedback_attachments_feedback ON feedback_attachments(feedback_id);
