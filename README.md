# Codex 额度小组件

[English](README.en.md)

Codex 额度小组件是一个桌面悬浮工具。它通过本机已登录的 Codex 读取额度信息，并用面板或悬浮球展示 5 小时额度、周额度、上周与本周额度估算、剩余重置次数、刷新时间和重置时间。

### 功能介绍

- 面板模式：三个数据栏可分别选择 5 小时窗口、周窗口、重置次数或额度估算，并允许重复。
- 套餐默认：Plus 为“5 小时窗口 / 周窗口 / 额度估算”，其他或未知套餐为“额度估算 / 周窗口 / 重置次数”。
- 仪表与悬浮球：可在设置中选择展示 5 小时额度或周额度，新配置默认周额度。
- 边缘吸附：悬浮球可贴靠屏幕左右边缘，减少遮挡。
- 状态颜色：正常为绿色，偏低为黄色，不足、耗尽或错误为红色，读取中为蓝色。
- 自动刷新：默认每 5 分钟刷新一次，也会根据额度重置时间补充刷新。
- 自动更新：默认开启，通过 GitHub Releases 下载并安装更新。
- 开机自启：默认关闭，可在设置中开启，仅对当前用户生效。
- macOS 菜单栏模式：可隐藏 Dock 图标，仅保留顶部菜单栏图标作为应用入口。
- 主题切换：设置中可选择主题。
- 中英文界面：设置中可切换中文和 English，默认中文。

### 主题展示

#### 默认主题

<table>
  <tr>
    <td rowspan="2" style="text-align: center;"><strong>面板</strong><br><img src="docs/assets/ui_panel_theme_default.png" alt="默认主题面板" width="390"></td>
    <td style="text-align: center;"><strong>悬浮球</strong><br><img src="docs/assets/ui_ball_theme_default.png" alt="默认主题悬浮球" height="88"></td>
  </tr>
  <tr>
    <td style="text-align: center;"><strong>吸附</strong><br><img src="docs/assets/ui_dock_theme_default.png" alt="默认主题悬浮球吸附" height="88"></td>
  </tr>
</table>

#### 基础主题 1

<table>
  <tr>
    <td rowspan="2" style="text-align: center;"><strong>面板</strong><br><img src="docs/assets/ui_panel_theme_basics1.png" alt="基础主题 1 面板" width="390"></td>
    <td style="text-align: center;"><strong>悬浮球</strong><br><img src="docs/assets/ui_ball_theme_basics1.png" alt="基础主题 1 悬浮球" height="88"></td>
  </tr>
  <tr>
    <td style="text-align: center;"><strong>吸附</strong><br><img src="docs/assets/ui_dock_theme_basics1.png" alt="基础主题 1 悬浮球吸附" height="88"></td>
  </tr>
</table>

#### 基础主题 2

<table>
  <tr>
    <td rowspan="2" style="text-align: center;"><strong>面板</strong><br><img src="docs/assets/ui_panel_theme_basics2.png" alt="基础主题 2 面板" width="390"></td>
    <td style="text-align: center;"><strong>悬浮球</strong><br><img src="docs/assets/ui_ball_theme_basics2.png" alt="基础主题 2 悬浮球" height="88"></td>
  </tr>
  <tr>
    <td style="text-align: center;"><strong>吸附</strong><br><img src="docs/assets/ui_dock_theme_basics2.png" alt="基础主题 2 悬浮球吸附" height="88"></td>
  </tr>
</table>

#### 基础主题 3

<table>
  <tr>
    <td rowspan="2" style="text-align: center;"><strong>面板</strong><br><img src="docs/assets/ui_panel_theme_basics3.png" alt="基础主题 3 面板" width="390"></td>
    <td style="text-align: center;"><strong>悬浮球</strong><br><img src="docs/assets/ui_ball_theme_basics3.png" alt="基础主题 3 悬浮球" height="88"></td>
  </tr>
  <tr>
    <td style="text-align: center;"><strong>吸附</strong><br><img src="docs/assets/ui_dock_theme_basics3.png" alt="基础主题 3 悬浮球吸附" height="88"></td>
  </tr>
</table>

### 使用教程

1. 安装并登录 Codex。
2. 启动本应用。
3. 首次启动后，应用会自动探测本机 `codex` 或 `codex.exe`。
4. 如果读取失败，打开设置，手动选择 `codex` 或 `codex.exe` 路径。
5. 查看主面板中的三个数据栏；需要时可在设置中调整每栏内容和仪表窗口。
6. 点击圆形按钮切换悬浮球模式；双击悬浮球可回到面板。

### 设置说明

