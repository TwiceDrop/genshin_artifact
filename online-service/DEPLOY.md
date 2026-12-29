# 莫娜在线服务 7.2.06.04 部署包

账号用邮箱验证码注册并设密码，登录可用「邮箱或用户名 + 密码」或邮箱验证码。米游社或 HoYoLAB Cookie 由客户端用用户自设的解密密码加密后上传，服务器只保存密文、不能解密，也不访问游戏接口；游戏数据由客户端解密后在本机拉取。客户端访问 API，API 和后台清理任务访问 PostgreSQL；数据库不开放公网端口。计算仍在客户端。

## 首次部署

需要一台安装 Docker Engine 和 Docker Compose v2 的 Linux 云服务器、指向服务器的域名，以及支持 SMTP 的事务邮件账号。域名的 80、443/TCP 和可选的 443/UDP 用于 Caddy；邮件出站端口应可用。选择服务器区域时，用实际用户所在地验证邮箱送达。

解压部署包，保留 `online-service` 与 `server` 的相邻位置，然后执行：

```bash
cd mona-online-service-7.2.06.04/online-service
cp .env.example .env
# 用编辑器填写 .env 中的 SERVICE_DOMAIN、ACME_EMAIL、SMTP_*、MAIL_FROM。
# SERVICE_DOMAIN 只写域名，例如 api.example.com，不带 https:// 或路径。
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/work" -w /work node:24-bookworm-slim node scripts/init-secrets.mjs
# 用编辑器把 SMTP 密码写入 secrets/smtp_password（只写密码本身）。
chmod 700 secrets
chmod 644 secrets/db_password secrets/database_url secrets/vault_key secrets/smtp_password secrets/usage_stats_admin_token
docker compose config --quiet
docker compose up -d --build
docker compose ps
curl --fail https://api.example.com/healthz
```

初始化脚本只新建缺失文件，不覆盖现有密码或加密密钥，也不打印内容。`secrets/` 目录为 0700；目录内文件允许容器的非 root Node 用户读取，通过目录权限阻止宿主机其他用户读取。不要把该目录设成共享可访问目录。Compose 文件型 secret 实际采用绑定挂载，不会按 YAML 的 uid/gid/mode 重映射宿主权限，因此上面的目录和文件权限需要保留。密钥和密码通过 Compose secrets 挂载，未写进 `.env`、镜像或源码。`vault_key` 为 32 字节随机密钥的 base64，用于加密验证码和登录会话，保留原文件以便恢复后会话仍然有效。

先启动 PostgreSQL，再执行迁移，迁移成功后 API 和 maintenance（定期清理过期验证码、会话、限流计数和使用统计明细）启动；API 健康后启动 Caddy。数据库存入 Docker 命名卷 `mona-online_postgres_data`。Caddy 自动申请和续期 HTTPS 证书，证书状态存入自己的命名卷。未启用请求正文或访问日志；容器运行日志有容量限制。

API 的 `TRUST_PROXY=true` 仅用于本包的单层 Caddy 入口；Caddy 用连接来源地址覆盖 `X-Forwarded-For`，用于邮箱请求限流。不要把 API 的 8080 端口直接开放公网。若增加 CDN 或额外反代，需先重新配置可信代理链，否则所有访问会按 CDN 地址计数。

客户端“在线账号”填写 `https://你的域名`，注册或登录后可上传加密后的 Cookie。服务器按「用户 + 平台 + 游戏账号 UID」保存密文，明文只有平台和 UID；忘记解密密码时云端 Cookie 无法找回，只能重新上传。删除云端 Cookie 不清理客户端原库存。

客户端通过 `GET /v1/legal` 一次读取用户协议和隐私政策，并在本机缓存 72 小时。使用现有手法管理口令打开 `/admin/dsl`，在侧栏进入「协议管理」即可编辑和保存两份正文。正文随数据库备份，客户端在缓存到期后再次打开时读取新版本。

### 感谢名单

普通版每次打开「感谢名单」时读取 `GET /v1/credits`。用现有手法管理口令登录 `/admin/dsl`，在「感谢名单」里修改或清空致谢语，按组添加、排序或删除姓名。赞助还可填写徽章并选颜色。保存后，玩家下次进入页面就能看到变更。空分组自动隐藏。

部署时运行迁移 `018_credits.sql`，首次只写入致谢语，三组名单均为空。名单随数据库备份。后台通过 `GET /v1/admin/credits` 读取版本和内容，`PUT` 保存时检查版本。若有人先保存，先保留自己的修改，再刷新合并。

## 配置

