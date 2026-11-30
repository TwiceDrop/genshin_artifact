# 问题反馈

Status: done

2026-11-30 开发者同意按建议方案做。表单细节参照绯绯狐工具箱的问题反馈。界面文案 2026-11-30 开发者确认。动手前先读根目录 `AGENTS.md`，它的规则优先于本规格。

## Problem Statement

玩家遇到算错、导入失败或界面问题时，应用里没有提交的地方；开发者拿不到版本、描述和复现材料。

## Solution

应用里加一个「反馈」页。玩家填好后提交到在线服务；开发者在和使用统计同一个后台里查看、改状态、记备注、删除。

## Implementation Decisions

### 共用规则

`server/feedback-rules.mjs` 是类别、状态、长度和大小限制的唯一来源，客户端、服务端、后台页面都以它为准。部署包要带上它。

### 提交接口

`POST /v1/feedback`，不需要登录，请求是 JSON：

| 字段 | 约束 |
| --- | --- |
| `category` | 必填，类别 ID |
| `description` | 必填，5～2000 字 |
| `expected` | 可选，游戏里实际是多少，最多 200 字 |
| `contact` | 可选，最多 60 字 |
| `version` | 必填，软件版本，格式同使用统计 |
| `patch` | 可选，内容补丁号，格式同版本 |
| `platform` | 必填，`windows` 或 `android` |
| `screenshots` | 可选，最多 3 个 `{name, type, data}`；`type` 是 PNG、JPEG 或 WebP；`data` 是 base64；解码后每张最多 5 MB，文件内容要和声明的类型一致 |
| `debug` | 可选，`{name, data}`；Debug 导出文件；解码后最多 10 MB；服务端不解析内容 |

- 文字去掉控制字符（保留换行和制表符）和首尾空白后计长度。
- 成功返回 `201 {"id": 123}`，编号从 1 递增。
- 格式不对返回 400（沿用 `errors.mjs` 的错误结构，中文原因）；超过请求体上限返回 413。
- 同一来源 IP 每小时最多 10 条，超出返回 429。限流先于读取请求体。IP 只在内存里用，不写库、不写日志。
- 请求体超过 64 KB（或没有声明长度）的提交，同时最多接收 2 个、每个 IP 1 个；读请求体之前判断，超出返回 503，不占用该 IP 的次数。64 KB 以内的纯文字提交不占名额。库里附件总量最多 2 GB，超出时带附件的提交返回 503，只带文字的照收。（2026-11-30 开发者要求加上限）
- 不收 UID、在线账号、匿名安装 ID；反馈和使用统计的表之间没有任何关联。

### 后台

- 和使用统计共用一个管理员口令（`usage_stats_admin_token`）和同一个标签页会话，两页顶部可以互相切换。页面地址 `/admin/feedback`。
- 接口都要 `Authorization: Bearer <口令>`：
  - `GET /v1/admin/feedback?status=&category=&page=`：`status` 默认 `new`，可取 `all`；返回 `{items, total, page, pageSize: 50, counts}`，`items` 里是 `{id, createdAt, status, category, preview, version, platform, patch, attachmentCount}`，新的在前；`counts` 是各状态条数。
  - `GET /v1/admin/feedback/:id`：全部字段，加 `{note, updatedAt, closedAt, purgedAt, attachments: [{id, kind: 'screenshot'|'debug', name, type, size}]}`。
  - `PATCH /v1/admin/feedback/:id`：`{status?, note?}`，返回更新后的详情。
  - `DELETE /v1/admin/feedback/:id`：删掉反馈和附件。
  - `GET /v1/admin/feedback/:id/attachments/:attachmentId`：附件原文件，`Content-Disposition: attachment`、`nosniff`。
- 后台页面的内容来自玩家，一律用 `textContent` 写入页面。页面先带口令请求附件，再用 blob 地址显示截图。
- 页面能做：按状态和类别筛选、翻页、看详情和截图、下载附件、改状态、写备注、确认后删除。
- `/admin/feedback` 的写请求是同源请求，来源检查要放行。

### 保留

状态进入「已解决」或「忽略」时记下结案时间；两种结案状态互换或只改备注不重新计时；改回其他状态清掉结案时间。结案满 90 天，由 maintenance 删除附件并记下 `purgedAt`；文字保留，直到管理员删除。

### 客户端

- 路由 `/feedback`，侧边栏「其他」分组一项「反馈」。
- 上报地址是构建常量 `MONA_FEEDBACK_URL`（`.env.development.yaml`）。常量为空时不显示入口，页面不能提交；仓库里默认留空，服务端部署后再填。
- 桌面经本机服务 `POST /api/feedback` 转发，Android 用原生请求，做法同使用统计。
- 只有玩家点提交才发送。Debug 导出包由玩家自己选文件，默认不带。
- 成功后显示反馈编号，可以复制；失败时保留已填内容并给出原因。
- 使用统计新增两个功能 ID：`page.feedback`、`action.feedback-submit`。

## Testing Decisions

- 在线服务 HTTP 接口（现有 PGlite 夹具）：校验拒绝、限流、口令、附件往返字节一致、状态与结案时间、90 天清理、删除、同源写请求。
- 本机转发和客户端发送模块：假网络。
- 路由与功能登记一致性：现有 `tests/usage-stats-features.test.mjs`。

## Out of Scope

- 玩家查看进度、公开列表和管理员公开回复（绯绯狐有，等开发者决定）。
- 给 AI 用的反馈接口。
- 部署、推送、发版。

## Further Notes

待开发者决定（2026-11-30 审查提出，都是新增拦截）：Debug 导出包是否只收 `.json` 文件名。

上线顺序：先部署在线服务，再发填了 `MONA_FEEDBACK_URL` 的客户端。旧服务端遇到没登记的功能 ID 会整批拒绝使用统计上报。
