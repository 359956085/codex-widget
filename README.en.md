# Codex Quota Widget

[简体中文](README.md)

Codex Quota Widget is a desktop floating widget. It reads quota data from your local signed-in Codex and shows 5-hour quota, weekly quota, previous/current weekly quota estimates, reset credits, refresh time, and reset time in a compact panel or floating ball.

### Features

- Panel mode: each of the three data bars can show the 5-hour window, weekly window, reset credits, or quota estimate. Duplicate selections are allowed.
- Plan defaults: Plus uses "5-hour window / weekly window / quota estimate"; other or unknown plans use "quota estimate / weekly window / reset credits".
- Meter and floating ball: choose the 5-hour or weekly quota in settings. New configurations default to weekly quota.
- Edge docking: docks the floating ball to the left or right screen edge.
- Status colors: green for healthy, yellow for low, red for critical, empty, or error, and blue for loading.
- Auto refresh: refreshes every 5 minutes by default and can refresh again after quota reset.
- Auto update: enabled by default and uses GitHub Releases.
- Start at login: disabled by default and can be enabled in settings for the current user.
- macOS menu bar mode: optionally hide the Dock icon and keep the menu bar icon as the app entry point.
- Theme switch: choose a theme in settings.
- Language switch: supports Chinese and English, with Chinese as the default.

### Theme Gallery

#### Default theme

<table>
  <tr>
    <td rowspan="2" style="text-align: center;"><strong>Panel</strong><br><img src="docs/assets/ui_panel_theme_default.png" alt="Default theme panel" width="390"></td>
    <td style="text-align: center;"><strong>Floating ball</strong><br><img src="docs/assets/ui_ball_theme_default.png" alt="Default theme floating ball" height="88"></td>
  </tr>
  <tr>
    <td style="text-align: center;"><strong>Docked</strong><br><img src="docs/assets/ui_dock_theme_default.png" alt="Default theme docked floating ball" height="88"></td>
  </tr>
</table>

#### Basic theme 1

<table>
  <tr>
    <td rowspan="2" style="text-align: center;"><strong>Panel</strong><br><img src="docs/assets/ui_panel_theme_basics1.png" alt="Basic theme 1 panel" width="390"></td>
    <td style="text-align: center;"><strong>Floating ball</strong><br><img src="docs/assets/ui_ball_theme_basics1.png" alt="Basic theme 1 floating ball" height="88"></td>
  </tr>
  <tr>
    <td style="text-align: center;"><strong>Docked</strong><br><img src="docs/assets/ui_dock_theme_basics1.png" alt="Basic theme 1 docked floating ball" height="88"></td>
  </tr>
</table>

#### Basic theme 2

<table>
  <tr>
    <td rowspan="2" style="text-align: center;"><strong>Panel</strong><br><img src="docs/assets/ui_panel_theme_basics2.png" alt="Basic theme 2 panel" width="390"></td>
    <td style="text-align: center;"><strong>Floating ball</strong><br><img src="docs/assets/ui_ball_theme_basics2.png" alt="Basic theme 2 floating ball" height="88"></td>
  </tr>
  <tr>
    <td style="text-align: center;"><strong>Docked</strong><br><img src="docs/assets/ui_dock_theme_basics2.png" alt="Basic theme 2 docked floating ball" height="88"></td>
  </tr>
</table>

#### Basic theme 3

<table>
  <tr>
    <td rowspan="2" style="text-align: center;"><strong>Panel</strong><br><img src="docs/assets/ui_panel_theme_basics3.png" alt="Basic theme 3 panel" width="390"></td>
    <td style="text-align: center;"><strong>Floating ball</strong><br><img src="docs/assets/ui_ball_theme_basics3.png" alt="Basic theme 3 floating ball" height="88"></td>
  </tr>
  <tr>
    <td style="text-align: center;"><strong>Docked</strong><br><img src="docs/assets/ui_dock_theme_basics3.png" alt="Basic theme 3 docked floating ball" height="88"></td>
  </tr>
</table>

### How To Use

1. Install and sign in to Codex.
2. Start this app.
3. The app tries to detect `codex` or `codex.exe` automatically.
4. If reading fails, open settings and choose the `codex` or `codex.exe` path manually.
5. Check the three panel data bars, then adjust each bar and the meter window in settings when needed.
6. Click the circle button to switch to floating ball mode; double-click the ball to restore the panel.

### Settings