| 项目 | 配置位置／意义 |
| --- | --- |
| 域名与证书邮箱 | `.env` 的 `SERVICE_DOMAIN`、`ACME_EMAIL` |
| 邮件服务 | `SMTP_HOST`、`SMTP_PORT`、`SMTP_USER`、`MAIL_FROM`；密码在 `secrets/smtp_password` |
| SMTP TLS | 587 通常使用 `SMTP_SECURE=false`、`SMTP_REQUIRE_TLS=true`；465 通常使用 `SMTP_SECURE=true`；以邮件供应商要求为准 |
| 会话有效期 | `SESSION_TTL_DAYS`，默认 30 天 |
| 验证码 | `OTP_TTL_SECONDS` 默认 600 秒，`OTP_RESEND_SECONDS` 默认 60 秒 |
| 清理间隔 | `MAINTENANCE_POLL_MS` 默认 60000 毫秒 |
| CORS | 原生客户端／桌面本地代理不需要填写；仅确实使用浏览器直连时填写精确 Origin，以逗号分隔，不使用通配符 |
| 本机诊断 | API 仅在服务器 `127.0.0.1:18080` 额外监听；`LOCAL_API_PORT` 可改 |
| 数据库连接 | `secrets/database_url`；内置 PostgreSQL 的密码对应 `secrets/db_password` |
| 使用统计页面 | `https://你的域名/admin/stats`，口令是 `secrets/usage_stats_admin_token` 的内容；文件为空时页面拒绝所有访问 |

如仅做本机 HTTP 调试，可在配置好 SMTP 后执行 `docker compose up -d --build db migrate api maintenance`，访问 `http://127.0.0.1:18080/healthz`。该地址只在服务器本机可用，不作为公网部署地址。

## 使用统计

客户端匿名上报每天用过哪些功能，接口是 `POST /v1/usage-stats`，不需要登录。库里只有匿名安装 ID、功能 ID、平台、版本和日期，不保存 IP；限流计数只在 API 进程内存里，重启后清零。按天的明细保留 400 天，由 maintenance 自动删除；累计人数另存，不随明细删除。单人配装和四人轴计算的记录还带角色 ID，只接受部署包里 `server/usage-stats-characters.mjs` 名单中的角色。

打开 `https://你的域名/admin/stats`，输入 `secrets/usage_stats_admin_token` 的内容即可查看。口令只保存在当前浏览器标签页。更换口令：改写该文件后执行 `docker compose up -d api`。从旧版本升级时，先重新运行一次初始化脚本补出这个文件，并按上面的命令设好权限。

## 云档案同步

修订上传 `PUT /v1/profiles/<id>/revisions` 的 JSON 请求体上限为 64 MiB，历史记录 `POST /v1/profiles/<id>/history` 仍为 16 MiB。使用 Nginx 时为两个路径分别设置 `client_max_body_size 64m;` 和 `client_max_body_size 16m;`。修订上传超限时应返回 HTTP 413 和 JSON 错误体 `{"error":{"code":"BODY_TOO_LARGE","message":"云档案过大，请减少同步内容后重试。"}}`，以便旧版手机客户端也能显示提示。

## 问题反馈

客户端提交接口是 `POST /v1/feedback`，不需要登录，同一来源 IP 每小时最多 10 次（只在 API 进程内存里计数，重启清零）。后台页面是 `https://你的域名/admin/feedback`，口令和使用统计相同（`secrets/usage_stats_admin_token`），两页顶部可以互相切换。规格见 `docs/specs/feedback/spec.md`。

库里存玩家填写的文字、联系方式、软件版本、平台、补丁号和附件，不存 IP、UID 或账号。Debug 导出包里有玩家的圣遗物数据。反馈标成「已解决」或「忽略」满 90 天后，maintenance 删除附件，文字保留到在后台删除为止。

附件直接存在 PostgreSQL 里，`backups/*.dump` 也会带上，备份体积随附件增长；已经备份出去的附件不受 90 天删除影响，按备份的保留期限处理。单次提交的请求体最大 36 MB；API 接收一个请求最长 120 秒（和客户端超时一致）。

另有两个全局上限（`src/feedback.mjs` 的 `FEEDBACK_CAPACITY`）：超过 64 KB 的提交（带附件的）同时最多接收 2 个、每个 IP 1 个，超出返回 503"提交的人太多，请稍后再试"，纯文字提交不受影响；库里附件总量最多 2 GB，超出后带附件的提交返回 503"附件空间已满，请去掉附件后再提交"，只带文字的仍然收。腾空间的办法是在后台结案（90 天后删附件）或直接删除反馈。服务器磁盘装不下 2 GB 附件加备份时，先改小这个值再部署。

### 首次启用