- Codex 路径：留空时自动探测；填写后优先使用该路径。
- 自动更新：关闭后不会检查、下载或安装 GitHub Releases 更新 (可能需要配置本地代理)。
- 自动更新代理：用于 GitHub 自动更新和 ChatGPT 额度过期时间接口，不影响 Codex CLI 主额度读取。支持 `http://`、`https://`、`socks5://`。
- 开机自启：登录系统后自动启动本应用，仅当前用户生效。
- 隐藏 Dock 图标：仅 macOS 显示。保存后立即隐藏或恢复 Dock 图标，隐藏时仍可通过顶部菜单栏图标显示窗口或退出。
- 刷新分钟：自动刷新间隔，范围为 `1-1440`。
- 主题：可选择默认主题、基础主题 1、基础主题 2、基础主题 3，保存后重启仍保留。
- 语言：可选择中文或 English。
- 仪表窗口：选择仪表和悬浮球展示 5 小时额度或周额度，默认周额度。
- 数据栏 1/2/3：每栏可选择 5 小时窗口、周窗口、重置次数或额度估算，允许重复。未自定义时按套餐采用默认布局；保存自定义后不再随套餐变化。
- 数据缺失：所选 5 小时窗口或其他数据不可用时显示 `--`，不会自动替换成另一项。

### 额度估算与计算公式

额度估算表示“100% 周额度对应的 Token API 等价值”，用于观察周额度的大致价值，不是 OpenAI 实际账单。界面将达到样本和跨度门槛的结果四舍五入为整数美元；门槛不足时显示 `--`。

#### 数据来源与周期

应用首次流式扫描 `CODEX_HOME/sessions` 和 `CODEX_HOME/archived_sessions` 最近 16 天的本地会话日志，后续刷新在进程内复用未变化的 rollout。文件增长时会流式重读整个旧前缀并校验内容摘要，一致时只解析新增部分；因此增量刷新仍有旧内容的读取开销，但省去重复解析。文件被截断、重写或尾行不完整时自动完整重读。读取失败或提前结束时不提交不完整缓存。摘要仅用于检测普通日志重写，不作为安全认证机制。

扫描只提取模型、Token 用量、周额度百分比、重置时间及本机 reserve 活动时间，跨文件事件排序保留亚秒时间精度。同一 rollout 在归档移动期间出现重复副本时只读取较新的文件。累计 Token 指纹用于文件内费用去重：首次有效事件计费一次，缺少有效时间或周额度的记录不占用指纹；同一用量后补的百分比或重置时间变化仍保留，已计价用量不重复计费，原费用未知时仍保持未知。完全重复的额度记录忽略。`event_msg/token_count` 的 `rate_limits.limit_name`（兼容 `limitName`）严格等于 `gpt-reserve` 时，只保存有效活动时间，不计费、不占用主额度去重指纹、不形成估算周期；无需可计价模型或周窗口，重复计量记录仍可提供活动证据。

周窗口按 `10080` 分钟识别；30 分钟内漂移的重置时间视为同一周期，当前周期允许与实时重置时间相差 2 小时，上周期取此前最近的有效周期。本周期尚无本地事件时，仍可展示上周期估值；此时候选重置时间须早于实时重置时间超过 2 小时，再按最近活动时间选择。

`codex-auto-review` 按 GPT-5.4 价格估算，正常参与费用累计和候选计算。其他无法公开计价的模型不会猜价，并会切断当前样本段。新样本段从新的额度百分比和费用基线开始，避免未知模型影响后续估算。

#### 内置价格表

价格表更新于 `2026-12-13`。下表为标准 API 短上下文价格，单位为美元／百万 Token。