- Codex path: leave empty for auto detection, or choose a specific `codex` or `codex.exe`.
- Auto update: when disabled, the app does not check, download, or install GitHub Releases updates. A local proxy may be required.
- Update proxy: used for GitHub updates and the ChatGPT quota expiry API. It does not affect the main Codex CLI quota read. Supports `http://`, `https://`, and `socks5://`.
- Start at login: launches the app after signing in. Current user only.
- Hide Dock icon: available on macOS only. Saving applies the change immediately; the menu bar icon remains available to show the window or quit.
- Refresh minutes: auto refresh interval, from `1` to `1440`.
- Theme: choose Default theme, Basic theme 1, Basic theme 2, and Basic theme 3. The selection persists after restart.
- Language: choose Chinese or English.
- Meter window: choose whether the meter and floating ball show the 5-hour or weekly quota. Weekly is the default.
- Data bars 1/2/3: each bar can show the 5-hour window, weekly window, reset credits, or quota estimate, including duplicates. Plan defaults apply until a custom layout is saved.
- Missing data: if the selected 5-hour window or other source is unavailable, the bar shows `--` and does not substitute another source.

### Quota Estimate Formula

The quota estimate is the Token API equivalent value of 100% weekly quota. It is intended as a rough comparison, not an actual OpenAI bill. Results meeting the sample and span gates are rounded to whole dollars; results below either gate display `--`.

#### Data and cycle selection

On the first refresh, the app streams local session logs from the latest 16 days under `CODEX_HOME/sessions` and `CODEX_HOME/archived_sessions`. Later refreshes reuse unchanged rollouts in memory. When a file grows, the app streams its entire old prefix again to verify its content fingerprint, then parses only the appended portion if it matches. Incremental refreshes therefore still read the old content but avoid parsing it again. Truncated, rewritten, or incomplete-tail files are read again in full. Failed or unexpectedly short reads do not commit incomplete cache entries. Fingerprints detect ordinary log rewrites; they are not a security authentication mechanism.

The scan extracts only model, Token usage, weekly quota percentage, reset time, and local reserve activity times, preserving subsecond timestamps when ordering events across files. If the same rollout briefly exists in both locations during an archive move, only the newer copy is read. Cumulative Token fingerprints deduplicate costs within each file: the first valid event is charged once, while records without a valid timestamp or weekly quota do not consume a fingerprint. Later percentage or reset-time updates for the same usage are retained without charging priced usage again; originally unknown costs remain unknown. Identical quota records are ignored. An `event_msg/token_count` record whose `rate_limits.limit_name` (also accepting `limitName`) equals exactly `gpt-reserve` contributes only its valid activity timestamp. It does not contribute costs, consume main-quota deduplication fingerprints, or create estimate cycles. A priced model or weekly window is not required, and repeated metering records can still provide activity evidence.

A weekly window is identified as `10080` minutes; reset times drifting by no more than 30 minutes belong to one cycle. The current cycle may differ from the live reset time by up to 2 hours, and the previous cycle is the nearest valid earlier cycle. When the current cycle has no local events yet, the previous estimate can still be shown: candidates must reset more than 2 hours before the live reset time, and the one with the latest activity is selected.

`codex-auto-review` is estimated using GPT-5.4 pricing and participates normally in cost accumulation and candidate calculation. Other models without public pricing are not guessed and terminate the current sample segment. A new clean segment starts from a new quota-percentage and cost baseline, preventing unknown models from contaminating later estimates.

#### Built-in price table

Prices as of `2026-12-13` are standard short-context API rates in USD per million tokens.