1. 按"更新与排查"升级服务：备份、解压新部署包、复制 `.env` 和 `secrets/`、构建、迁移（`014_feedback.sql` 新建两张表）、启动。没有新的 secret 和环境变量。
2. 服务前面如果还有 Nginx 等反代，放行 `/v1/feedback`、`/v1/admin/feedback` 和 `/admin/`，请求体上限至少 36 MB（Nginx 是 `client_max_body_size 36m;`）。仓库自带的 Caddyfile 不用改。
3. 验证接口（不写入数据）。应返回 400，提示"问题类型不正确"：

```bash
curl -s -X POST https://api.example.com/v1/feedback -H 'Content-Type: application/json' -d '{}'
```

4. 浏览器打开 `https://api.example.com/admin/feedback`，输入口令，能看到空列表。
5. 服务端确认可用后，在 `.env.development.yaml` 里把 `MONA_FEEDBACK_URL` 填成服务根地址，再按 `docs/dev/release-checklist.md` 构建客户端。留空时应用里没有反馈入口。

使用统计新增了 `page.feedback` 和 `action.feedback-submit`，所以服务端要先于客户端部署，否则新客户端的统计上报会被整批拒绝。

### 本机试用

不需要 PostgreSQL 和邮件配置，数据在内存里，退出即清空：

```bash
cd online-service && npm ci && node scripts/local-preview.mjs
```

打开 `http://127.0.0.1:18095/admin/feedback`，口令 `local-preview`。要让开发版应用提交到这里，把 `MONA_FEEDBACK_URL` 和 `MONA_USAGE_STATS_URL` 临时填成 `http://127.0.0.1:18095`，不要提交这个改动。

## 备份与恢复

```bash
bash scripts/backup.sh
```

备份输出到 `backups/*.dump`，权限为当前用户私有；它包含账号邮箱、用户名、密码哈希、云端档案和客户端加密后的 Cookie 密文。另行安全保存 `secrets/`、`.env` 和包版本；数据库备份无法替代加密密钥备份。可由服务器定时任务调用该脚本，备份保留期限及异地存储由部署者设置。

恢复操作会替换当前数据库内容。先完成当前数据库备份，确认要使用的备份文件，再停写并执行：

```bash
docker compose stop caddy api maintenance
docker compose exec -T db pg_restore -U mona -d mona --clean --if-exists --no-owner < backups/要恢复的备份.dump
docker compose run --rm migrate
docker compose up -d api maintenance caddy
```

恢复到新服务器时，先还原同一份 `secrets/` 和 `.env`，只启动 `db`，再运行上述恢复命令。保留同一 `vault_key`，否则已签发的会话和未用完的验证码无法解密，用户需要重新登录。Cookie 密文由用户的解密密码保护，与 `vault_key` 无关。不要在运行中直接替换加密密钥；本版未提供在线密钥轮换工具。不要用 `docker compose down -v` 作为普通更新命令。

## 更新与排查

升级前备份，保留 `secrets/`、`.env` 与 Docker 命名卷。将新部署包解压到独立目录，复制同一份私密配置，沿用 Compose 项目名 `mona-online`。停止旧 API 和后台服务，构建新镜像并执行迁移，然后启动新服务。数据库结构回滚应使用对应版本代码与升级前备份。

迁移 `009_profile_revision_retention.sql` 保留已有修订。每个档案下次保存新修订时，服务端保留当前生效版本和其余编号最新的 4 份，冲突副本也占一份。淘汰的修订会删除正文，仅保留识别重复提交所需的记录。计算历史单独保存。

迁移 `010_usage_stats_patch.sql` 为按天统计增加内容补丁号，已有记录的补丁号为空。

从带有服务端 Cookie 托管的旧版本升级时：迁移 `007_cookie_vaults.sql` 会删除旧的托管账号、拉取任务和角色快照，用户需要在客户端重新上传 Cookie。后台服务从 `worker` 改名为 `maintenance`，启动新服务时加 `--remove-orphans` 清掉旧的 `worker` 容器：`docker compose up -d --remove-orphans`。

```bash
docker compose logs --tail 100 api maintenance migrate
curl --fail http://127.0.0.1:18080/healthz
```

邮件失败检查 SMTP 授权、发件人域验证和邮件服务日志；验证码不会写入服务日志。邮件送达需部署后实测。

本包未包含云账号、SMTP 密码、加密密钥、真实 Cookie、客户端存档或游戏计算数据，也未创建任何云资源。国内与海外账号共用服务协议，实际网络可达性由部署区域决定。数据库可后续替换为私有托管 PostgreSQL，但需同步修改 `database_url`、网络与 Compose 数据库依赖。

## 构建依据

