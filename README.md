# Agent2API · 阿里云百炼（DashScope）提供商插件

把阿里云百炼（Model Studio / DashScope）接入 [Agent2API](https://github.com/aimod-cc/Agent2API) 统一网关的独立沙箱插件：填 **API 地址 + API Key** 即可添加账号，自动拉取模型目录，并把百炼原生的文生图 / 图生图接口转换为标准 OpenAI `images` 格式。

- 插件 ID：`agent2api-wasm-dashscope`
- 提供商 ID：`dashscope`
- 版本：`0.5.0`（协议 `protocol: 1`，Wasm ABI `1`）
- 运行环境：Wasm 沙箱（`wasm32-unknown-unknown`，无 WASI）
- 许可：[AGPL-3.0-only](LICENSE)

## 安装

### 方式一：从 GitHub 仓库直装（推荐）

在 Agent2API 桌面端打开 **插件 → 更多操作 → 从 GitHub 仓库安装沙箱插件…**，填入：

```
virkingz/agent2api-dashscope
```

宿主会读取本仓库最新的正式 Release（非 Draft），下载其中的 `agent2api-wasm-dashscope-0.5.0-wasm32-unknown-unknown.zip` 并校验后安装。

### 方式二：导入本地 ZIP

在 **插件 → 本地导入** 选择 Release 里的 `agent2api-wasm-dashscope-0.5.0-wasm32-unknown-unknown.zip`。同目录的 `.sha256` 可用于校验完整性：

```powershell
Get-FileHash .\agent2api-wasm-dashscope-0.5.0-wasm32-unknown-unknown.zip -Algorithm SHA256
```

> 本包由仓库自行构建，**未签名**（宿主会以「未验证的第三方插件」提示）。请只安装你信任的构建产物，或按下方「从源码构建」自行打包。

### 方式三：社区收录

仓库已设置 GitHub Topic `agent2api-plugin`，并发布带合规 ZIP 资产的正式 Release，可被 Agent2API 社区收录列表发现（收录由官网后台定时扫描，可能有延迟）。

## 登录：API 地址 + API Key

在「添加账号」中选择 **阿里云百炼（DashScope）**，填写：

| 字段 | 说明 |
| --- | --- |
| **API 地址** | 留空默认 `https://dashscope.aliyuncs.com`（华北2·北京）；支持填写完整地址，带 `/compatible-mode/v1` 等路径后缀会被归一到域名 |
| **API Key** | 百炼控制台创建的 API Key（通常以 `sk-` 开头）；也支持在第二个方法里直接粘贴凭据 JSON 或裸 Key 导入 |

**各地域的 Key 相互独立、不能跨地域使用**，地址与 Key 必须属于同一地域。插件保存前会用模型目录接口做一次在线校验（按量付费与 Token Plan 为 `GET {地址}/compatible-mode/v1/models`；Coding Plan 为 `GET {地址}/v1/models`）。按量付费、Token Plan、Coding Plan 三者的 Key 互不通用。

### 支持的服务地址

| 地域 / 套餐 | API 地址 |
| --- | --- |
| 华北2（北京） | `https://dashscope.aliyuncs.com` |
| 新加坡（国际站） | `https://dashscope-intl.aliyuncs.com` |
| 美国（弗吉尼亚） | `https://dashscope-us.aliyuncs.com` |
| 中国香港 | `https://cn-hongkong.dashscope.aliyuncs.com` |
| Token Plan 国内站 | `https://token-plan.cn-beijing.maas.aliyuncs.com` |
| Token Plan 国际站 | `https://token-plan.ap-southeast-1.maas.aliyuncs.com` |
| Coding Plan 国内站 | `https://coding.dashscope.aliyuncs.com`（OpenAI 兼容前缀 `/v1`） |
| Coding Plan 国际站 | `https://coding-intl.dashscope.aliyuncs.com`（OpenAI 兼容前缀 `/v1`） |

> 只有上面列出的 8 个域名被写入 `wasm.json` 的精确 `origins` 白名单；其他业务空间专属域名（`{WorkspaceId}.*.maas.aliyuncs.com`、`trial.*.maas.aliyuncs.com` 等）未声明，无法直连。阿里云官方文档中 Token Plan 的专属域名只有国内站北京与国际站新加坡两个（其他 `token-plan.<region>` 域名解析到通配网关，不是 Token Plan 服务）；`coding.dashscope.aliyuncs.com` 与 `coding-intl.dashscope.aliyuncs.com` 是 Coding Plan 的专属域名，已一并加入白名单。

## 能力

### 模型目录

登录后自动调用模型目录接口拉取该账号可见的模型（按量付费与 Token Plan 为 `/compatible-mode/v1/models`，Coding Plan 为 `/v1/models`），结果缓存 10 分钟，可在模型管理中手动刷新。同时会把内置的 **21 个百炼图像型号** 合并进目录（仅按量计费地址；Token Plan / Coding Plan 不合并），并标注 `kind: "image"`、`supports_image_generation` / `supports_image_editing`：

- **千问图像 Qwen-Image**：`qwen-image-3.0-pro`、`qwen-image-3.0`、`qwen-image-2.1-pro`、`qwen-image-2.1-turbo`、`qwen-image-2.0-pro`（含日期快照）、`qwen-image-2.0`（含日期快照）——文生图 + 图生图
- **万相 Wan**：`wan2.7-image-pro`、`wan2.7-image`、`wan2.6-image`（文生图 + 图生图）；`wan2.6-t2i`、`wan2.5-t2i-preview`、`wan2.2-t2i-plus/flash`、`wan2.1-t2i-plus/turbo`（仅文生图）；`wan2.5-i2i-preview`、`wanx2.1-imageedit`（仅图生图）

对话模型直接透传 OpenAI 兼容接口（按量付费与 Token Plan 为 `/compatible-mode/v1/chat/completions`，Coding Plan 为 `/v1/chat/completions`；流式 SSE、工具调用、图片输入、思考字段、真实用量统计）。

### 图像生成与编辑（标准 OpenAI images 接口）

百炼在共享域名上**没有** OpenAI 兼容的生图端点（`/compatible-mode/v1/images/generations` 实测 404），插件因此把网关收到的标准 OpenAI images 请求转换为百炼原生同步接口：

```
POST {origin}/api/v1/services/aigc/multimodal-generation/generation
```

| 网关端点 | 说明 |
| --- | --- |
| `POST /v1/images/generations` | 文生图：`model` + `prompt` |
| `POST /v1/images/edits` | 图生图 / 图像编辑：multipart 的参考图在进入插件前已由宿主转换为 `data:{mime};base64,...`，插件按模型要求组装为百炼原生 `content` |

转换细节：

- **尺寸**：OpenAI 的 `1024x1024` 转为百炼原生的 `1024*1024`；`1K` / `2K` / `4K` 透传给支持的型号（如 `wan2.7-image` 系列）；宽高范围 64–4096。
- **数量**：`n` 上限随型号不同（千问图像 6，其余 4）。
- **参考图**：支持 `data:` Base64 或公网 URL；千问图像 3.0 最多 3 张，其余千问图像与万相最多 10 张。`wan2.6-image` 的 content 顺序为文本在前，其余型号为图片在前。
- **可选参数**：`output_format`（`png` / `jpeg` / `webp`）、`output_compression`（仅 jpeg，0–100）、`quality`（`auto` / `standard`）、`background`（`auto` / `opaque`）。`mask`、`style`、`input_fidelity`、`partial_images` 会被明确拒绝（返回 400），不会静默忽略。
- **结果下载**：百炼返回的图片 URL 仅 24 小时有效，插件在请求内立刻经宿主 `resources.fetch_public` 下载并封存为资源，由宿主回填为 OpenAI 标准的 `b64_json`。
- **错误映射**：内容审核（`DataInspectionFailed` 等）→ `content_blocked`；`Throttling` / 余额不足 → `quota_limited`；401/403 → `token_expired`；其他按上游状态归类。若请求被宿主在发送前拒绝，会返回 `image_request_not_sent` 并说明「未消耗额度」。

## 从源码构建

仓库自带插件所需的最小依赖：`vendor/agent2api-wasm-sdk`（官方 WASM SDK 拷贝）与 `vendor/provider-protocol`（仅测试用的协议类型），因此无需克隆官方大仓库即可编译。

前置：Rust 工具链（含 `wasm32-unknown-unknown` 目标）与 Node.js（仅用于打包脚本，无 npm 依赖）。

```bash
rustup target add wasm32-unknown-unknown
cargo test                      # 3 个单元测试：握手元数据、端点/权限声明与 Coding Plan 地址
node scripts/build.mjs          # 生成 dist/agent2api-wasm-dashscope-0.5.0-wasm32-unknown-unknown.zip 及 .sha256
```

Windows 上如果默认 MSVC 工具链缺少 `link.exe`，可使用已装好的 GNU 工具链：

```powershell
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
node scripts/build.mjs
```

打包产物结构：

```
pack.json                插件清单（id、版本、提供商、入口、图标、主页）
wasm.json                权限声明（requires / origins / memory_mib / concurrency）
dashscope.wasm           Wasm 入口（wasm32-unknown-unknown）
assets/logo.png          插件图标
```

## 目录结构

```
pack.json                插件清单
wasm.json                宿主能力与域名白名单
Cargo.toml / Cargo.lock   Rust 包与锁定依赖
src/lib.rs               导出 provider 入口
src/provider.rs          方法分发、元数据与测试
src/provider/account.rs  账号归一化、在线校验、身份与视图
src/provider/endpoint.rs 受支持的 8 个 API 地址
src/provider/login.rs    多语言「API 地址 + API Key」表单
src/provider/models.rs   模型目录拉取与缓存
src/provider/images.rs   百炼生图/图生图适配与内置图像型号
src/provider/chat.rs     OpenAI 兼容流式对话
src/provider/client.rs   HTTP 客户端与错误判定
src/provider/errors.rs   错误分类与错误规则
scripts/build.mjs        零依赖构建 + 打包脚本
scripts/zip.mjs          自写 ZIP 写入器
vendor/                  内嵌的官方 SDK 与协议类型
```

## 已知限制

- 仅支持 `https://` 且在上表 8 个域名内的 API 地址；业务空间专属域名不可用。
- 只支持百炼的**同步**图像接口；异步任务接口（`X-DashScope-Async`）与视频生成不在本插件范围内。
- 模型目录中的图像型号为内置静态清单（远程 `/models` 通常不返回图像模型），百炼上线新图像型号后需要更新插件。
- Token Plan / Coding Plan 套餐地址不混入内置图像型号清单，只展示套餐自己的模型目录。
- Coding Plan 仅支持对话，不提供文生图 / 图生图接口（调用会返回 400 `image_not_supported`）；其 `/v1/models` 是公开目录，登录时无法用它校验 Key，错误 Key 会在首次对话时返回 401。
- 未签名第三方插件：宿主会提示来源未验证。

## 许可与致谢

本插件以 [AGPL-3.0-only](LICENSE) 发布。`vendor/agent2api-wasm-sdk` 与 `vendor/provider-protocol` 来自 [ProvidersPlugin/Agent2Providers](https://github.com/ProvidersPlugin/Agent2Providers)（AGPL-3.0-only），此处内嵌以便独立构建；打包脚本改编自其 `wasm/build.mjs`。接口细节参考阿里云百炼 Model Studio 官方文档。