| Model | Input | Cache read | Cache write (30 min) | Output |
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
| [GPT-5.5](https://developers.openai.com/api/docs/models/gpt-5.5) | 5 | 0.5 | — | 30 |
| [GPT-5.4](https://developers.openai.com/api/docs/models/gpt-5.4) | 2.5 | 0.25 | 2.50 | 15 |

GPT-6 models match only their official IDs. GPT-5.4 (including `codex-auto-review`) uses the regular input rate to estimate cache writes. Estimates do not distinguish 12-hour caching, Fast, Ultrafast, Batch, Flex, or regional rates.

#### Specialized models

These rates come from [OpenAI’s specialized model pricing](https://developers.openai.com/api/docs/pricing#specialized-models). Some healthcare, legal, and research rates are promotional through at least December 31, 2026.

| Model ID | Input | Cache read | Cache write (30 min) | Output | Long context |
|---|---:|---:|---:|---:|---|
| `gpt-6-cyber` | 20.00 | 2.00 | 25.00 | 100.00 | Published |
| `gpt-5.6-cyber` | 12.50 | 1.25 | 15.625 | 75.00 | — |
| `gpt-5.5-cyber-preview` | 12.50 | 1.25 | — | 75.00 | — |
| `gpt-6-rosalind` | 10.00 | 1.00 | 12.50 | 50.00 | Published |
| `gpt-rosalind-research` | 5.00 | 0.50 | — | 25.00 | — |
| `gpt-rosalind-discovery` | 5.00 | 0.50 | — | 25.00 | — |
| `gpt-6.2-astra-law` | 8.00 | 0.40 | 10.00 | 40.00 | Published |
| `gpt-6-astra-law` | 10.00 | 1.00 | — | 50.00 | Published |
| `gpt-6.3-astra-healthcare` | 8.00 | 0.40 | 10.00 | 40.00 | Published |
| `gpt-6.2-astra-healthcare` | 8.00 | 0.40 | 10.00 | 40.00 | Published |
| `gpt-6.2-sol-healthcare` | 2.00 | 0.10 | 2.50 | 10.00 | Published |
| `gpt-6-astra-healthcare` | 10.00 | 1.00 | — | 50.00 | Published |
| `gpt-6.1-sol-healthcare` | 2.00 | 0.10 | — | 10.00 | Published |
| `gpt-6.1-terra-healthcare` | 1.00 | 0.05 | 1.25 | 5.00 | Published |
| `gpt-6-luna-healthcare` | 0.10 | 0.01 | 0.125 | 0.50 | Published |

A dash means the rate is unavailable. If an event needs a missing rate, the widget marks the entire event as unpriced and starts a new sample segment at the next priced event. For example, `gpt-6-astra-law` can be priced when there are no cache writes. For `gpt-5.6-cyber`, requests above `272000` input tokens have no long-context price, so the multipliers below do not apply.

#### Per-event cost

Variables:

- `I`: input Tokens.
- `C`: cached input Tokens.
- `W`: cache-write Tokens.
- `O`: output Tokens.
- `P_in`, `P_cached`, `P_write`, and `P_out`: the model's per-million Token prices.

```text
U = max(I - C - W, 0)

When I <= 272000: m_in = 1, m_out = 1
When I > 272000:  m_in = 2, m_out = 1.5

Cost = [m_in × (U × P_in + C × P_cached + W × P_write)
        + m_out × O × P_out] / 1,000,000
```

Cached input and cache-write Tokens are deducted from input Tokens first. Reasoning Tokens are not added again. Tool-call fees are excluded.

#### Robust weekly quota estimate

The app builds an incremental candidate for each adjacent percentage increase. Let `C_i` be cumulative locally priced USD in the interval and `ΔP_i` be the weekly quota used-percentage increase:

```text
E_i = 100 × C_i / ΔP_i
100% weekly quota API equivalent = weightedMedian(E_i, weight = ΔP_i)
```

The first valid percentage increase in each weekly cycle lacks a complete cost baseline, so it is reported as unpriced and excluded from the estimate. This rule takes precedence over cross-device inference. For later percentage increases, the activity baseline is the later of the previous main-quota metering timestamp and the latest `gpt-reserve` activity timestamp no later than the current event. A gap of at least `15` minutes is reported as a suspected cross-device interval; that boundary is excluded and sampling resumes from a new baseline. Without reserve records, the main-quota metering gap is used as before. Reserve costs, percentages, and reset times never enter the main-quota estimate. This activity-gap heuristic cannot establish whether another device is being used concurrently. Cross-device inference does not use candidate cost. Valid high-cost, low-cost, short-burst, and model-switch candidates all participate in the weighted median. Invalid candidates are reported only as unpriced.

Effective span is the union length of percentage intervals covered by all valid candidates; overlaps count once and unobserved gaps are not filled. An amount is shown only when there are at least `3` samples, at least `2%` unique span, and a positive finite weighted median. Changes in model mix, long-context share, cache hits, and sample distribution can still change the estimate.

### Privacy

This app only calls the local Codex and reuses your local sign-in state. It does not ask for or store tokens. Quota estimation reads only structured metering fields from local session logs; it does not read conversation content or upload session logs or estimates. Parsed data and estimate results remain only in process memory, are cleared when the app exits, and are never written to disk.

### Community

- [LINUX DO](https://linux.do)

### Troubleshooting

**Codex CLI not found**

Choose `codex` or `codex.exe` manually in settings. The app checks the saved path first, then `CODEX_CLI_PATH`, the system `PATH`, and common install locations. On macOS it also detects `~/.nvm/versions/node/*/bin/codex` and adds the matching Node directory to the Codex child process, so Finder launches do not depend on `.zshrc`. You can also install the standalone build from the [official Codex CLI instructions](https://developers.openai.com/codex/cli/).

**Quota read failed**

Make sure Codex is installed, runnable, and signed in. You can run `codex` in a terminal to check.

**Auto update is slow or failed**

Auto update depends on GitHub Releases. Configure an update proxy in settings if GitHub is not reachable.

**Start at login does not work**

Disable and enable it again in settings, and make sure your system startup items or login items allow this app. Administrator permission is not required.

### Development

Use Node.js 24 LTS and Rust 1.88.0 to match CI and release builds.

`npm run check` runs frontend checks, npm security auditing, and Rust checks. The npm audit makes up to three attempts for transient network errors. High or critical vulnerabilities and incomplete audits fail the check.

```powershell
npm install
npm run tauri:dev
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri:build:nsis
npm run tauri:build:mac:aarch64:updater
npm run tauri:build:mac:x64:updater
npm run release:github
```

Release asset names:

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