| 模型 | 输入 | 缓存读取 | 缓存写入（30 分钟） | 输出 |
|---|---:|---:|---:|---:|
| [GPT-6.3 Astra](https://developers.openai.com/api/docs/models/gpt-6.3-astra) | 8 | 0.40 | 10 | 40 |
| [GPT-6.2 Sol](https://developers.openai.com/api/docs/models/gpt-6.2-sol) | 2 | 0.10 | 2.50 | 10 |
| [GPT-6.2 Astra](https://developers.openai.com/api/docs/models/gpt-6.2-astra) | 8 | 0.40 | 10 | 40 |
| [GPT-6 Astra](https://developers.openai.com/api/docs/models/gpt-6-astra) | 10 | 1 | 12.50 | 50 |
| [GPT-6.1 Sol](https://developers.openai.com/api/docs/models/gpt-6.1-sol) | 2 | 0.10 | 2.50 | 10 |
| [GPT-6.1 Terra](https://developers.openai.com/api/docs/models/gpt-6.1-terra) | 1 | 0.05 | 1.25 | 5 |
| [GPT-6 Sol](https://developers.openai.com/api/docs/models/gpt-6-sol) | 2 | 0.20 | 2.50 | 10 |
| [GPT-6 Luna](https://developers.openai.com/api/docs/models/gpt-6-luna) | 0.10 | 0.01 | 0.125 | 0.50 |
| [GPT-5.6 Sol](https://developers.openai.com/api/docs/models/gpt-5.6-sol) | 4 | 0.4 | 5 | 20 |
| [GPT-5.6 Terra](https://developers.openai.com/api/docs/models/gpt-5.6-terra) | 2 | 0.2 | 2.50 | 12 |
| [GPT-5.6 Luna](https://developers.openai.com/api/docs/models/gpt-5.6-luna) | 0.2 | 0.02 | 0.25 | 1.2 |
| [GPT-5.5](https://developers.openai.com/api/docs/models/gpt-5.5) | 5 | 0.5 | 缺价 | 30 |
| [GPT-5.4](https://developers.openai.com/api/docs/models/gpt-5.4) | 2.5 | 0.25 | 2.50 | 15 |

GPT-6 系列按正式模型 ID 匹配。GPT-5.4（含 `codex-auto-review`）沿用普通输入价估算缓存写入。估算不区分 12 小时缓存、Fast、Ultrafast、Batch、Flex 或区域费率。

#### 行业专用模型

以下费率来自 [OpenAI 专用模型价目表](https://developers.openai.com/api/docs/pricing#specialized-models)。部分医疗、法律和科研费率为促销价，至少持续至 2026 年 12 月 31 日。

| 模型 ID | 输入 | 缓存读取 | 缓存写入（30 分钟） | 输出 | 长上下文 |
|---|---:|---:|---:|---:|---|
| `gpt-6-cyber` | 20.00 | 2.00 | 25.00 | 100.00 | 已公布 |
| `gpt-5.6-cyber` | 12.50 | 1.25 | 15.625 | 75.00 | 缺价 |
| `gpt-5.5-cyber-preview` | 12.50 | 1.25 | 缺价 | 75.00 | 缺价 |
| `gpt-6-rosalind` | 10.00 | 1.00 | 12.50 | 50.00 | 已公布 |
| `gpt-rosalind-research` | 5.00 | 0.50 | 缺价 | 25.00 | 缺价 |
| `gpt-rosalind-discovery` | 5.00 | 0.50 | 缺价 | 25.00 | 缺价 |
| `gpt-6.2-astra-law` | 8.00 | 0.40 | 10.00 | 40.00 | 已公布 |
| `gpt-6-astra-law` | 10.00 | 1.00 | 缺价 | 50.00 | 已公布 |
| `gpt-6.3-astra-healthcare` | 8.00 | 0.40 | 10.00 | 40.00 | 已公布 |
| `gpt-6.2-astra-healthcare` | 8.00 | 0.40 | 10.00 | 40.00 | 已公布 |
| `gpt-6.2-sol-healthcare` | 2.00 | 0.10 | 2.50 | 10.00 | 已公布 |
| `gpt-6-astra-healthcare` | 10.00 | 1.00 | 缺价 | 50.00 | 已公布 |
| `gpt-6.1-sol-healthcare` | 2.00 | 0.10 | 缺价 | 10.00 | 已公布 |
| `gpt-6.1-terra-healthcare` | 1.00 | 0.05 | 1.25 | 5.00 | 已公布 |
| `gpt-6-luna-healthcare` | 0.10 | 0.01 | 0.125 | 0.50 | 已公布 |

仅当实际用量涉及缺价项目时，整条记录才记为未计价并中断当前样本段。例如，`gpt-6-astra-law` 没有缓存写入时可正常计价。`gpt-5.6-cyber` 输入超过 `272000` Token 时缺少长上下文费率，不能套用下方倍率。

#### 单次事件费用

变量定义：

- `I`：输入 Token。
- `C`：缓存输入 Token。
- `W`：缓存写入 Token。
- `O`：输出 Token。
- `P_in`、`P_cached`、`P_write`、`P_out`：对应模型的每百万 Token 价格。

```text
U = max(I - C - W, 0)

I <= 272000 时：m_in = 1，m_out = 1
I > 272000 时： m_in = 2，m_out = 1.5

Cost = [m_in × (U × P_in + C × P_cached + W × P_write)
        + m_out × O × P_out] / 1,000,000
```

缓存输入和缓存写入先从输入 Token 中扣除。推理 Token 已包含在输出统计关系中，不再单独叠加。估算不包含工具调用费用。

#### 周额度稳健估算

应用按相邻百分比增长构造增量候选。令 `C_i` 为该区间累计的本地可计价美元，`ΔP_i` 为周额度已用百分点增量：

```text
E_i = 100 × C_i / ΔP_i
100% 周额度 API 等价值 = weightedMedian(E_i, weight = ΔP_i)
```

每个周周期的首个有效百分点跳变缺少完整费用基线，因此记为未计价且不参与估值；该规则优先于跨设备判断。之后，账号百分比继续增长时，取上一条主额度计量时间与不晚于当前事件的最新 `gpt-reserve` 活动时间中的较晚者；距该时间达到 `15` 分钟，边界增量才记为“疑似跨设备区间”、不参与估值，并从新基线继续采样。没有 reserve 记录时沿用主额度计量间隔；reserve 的费用、百分比和重置时间始终不参与主额度估值。这是本机活动空档的启发式判断，不能确认其他设备是否同时使用。跨设备推断不依据候选金额高低；高成本、低成本、短时突发和模型切换产生的有效候选都参与加权中位数。无效候选只记为未计价。

有效跨度统计全部有效候选实际覆盖百分点区间的并集长度；重叠区间只计算一次，未观察区间不会被填补。仅当至少包含 `3` 个样本、唯一覆盖跨度至少 `2%`，且加权中位数为正数和有限值时展示金额。模型组合、长上下文比例、缓存命中和样本分布变化仍会使估算值发生变化。

### 隐私说明

本应用只调用本机已有的 Codex，并复用本机登录状态读取额度。本应用不会要求输入或保存 Token。额度估算只读取本地会话日志中的结构化计量字段，不读取会话正文，不上传会话日志或估算数据。解析缓存和估算结果仅保存在当前进程内存中，应用退出后清空，不写入磁盘。

### 社区

- [LINUX DO](https://linux.do)

### 常见问题

**找不到 Codex CLI**

在设置中手动选择 `codex` 或 `codex.exe`。应用会优先使用设置中的路径，其次读取 `CODEX_CLI_PATH`，再尝试系统 `PATH` 和常见安装目录。macOS 还会自动探测 `~/.nvm/versions/node/*/bin/codex`，并为 Codex 子进程补充对应的 Node 路径，Finder 启动时无需加载 `.zshrc`。也可按 [Codex CLI 官方说明](https://developers.openai.com/codex/cli/)安装独立版。

**额度读取失败**

确认 Codex 已安装、可运行并已登录。可以在终端运行 `codex` 检查登录状态。

**自动更新慢或失败**

自动更新依赖 GitHub Releases。如果网络不可达，在设置中配置自动更新代理。

**开机自启未生效**

关闭后重新开启一次开机自启，并确认系统启动项或登录项没有禁用本应用。本功能不需要管理员权限。

### 本地开发

建议使用 Node.js 24 LTS 和 Rust 1.88.0，与 CI 和发布流程保持一致。

`npm run check` 包含前端检查、npm 安全审计和 Rust 检查。npm 审计遇到临时网络错误时最多尝试 3 次。发现高危或严重漏洞，或审计无法完成时，检查失败。

安装依赖：

```powershell
npm install
```

启动开发模式：

```powershell
npm run tauri:dev
```

构建前端：

```powershell
npm run build
```

检查 Rust：

```powershell
cargo check --manifest-path src-tauri/Cargo.toml
```

运行 Rust 测试：

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

生成 Windows NSIS 安装包：

```powershell
npm run tauri:build:nsis
```

生成 macOS Apple Silicon 安装包和更新包：

```powershell
npm run tauri:build:mac:aarch64:updater
```

生成 macOS Intel 安装包和更新包：

```powershell
npm run tauri:build:mac:x64:updater
```

生成 GitHub Release 产物：

```powershell
npm run release:github
```

Release 产物命名：

```txt
codex-widget_{version}_windows_x64-setup.exe
codex-widget_{version}_windows_x64-setup.exe.sig
codex-widget_{version}_macos_aarch64.dmg
codex-widget_{version}_macos_aarch64.app.tar.gz
codex-widget_{version}_macos_aarch64.app.tar.gz.sig
codex-widget_{version}_macos_x64.dmg
codex-widget_{version}_macos_x64.app.tar.gz
codex-widget_{version}_macos_x64.app.tar.gz.sig
latest.json
```

### 项目结构

```txt
codex-widget/
├─ .github/workflows/   # GitHub Actions 发布流程
├─ docs/assets/         # README 图片资源
├─ src/                 # 前端界面与交互
├─ src-tauri/           # Rust 后端、Tauri 配置和图标资源
├─ scripts/             # 图标生成和发布产物整理脚本
├─ index.html           # Vite 页面入口
├─ package.json         # 前端依赖和 npm 脚本
└─ README.md
```