- [Docker Compose 启动顺序](https://docs.docker.com/compose/how-tos/startup-order/)
- [Docker Compose secrets](https://docs.docker.com/compose/how-tos/use-secrets/)
- [文件型 secret 的权限行为](https://docs.docker.com/reference/compose-file/services/#secrets)
- [Caddy 自动 HTTPS](https://caddyserver.com/docs/automatic-https)
- [Caddy 反向代理](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy)

## MONA-DSL 在线分发

在服务部署的 `.env` 中配置独立的随机 `DSL_ADMIN_TOKEN`，重启服务后通过 HTTPS 打开 `/admin/dsl`。直接启动 Node 服务时也可使用 `DSL_ADMIN_TOKEN_FILE`。口令留空时，管理员接口关闭。

在客户端「DSL管理」导出 `.mona-dsl.json`，到管理端选同一角色，添加或替换手法。核对列表和源码后发布该角色的整组手法。删除先进入草稿，发布后生效。管理端用版本号防止覆盖另一位管理员先发布的改动。

先升级在线服务并执行数据库迁移，再分发新版客户端。未启用版本限制时，旧版客户端仍可按角色读取。新版客户端使用已配置的在线服务地址，启动时自动检查全部角色，也可在「DSL管理」直接点「在线更新」。角色选择只影响列表展示。

客户端匿名读取 `GET /v1/dsl-catalog/manifest`，按角色版本、条目 ID 和内容摘要比对本地库。通过 `GET /v1/dsl-catalog/batch?ids=…` 下载新增或修改的手法，每批最多 50 条，ID 用逗号分隔。全部核对通过后一次写入当前本地账户，并同步该服务已下架的手法。自建、导入和其他服务的手法保留。网络或内容校验失败时仍可离线使用原有手法。

在 `/admin/dsl` 解锁后，在侧栏进入「四人轴下发」，上传多人优化导出的 `.mona-axis.json`，填写描述并发布。可替换文件、修改描述或下架。客户端公开目录为 `GET /v1/axis-catalog`，选择后单独读取并导入该轴。目录数据随数据库备份。

## 在线服务版本限制

部署时执行 `016_client_version_policy.sql` 迁移。Compose 的 migrate 服务会自动执行，首次迁移后不限制版本。先确认 Windows 和 Android 都已提供携带 `X-Mona-Update-Version` 的安装包，再用分发管理口令解锁 `/admin/dsl`，进入「版本限制」。

填写发布包对应的四段更新号（`package.json` 中的 `updateVersion`，例如 `8.0.1.0`）。「最低版本」允许该版本及更高版本，「仅限最新版」只允许填入的更新号。每次发布后手动调整，服务端不会自动跟踪发布标签。保存后从下一次请求开始生效，选「不限制」并保存即可恢复访问。

启用限制时，缺失、格式错误或不满足规则的更新号会收到 HTTP 403 和 `CLIENT_UPDATE_REQUIRED`。适用于登录注册、账号资料、云档案、Cookie 保管、手法和四人轴下发、应用内分享接口。已登录会话同样受限，退出登录仍可用。公开分享网页及其下载、协议、反馈、使用统计、管理端和软件更新不受影响。版本号由客户端提供，不能证明安装包的真实性。

## 功能云控

先部署含 `017_feature_policy.sql` 的服务并完成迁移，再分发支持云控的客户端。初始规则为空。在 `/admin/dsl` 解锁后打开「功能云控」，勾选要停用的功能和平台，填写四段更新号范围并保存。上下限都包含在内，留空表示该方向不限。每个功能在 Windows 和 Android 上各有一个独立范围。取消勾选并保存即可恢复。

可分别控制单人配装、四人轴计算、四人配装、动态评分、米游社导入、HoYoLAB 导入、在线手法、在线四人轴、云同步和分享。云同步包含云档案及 Cookie 保管，分享包含应用内的分享管理和手法链接读取。公开分享网页、更新、反馈及本地备份不受影响。停用作用于后续操作，已开始的任务和已有数据保留。

客户端启动时先读取本地规则，随后从 `https://mona.twicedrop.cn/v1/feature-policy` 获取完整规则。回到前台、重新联网和前台每分钟刷新一次。规则不随账号切换，不设过期时间。只有 HTTP 200 且结构正确、修订号更高的规则才会覆盖旧记录。解除全部限制也需要下发更高修订号的空规则。若从旧备份恢复数据库，重新发布时应确保修订号高于客户端曾收到的最大值。

首次启动或清除本地规则后，没有有效规则时允许离线使用。请求超时、断网、错误响应和格式异常均不改变当前状态。在线业务接口也会按客户端上报的平台和更新号检查对应功能。未上报平台或更新号的旧版无法按范围匹配，可另用「版本限制」管理在线访问。两项设置独立，解除功能限制不会解除版本限制。
