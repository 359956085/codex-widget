use std::env;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, SecondsFormat, TimeZone, Utc};
use serde_json::Value;

use super::types::{CycleQuotaEstimate, EstimateStatus, QuotaEstimate};

mod cache;

#[cfg(test)]
mod optimization_benchmark;

use cache::EstimateCache;

const PRICE_TABLE_AS_OF: &str = "2026-12-13";
const WEEKLY_WINDOW_MINS: i64 = 10_080;
const LOOKBACK_SECONDS: i64 = 16 * 24 * 60 * 60;
const MAX_RESET_DISTANCE_SECONDS: i64 = 8 * 24 * 60 * 60;
const RESET_CLUSTER_SECONDS: i64 = 30 * 60;
const CURRENT_RESET_MATCH_SECONDS: i64 = 2 * 60 * 60;
const MIN_SAMPLE_COUNT: usize = 3;
const MIN_PERCENT_SPAN: f64 = 2.0;
const ACTIVITY_GAP_SECONDS: i64 = 15 * 60;
const LONG_CONTEXT_INPUT_TOKENS: u64 = 272_000;

#[derive(Debug, Clone, Copy)]
struct ModelPrice {
    input: f64,
    cached_input: f64,
    output: f64,
    cache_write_multiplier: Option<f64>,
    long_context_priced: bool,
}

#[derive(Debug, Clone, Copy, Default, Hash, PartialEq, Eq)]
struct TokenUsage {
    input: u64,
    cached_input: u64,
    cache_write_input: u64,
    output: u64,
    reasoning_output: u64,
    total: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct UsageEvent {
    timestamp: DateTime<Utc>,
    reset_at: i64,
    used_percent: f64,
    cost_usd: Option<f64>,
}

#[derive(Debug, Clone)]
struct EstimateCandidate {
    full_quota_usd: f64,
    delta_percent: f64,
    percent_interval: (f64, f64),
}

#[derive(Debug)]
struct CycleCluster {
    min_reset_at: i64,
    events: Vec<UsageEvent>,
    first_event_at: DateTime<Utc>,
    last_event_at: DateTime<Utc>,
}

#[derive(Debug, Default)]
pub(crate) struct QuotaEstimator {
    cache: Arc<Mutex<EstimateCache>>,
}

impl QuotaEstimator {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) async fn estimate_weekly_quota(
        &self,
        current_reset_at: &str,
    ) -> Result<QuotaEstimate> {
        let current_reset_at = DateTime::parse_from_rfc3339(current_reset_at)
            .context("周额度重置时间格式无效")?
            .timestamp();
        let codex_home = resolve_codex_home()?;
        self.estimate_from_codex_home(codex_home, current_reset_at, Utc::now().timestamp())
            .await
    }

    async fn estimate_from_codex_home(
        &self,
        codex_home: PathBuf,
        current_reset_at: i64,
        now: i64,
    ) -> Result<QuotaEstimate> {
        let cache = Arc::clone(&self.cache);
        tokio::task::spawn_blocking(move || {
            let mut cache = cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            estimate_from_codex_home(&codex_home, current_reset_at, now, &mut cache)
        })
        .await
        .context("额度估算后台任务异常结束")?
    }
}

fn resolve_codex_home() -> Result<PathBuf> {
    if let Some(path) = non_empty_env("CODEX_HOME") {
        return Ok(PathBuf::from(path));
    }

    #[cfg(windows)]
    {
        if let Some(profile) = non_empty_env("USERPROFILE") {
            return Ok(PathBuf::from(profile).join(".codex"));
        }
        if let (Some(drive), Some(home_path)) =
            (non_empty_env("HOMEDRIVE"), non_empty_env("HOMEPATH"))
        {
            return Ok(PathBuf::from(format!("{drive}{home_path}")).join(".codex"));
        }
    }

    #[cfg(not(windows))]
    if let Some(home) = non_empty_env("HOME") {
        return Ok(PathBuf::from(home).join(".codex"));
    }

    Err(anyhow!("无法解析 Codex 数据目录。"))
}

fn non_empty_env(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn estimate_from_codex_home(
    codex_home: &Path,
    current_reset_at: i64,
    now: i64,
    cache: &mut EstimateCache,
) -> Result<QuotaEstimate> {
    let cutoff = now.saturating_sub(LOOKBACK_SECONDS);
    let collected = cache.collect_events(codex_home, cutoff, now)?;
    let _stats = collected.stats;
    Ok(estimate_from_events_with_activity(
        collected.events,
        current_reset_at,
        collected.reserve_activity,
    ))
}

fn record_timestamp(record: &Value) -> Option<DateTime<Utc>> {
    Some(
        record
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(|value| DateTime::parse_from_rfc3339(value).ok())?
            .with_timezone(&Utc),
    )
}

fn is_reserve_record(record: &Value) -> bool {
    [
        "/payload/rate_limits/limit_name",
        "/payload/rate_limits/limitName",
    ]
    .iter()
    .any(|pointer| record.pointer(pointer).and_then(Value::as_str) == Some("gpt-reserve"))
}

fn parse_usage_event(record: &Value, model: Option<&str>) -> Option<UsageEvent> {
    if is_reserve_record(record) {
        return None;
    }
    let timestamp = record_timestamp(record)?;
    let rate_limits = record.pointer("/payload/rate_limits")?;
    let weekly = [rate_limits.get("primary"), rate_limits.get("secondary")]
        .into_iter()
        .flatten()
        .find(|window| {
            read_i64(window, &["window_minutes", "windowMinutes"]) == Some(WEEKLY_WINDOW_MINS)
        })?;
    let used_percent = read_f64(weekly, &["used_percent", "usedPercent"])?;
    let reset_at = read_i64(weekly, &["resets_at", "resetsAt"])?;
    let reset_distance = reset_at.saturating_sub(timestamp.timestamp());
    if !used_percent.is_finite()
        || !(0..=MAX_RESET_DISTANCE_SECONDS).contains(&reset_distance)
        || reset_distance == 0
    {
        return None;
    }

    let usage = record
        .pointer("/payload/info/last_token_usage")
        .and_then(read_token_usage);
    let cost_usd = usage.and_then(|usage| price_token_usage(model?, usage));
    Some(UsageEvent {
        timestamp,
        reset_at,
        used_percent: used_percent.clamp(0.0, 100.0),
        cost_usd,
    })
}

fn read_token_usage(value: &Value) -> Option<TokenUsage> {
    if !value.is_object() {
        return None;
    }
    let input = read_u64(value, &["input_tokens", "inputTokens"]);
    let cached_input = read_u64(value, &["cached_input_tokens", "cachedInputTokens"]);
    let cache_write_input = read_u64(
        value,
        &["cache_write_input_tokens", "cacheWriteInputTokens"],
    );
    let output = read_u64(value, &["output_tokens", "outputTokens"]);
    let reasoning_output = read_u64(value, &["reasoning_output_tokens", "reasoningOutputTokens"]);
    let total = read_u64(value, &["total_tokens", "totalTokens"]);
    if [
        input,
        cached_input,
        cache_write_input,
        output,
        reasoning_output,
        total,
    ]
    .iter()
    .all(Option::is_none)
    {
        return None;
    }

    Some(TokenUsage {
        input: input.unwrap_or(0),
        cached_input: cached_input.unwrap_or(0),
        cache_write_input: cache_write_input.unwrap_or(0),
        output: output.unwrap_or(0),
        reasoning_output: reasoning_output.unwrap_or(0),
        total: total.unwrap_or(0),
    })
}

fn read_u64(value: &Value, keys: &[&str]) -> Option<u64> {
    keys.iter().find_map(|key| match value.get(key) {
        Some(Value::Number(number)) => number.as_u64(),
        Some(Value::String(text)) => text.parse().ok(),
        _ => None,
    })
}

fn read_i64(value: &Value, keys: &[&str]) -> Option<i64> {
    keys.iter().find_map(|key| match value.get(key) {
        Some(Value::Number(number)) => number.as_i64(),
        Some(Value::String(text)) => text.parse().ok(),
        _ => None,
    })
}

fn read_f64(value: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|key| match value.get(key) {
        Some(Value::Number(number)) => number.as_f64(),
        Some(Value::String(text)) => text.parse().ok(),
        _ => None,
    })
}

fn price_token_usage(model: &str, usage: TokenUsage) -> Option<f64> {
    let price = model_price(model)?;
    let long_context = usage.input > LONG_CONTEXT_INPUT_TOKENS;
    if long_context && !price.long_context_priced {
        return None;
    }
    let cache_write_cost = if usage.cache_write_input > 0 {
        usage.cache_write_input as f64 * (price.input * price.cache_write_multiplier?)
    } else {
        0.0
    };

    let accounted_input = usage.cached_input.saturating_add(usage.cache_write_input);
    let uncached_input = usage.input.saturating_sub(accounted_input);
    let (input_multiplier, output_multiplier) = if long_context { (2.0, 1.5) } else { (1.0, 1.0) };
    let input_cost = (uncached_input as f64 * price.input
        + usage.cached_input as f64 * price.cached_input
        + cache_write_cost)
        * input_multiplier;
    let output_cost = usage.output as f64 * price.output * output_multiplier;
    let cost = (input_cost + output_cost) / 1_000_000.0;
    cost.is_finite().then_some(cost)
}

fn model_price(model: &str) -> Option<ModelPrice> {
    let standard = |input, cached_input, output| ModelPrice {
        input,
        cached_input,
        output,
        cache_write_multiplier: Some(1.25),
        long_context_priced: true,
    };
    let no_write_price = |input, cached_input, output| ModelPrice {
        cache_write_multiplier: None,
        ..standard(input, cached_input, output)
    };
    // 未公布长上下文费率时，不能用短上下文价格推算。
    let short_only = |price| ModelPrice {
        long_context_priced: false,
        ..price
    };

    Some(match model {
        "gpt-6.3-astra"
        | "gpt-6.2-astra"
        | "gpt-6.3-astra-healthcare"
        | "gpt-6.2-astra-healthcare"
        | "gpt-6.2-astra-law" => standard(8.0, 0.4, 40.0),
        "gpt-6.2-sol" | "gpt-6.1-sol" | "gpt-6.2-sol-healthcare" => standard(2.0, 0.1, 10.0),
        "gpt-6.1-terra" | "gpt-6.1-terra-healthcare" => standard(1.0, 0.05, 5.0),
        "gpt-6-astra" | "gpt-6-rosalind" => standard(10.0, 1.0, 50.0),
        "gpt-6-sol" => standard(2.0, 0.2, 10.0),
        "gpt-6-luna" | "gpt-6-luna-healthcare" => standard(0.1, 0.01, 0.5),
        "gpt-6-astra-law" | "gpt-6-astra-healthcare" => no_write_price(10.0, 1.0, 50.0),
        "gpt-6.1-sol-healthcare" => no_write_price(2.0, 0.1, 10.0),
        "gpt-6-cyber" => standard(20.0, 2.0, 100.0),
        "gpt-5.6-cyber" => short_only(standard(12.5, 1.25, 75.0)),
        "gpt-5.5-cyber-preview" => short_only(no_write_price(12.5, 1.25, 75.0)),
        "gpt-rosalind-research" | "gpt-rosalind-discovery" => {
            short_only(no_write_price(5.0, 0.5, 25.0))
        }
        "gpt-5.6" | "gpt-5.6-sol" => standard(4.0, 0.4, 20.0),
        "gpt-5.6-terra" => standard(2.0, 0.2, 12.0),
        "gpt-5.6-luna" => standard(0.2, 0.02, 1.2),
        // GPT-5.4 写入仍按未命中的普通输入估算。
        "gpt-5.4" | "gpt-5.4-2026-03-05" | "codex-auto-review" => ModelPrice {
            cache_write_multiplier: Some(1.0),
            ..standard(2.5, 0.25, 15.0)
        },
        "gpt-5.5" | "gpt-5.5-2026-04-23" => no_write_price(5.0, 0.5, 30.0),
        _ if model.starts_with("gpt-5.6-sol-") => standard(4.0, 0.4, 20.0),
        _ if model.starts_with("gpt-5.6-terra-") => standard(2.0, 0.2, 12.0),
        _ if model.starts_with("gpt-5.6-luna-") => standard(0.2, 0.02, 1.2),
        _ => return None,
    })
}

#[cfg(test)]
fn estimate_from_events(events: Vec<UsageEvent>, current_reset_at: i64) -> QuotaEstimate {
    estimate_from_events_with_activity(events, current_reset_at, Vec::new())
}

fn estimate_from_events_with_activity(
    events: Vec<UsageEvent>,
    current_reset_at: i64,
    mut reserve_activity: Vec<DateTime<Utc>>,
) -> QuotaEstimate {
    reserve_activity.sort_unstable();
    reserve_activity.dedup();
    let clusters = cluster_events(events);
    let current_index = clusters
        .iter()
        .enumerate()
        .filter_map(|(index, cluster)| {
            let distance = cluster.representative_reset_at().abs_diff(current_reset_at);
            (distance <= CURRENT_RESET_MATCH_SECONDS as u64).then_some((index, distance))
        })
        .min_by_key(|(_, distance)| *distance)
        .map(|(index, _)| index);

    let Some(current_index) = current_index else {
        // 新周期尚无本地事件时，仍可展示此前最近的有效周期。
        let previous = clusters
            .iter()
            .filter(|cluster| {
                cluster.representative_reset_at()
                    < current_reset_at.saturating_sub(CURRENT_RESET_MATCH_SECONDS)
            })
            .max_by_key(|cluster| cluster.last_event_at())
            .map(|cluster| {
                analyze_cluster(
                    cluster,
                    cluster.representative_reset_at(),
                    &reserve_activity,
                )
            });
        return QuotaEstimate {
            price_table_as_of: PRICE_TABLE_AS_OF.to_string(),
            previous,
            current: None,
        };
    };

    let current = &clusters[current_index];
    let current_first_event = current.first_event_at();
    let current_reset = current.representative_reset_at();
    let previous = clusters
        .iter()
        .enumerate()
        .filter(|(index, cluster)| {
            *index != current_index
                && cluster.representative_reset_at() < current_reset.saturating_sub(60 * 60)
                && cluster.last_event_at() < current_first_event
        })
        .max_by_key(|(_, cluster)| cluster.last_event_at())
        .map(|(_, cluster)| {
            analyze_cluster(
                cluster,
                cluster.representative_reset_at(),
                &reserve_activity,
            )
        });

    QuotaEstimate {
        price_table_as_of: PRICE_TABLE_AS_OF.to_string(),
        previous,
        current: Some(analyze_cluster(
            current,
            current_reset_at,
            &reserve_activity,
        )),
    }
}

fn cluster_events(mut events: Vec<UsageEvent>) -> Vec<CycleCluster> {
    events.sort_by_key(|event| event.reset_at);
    let mut clusters: Vec<CycleCluster> = Vec::new();
    for event in events {
        if let Some(cluster) = clusters.last_mut() {
            if event.reset_at.saturating_sub(cluster.min_reset_at) <= RESET_CLUSTER_SECONDS {
                cluster.first_event_at = cluster.first_event_at.min(event.timestamp);
                cluster.last_event_at = cluster.last_event_at.max(event.timestamp);
                cluster.events.push(event);
                continue;
            }
        }
        clusters.push(CycleCluster {
            min_reset_at: event.reset_at,
            first_event_at: event.timestamp,
            last_event_at: event.timestamp,
            events: vec![event],
        });
    }
    clusters
}

impl CycleCluster {
    fn representative_reset_at(&self) -> i64 {
        // 聚类按重置时间有序构造，直接取原规则的上中位数。
        self.events[self.events.len() / 2].reset_at
    }

    fn first_event_at(&self) -> DateTime<Utc> {
        self.first_event_at
    }

    fn last_event_at(&self) -> DateTime<Utc> {
        self.last_event_at
    }
}

fn analyze_cluster(
    cluster: &CycleCluster,
    cycle_ends_at: i64,
    reserve_activity: &[DateTime<Utc>],
) -> CycleQuotaEstimate {
    let mut events = cluster.events.iter().collect::<Vec<_>>();
    events.sort_by_key(|event| event.timestamp);

    let mut candidates = Vec::new();
    let mut last_percent = None;
    let mut last_timestamp = None;
    let mut interval_cost = 0.0;
    let mut priced_event_count = 0_usize;
    let mut unpriced_event_count = 0_u32;
    let mut suspected_remote_interval_count = 0_u32;
    let mut initial_interval_excluded = false;

    for event in events {
        let Some(cost) = event
            .cost_usd
            .filter(|value| value.is_finite() && *value >= 0.0)
        else {
            unpriced_event_count = unpriced_event_count.saturating_add(1);
            last_percent = None;
            last_timestamp = None;
            interval_cost = 0.0;
            continue;
        };
        priced_event_count += 1;

        let Some(previous_percent) = last_percent else {
            last_percent = Some(event.used_percent);
            last_timestamp = Some(event.timestamp);
            continue;
        };

        if event.used_percent + f64::EPSILON < previous_percent {
            last_percent = Some(event.used_percent);
            last_timestamp = Some(event.timestamp);
            interval_cost = 0.0;
            continue;
        }

        interval_cost += cost;
        if event.used_percent > previous_percent + f64::EPSILON {
            let delta_percent = event.used_percent - previous_percent;
            let candidate = estimate_candidate(
                interval_cost,
                delta_percent,
                (previous_percent, event.used_percent),
            );
            let activity_gap = last_timestamp.is_some_and(|timestamp| {
                let index = reserve_activity.partition_point(|at| *at <= event.timestamp);
                let latest_activity = index
                    .checked_sub(1)
                    .map_or(timestamp, |index| timestamp.max(reserve_activity[index]));
                event.timestamp.signed_duration_since(latest_activity)
                    >= chrono::Duration::seconds(ACTIVITY_GAP_SECONDS)
            });

            if candidate.is_none() {
                unpriced_event_count = unpriced_event_count.saturating_add(1);
            } else if !initial_interval_excluded {
                // 周期首个区间缺少完整费用基线，统一按未计价处理，且优先于跨设备推断。
                initial_interval_excluded = true;
                unpriced_event_count = unpriced_event_count.saturating_add(1);
            } else if activity_gap {
                // 主额度计量和 reserve 记录共同证明本机活动，reserve 不参与费用计算。
                suspected_remote_interval_count = suspected_remote_interval_count.saturating_add(1);
            } else if let Some(candidate) = candidate {
                candidates.push(candidate);
            }
            last_percent = Some(event.used_percent);
            interval_cost = 0.0;
        }
        last_timestamp = Some(event.timestamp);
    }

    candidates.sort_by(|left, right| left.full_quota_usd.total_cmp(&right.full_quota_usd));
    let covered_percent_intervals = candidates
        .iter()
        .map(|candidate| candidate.percent_interval)
        .collect::<Vec<_>>();
    let percent_span = unique_percent_span(&covered_percent_intervals);
    let full_quota_usd = weighted_median_estimate(&candidates);
    let ready = candidates.len() >= MIN_SAMPLE_COUNT
        && percent_span >= MIN_PERCENT_SPAN
        && full_quota_usd.is_some();
    let status = if ready {
        EstimateStatus::Ready
    } else if priced_event_count == 0 {
        EstimateStatus::Unavailable
    } else {
        EstimateStatus::Collecting
    };

    CycleQuotaEstimate {
        cycle_ends_at: Utc
            .timestamp_opt(cycle_ends_at, 0)
            .single()
            .map(|value| value.to_rfc3339_opts(SecondsFormat::Millis, true))
            .unwrap_or_default(),
        status,
        full_quota_usd: ready.then_some(full_quota_usd).flatten(),
        sample_count: u32::try_from(candidates.len()).unwrap_or(u32::MAX),
        percent_span: percent_span.round().clamp(0.0, 100.0) as u8,
        unpriced_event_count,
        suspected_remote_interval_count,
    }
}

fn estimate_candidate(
    interval_cost: f64,
    delta_percent: f64,
    percent_interval: (f64, f64),
) -> Option<EstimateCandidate> {
    if !interval_cost.is_finite()
        || interval_cost <= 0.0
        || !delta_percent.is_finite()
        || delta_percent <= 0.0
    {
        return None;
    }
    let full_quota_usd = 100.0 * interval_cost / delta_percent;
    (full_quota_usd.is_finite() && full_quota_usd > 0.0).then_some(EstimateCandidate {
        full_quota_usd,
        delta_percent,
        percent_interval,
    })
}

fn weighted_median_estimate(candidates: &[EstimateCandidate]) -> Option<f64> {
    let total_weight = candidates
        .iter()
        .map(|candidate| candidate.delta_percent)
        .sum::<f64>();
    if !total_weight.is_finite() || total_weight <= 0.0 {
        return None;
    }

    let midpoint = total_weight / 2.0;
    let mut cumulative_weight = 0.0;
    for candidate in candidates {
        cumulative_weight += candidate.delta_percent;
        if cumulative_weight + f64::EPSILON >= midpoint {
            return Some(candidate.full_quota_usd);
        }
    }
    candidates.last().map(|candidate| candidate.full_quota_usd)
}

fn unique_percent_span(intervals: &[(f64, f64)]) -> f64 {
    let mut normalized = intervals
        .iter()
        .filter_map(|&(start, end)| {
            if !start.is_finite() || !end.is_finite() {
                return None;
            }
            let start = start.clamp(0.0, 100.0);
            let end = end.clamp(0.0, 100.0);
            (end > start).then_some((start, end))
        })
        .collect::<Vec<_>>();
    normalized.sort_by(|left, right| {
        left.0
            .total_cmp(&right.0)
            .then_with(|| left.1.total_cmp(&right.1))
    });

    let Some((mut current_start, mut current_end)) = normalized.first().copied() else {
        return 0.0;
    };
    let mut total = 0.0;
    for &(start, end) in normalized.iter().skip(1) {
        if start <= current_end + f64::EPSILON {
            current_end = current_end.max(end);
            continue;
        }
        // 合并区间后再求长度，避免百分比回退后重复累计已覆盖范围。
        total += current_end - current_start;
        current_start = start;
        current_end = end;
    }
    (total + current_end - current_start).clamp(0.0, 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs::{self, File};
    use std::io::Write;

    fn usage(input: u64, cached: u64, cache_write: u64, output: u64) -> TokenUsage {
        TokenUsage {
            input,
            cached_input: cached,
            cache_write_input: cache_write,
            output,
            reasoning_output: output / 2,
            total: input + output,
        }
    }

    fn estimate_from_home(
        codex_home: &Path,
        current_reset_at: i64,
        now: i64,
    ) -> Result<QuotaEstimate> {
        estimate_from_codex_home(
            codex_home,
            current_reset_at,
            now,
            &mut EstimateCache::default(),
        )
    }

    #[test]
    fn 亚秒事件跨文件乱序仍得到一致估值() {
        for nanos_step in [1, 100_000_000] {
            let events = (0..8)
                .map(|index| {
                    let timestamp = Utc
                        .timestamp_opt(1_000, index * nanos_step)
                        .single()
                        .unwrap();
                    let record = json!({
                        "timestamp": timestamp.to_rfc3339_opts(SecondsFormat::Nanos, true),
                        "payload": {
                            "info": { "last_token_usage": { "input_tokens": 100_000 } },
                            "rate_limits": { "primary": {
                                "window_minutes": WEEKLY_WINDOW_MINS,
                                "used_percent": index,
                                "resets_at": 10_000
                            } }
                        }
                    });
                    parse_usage_event(&record, Some("gpt-6-astra")).unwrap()
                })
                .collect::<Vec<_>>();
            let expected = estimate_from_events(events.clone(), 10_000);
            let shuffled = [1, 3, 5, 7, 0, 2, 4, 6].map(|index| events[index].clone());
            assert_eq!(estimate_from_events(shuffled.into(), 10_000), expected);
            let current = expected.current.unwrap();
            assert_eq!(current.status, EstimateStatus::Ready);
            assert_eq!(current.full_quota_usd, Some(100.0));
        }
    }

    #[test]
    fn reserve活动恢复两段本机区间但不增加费用或样本() {
        let at = |text: &str| {
            DateTime::parse_from_rfc3339(text)
                .unwrap()
                .with_timezone(&Utc)
        };
        let reset = 1_791_948_597;
        let points = [
            ("2026-10-08T01:04:26.676Z", 0.0, 0.0),
            ("2026-10-08T01:04:43.894Z", 1.0, 0.0661316),
            ("2026-10-08T01:16:35.928Z", 2.0, 0.844562),
            ("2026-10-08T02:57:11.411Z", 2.0, 0.0),
            ("2026-10-08T03:01:13.783Z", 3.0, 0.3072783),
            ("2026-10-08T03:09:30.767Z", 3.0, 0.0),
            ("2026-10-08T06:54:24.725Z", 6.0, 0.5289184),
            ("2026-10-08T07:04:03.709Z", 6.0, 0.0),
            ("2026-10-08T08:09:42.682Z", 10.0, 0.403526),
        ];
        let events = points
            .into_iter()
            .map(|(time, used, cost)| UsageEvent {
                timestamp: at(time),
                reset_at: reset,
                used_percent: used,
                cost_usd: Some(cost),
            })
            .collect::<Vec<_>>();
        let without = estimate_from_events(events.clone(), reset).current.unwrap();
        assert_eq!(without.sample_count, 2);
        assert_eq!(without.percent_span, 2);
        assert_eq!(without.suspected_remote_interval_count, 2);
        let first_activity = at("2026-10-08T06:53:43.951Z");
        let second_activity = at("2026-10-08T08:09:29.633Z");
        assert_eq!(
            (events[6].timestamp - first_activity).num_milliseconds(),
            40_774
        );
        assert_eq!(
            (events[8].timestamp - second_activity).num_milliseconds(),
            13_049
        );
        // 故意乱序和重复；reserve 活动不能创建额外候选。
        let result = estimate_from_events_with_activity(
            events,
            reset,
            vec![second_activity, first_activity, second_activity],
        );
        assert!(result.previous.is_none());
        let current = result.current.unwrap();
        assert_eq!(current.status, EstimateStatus::Ready);
        assert_eq!(current.sample_count, 4);
        assert_eq!(current.percent_span, 9);
        assert_eq!(current.unpriced_event_count, 1);
        assert_eq!(current.suspected_remote_interval_count, 0);
        assert!((current.full_quota_usd.unwrap() - 0.5289184 * 100.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn reserve日志通过完整读取链仅影响活动判断() {
        let home = tempfile::tempdir().unwrap();
        let sessions = home.path().join("sessions");
        fs::create_dir(&sessions).unwrap();
        let mut file = File::create(sessions.join("rollout-reserve.jsonl")).unwrap();
        let reset = 10_000;
        for (index, second) in [1_000, 1_001, 1_002, 2_002, 3_002].into_iter().enumerate() {
            let total = (index + 1) * 100_000;
            let timestamp = Utc.timestamp_opt(second, 0).single().unwrap();
            if index >= 3 {
                writeln!(
                    file,
                    "{}",
                    json!({"type":"turn_context","payload":{"model":"unknown"}})
                )
                .unwrap();
                writeln!(
                    file,
                    "{}",
                    json!({
                        "timestamp":(timestamp - chrono::Duration::seconds(3)).to_rfc3339(),
                        "type":"event_msg","payload":{"type":"token_count",
                            "info":{"last_token_usage":{"input_tokens":999_999_999},
                                "total_token_usage":{"input_tokens":total}},
                            "rate_limits":{"limit_name":"gpt-reserve", "primary":{
                                "window_minutes":10080,"used_percent":99,"resets_at":reset
                            }}
                        }
                    })
                )
                .unwrap();
            }
            writeln!(
                file,
                "{}",
                json!({"type":"turn_context","payload":{"model":"gpt-6-astra"}})
            )
            .unwrap();
            writeln!(
                file,
                "{}",
                json!({
                    "timestamp":timestamp.to_rfc3339(),"type":"event_msg",
                    "payload":{"type":"token_count",
                        "info":{"last_token_usage":{"input_tokens":100_000},
                            "total_token_usage":{"input_tokens":total}},
                        "rate_limits":{"limit_id":"codex","primary":{
                            "window_minutes":10080,"used_percent":index,"resets_at":reset
                        }}
                    }
                })
            )
            .unwrap();
        }
        drop(file);
        let mut cache = EstimateCache::default();
        let cold = estimate_from_codex_home(home.path(), reset, 3_002, &mut cache).unwrap();
        let warm = estimate_from_codex_home(home.path(), reset, 3_002, &mut cache).unwrap();
        assert_eq!(cold, warm);
        assert!(cold.previous.is_none());
        let current = cold.current.unwrap();
        assert_eq!(current.status, EstimateStatus::Ready);
        assert_eq!(current.sample_count, 3);
        assert_eq!(current.percent_span, 3);
        assert_eq!(current.unpriced_event_count, 1);
        assert_eq!(current.suspected_remote_interval_count, 0);
        assert_eq!(current.full_quota_usd, Some(100.0));
    }

    #[test]
    fn reserve活动保留十五分钟亚秒边界且不使用未来或更旧活动() {
        for (second, nanos, remote) in [
            (1_003, 0, 1),
            (1_003, 1, 0),
            (1_001, 0, 1),
            (1_904, 0, 1),
            (1_903, 0, 0),
        ] {
            let events = vec![
                test_event(1_000, 10_000, 0.0, Some(0.0)),
                test_event(1_001, 10_000, 1.0, Some(1.0)),
                test_event(1_002, 10_000, 2.0, Some(1.0)),
                test_event(1_903, 10_000, 3.0, Some(1.0)),
            ];
            let activity = Utc.timestamp_opt(second, nanos).single().unwrap();
            let current = estimate_from_events_with_activity(events, 10_000, vec![activity])
                .current
                .unwrap();
            assert_eq!(current.suspected_remote_interval_count, remote);
            assert_eq!(current.sample_count, 2 - remote);
            assert_eq!(current.unpriced_event_count, 1);
        }
        let empty = estimate_from_events_with_activity(
            Vec::new(),
            10_000,
            vec![Utc.timestamp_opt(1_000, 0).single().unwrap()],
        );
        assert!(empty.current.is_none());
        assert!(empty.previous.is_none());
    }

    #[test]
    fn 活动空档按实际亚秒时间判断十五分钟边界() {
        for (nanos, remote_count) in [(899_999_999, 0), (900_000_000, 1)] {
            let mut events = (0..5)
                .map(|index| test_event(1_000 + index, 10_000, index as f64, Some(1.0)))
                .collect::<Vec<_>>();
            events[3].timestamp = Utc.timestamp_opt(1_003, 900_000_000).single().unwrap();
            events[4].timestamp = Utc.timestamp_opt(1_903, nanos).single().unwrap();
            let current = estimate_from_events(events, 10_000).current.unwrap();
            assert_eq!(current.suspected_remote_interval_count, remote_count);
            assert_eq!(current.sample_count, 3 - remote_count);
        }
    }

    #[test]
    fn 新周期没有本地事件时仍展示最近上周期() {
        let current_reset = 2_000_000;
        let mut events = Vec::new();
        for weeks_ago in [1, 2] {
            let reset = current_reset - weeks_ago * 7 * 24 * 60 * 60;
            events.extend((0..5).map(|index| {
                test_event(
                    reset - 100 + index,
                    reset,
                    index as f64,
                    Some(weeks_ago as f64),
                )
            }));
        }
        let result = estimate_from_events(events, current_reset);
        assert!(result.current.is_none());
        let previous = result.previous.unwrap();
        assert_eq!(previous.status, EstimateStatus::Ready);
        assert_eq!(previous.full_quota_usd, Some(100.0));
    }

    #[test]
    fn 周期缺失与两小时匹配边界不会误选未来周期() {
        let reset = 100_000;
        let empty = estimate_from_events(Vec::new(), reset);
        assert!(empty.current.is_none() && empty.previous.is_none());
        for offset in [-7_201, -7_200, 7_200, 7_201] {
            let events = vec![test_event(10_000, reset + offset, 1.0, Some(1.0))];
            let result = estimate_from_events(events, reset);
            assert_eq!(result.current.is_some(), offset.abs() <= 7_200);
            assert_eq!(result.previous.is_some(), offset < -7_200);
        }
    }

    #[test]
    fn 标准计价不会重复计算缓存和推理输出() {
        let cost =
            price_token_usage("gpt-5.6-sol", usage(200_000, 80_000, 20_000, 20_000)).unwrap();

        assert!((cost - 0.932).abs() < 0.000_001);
    }

    #[test]
    fn gpt_6_astra混合计价不会重复计算缓存和推理输出() {
        let cost =
            price_token_usage("gpt-6-astra", usage(200_000, 80_000, 20_000, 20_000)).unwrap();

        assert!((cost - 2.33).abs() < 0.000_001);
    }

    #[test]
    fn gpt_6_astra长上下文对输入缓存和输出应用倍率() {
        let cost =
            price_token_usage("gpt-6-astra", usage(300_000, 80_000, 20_000, 10_000)).unwrap();

        assert!((cost - 5.41).abs() < 0.000_001);
    }

    #[test]
    fn gpt_6_astra仅在超过长上下文阈值时应用倍率() {
        for (input, expected) in [(272_000, 3.22), (272_001, 6.190_02)] {
            let cost = price_token_usage("gpt-6-astra", usage(input, 0, 0, 10_000)).unwrap();

            assert!((cost - expected).abs() < 0.000_001, "input={input}");
        }
    }

    #[test]
    fn gpt_6_astra仅识别正式模型名() {
        assert!(model_price("gpt-6-astra").is_some());
        for model in [
            "gpt6",
            "gpt-6",
            "gpt-6-astra-pro",
            "gpt-6-astra-fast",
            "gpt-6-astra-2026-09-05",
        ] {
            assert_eq!(price_token_usage(model, usage(1000, 0, 0, 100)), None);
        }
    }

    #[test]
    fn gpt_6_1_sol混合计费含缓存写入且不会重复计算推理输出() {
        let cost =
            price_token_usage("gpt-6.1-sol", usage(200_000, 80_000, 20_000, 20_000)).unwrap();
        assert!((cost - 0.458).abs() < 0.000_001);
    }

    #[test]
    fn gpt_6_1_sol长上下文及倍率边界按独立缓存价格计费() {
        for (input, output, expected) in [
            (300_000, 10_000, 1.066),
            (272_000, 10_000, 0.502),
            (272_001, 10_000, 0.954_004),
        ] {
            let cost =
                price_token_usage("gpt-6.1-sol", usage(input, 80_000, 20_000, output)).unwrap();
            assert!((cost - expected).abs() < 0.000_001, "input={input}");
        }
    }

    #[test]
    fn gpt_6_1_sol仅识别正式模型名() {
        assert!(model_price("gpt-6.1-sol").is_some());
        for model in [
            "gpt6.1",
            "gpt-6.1",
            "gpt-6.1-sol-fast",
            "gpt-6.1-sol-pro",
            "gpt-6.1-sol-2026-09-29",
            "GPT-6.1 Sol",
        ] {
            assert_eq!(price_token_usage(model, usage(1000, 0, 0, 100)), None);
        }
    }

    #[test]
    fn gpt_6_1_terra混合计费含缓存写入且不会重复计算推理输出() {
        let cost =
            price_token_usage("gpt-6.1-terra", usage(200_000, 80_000, 20_000, 20_000)).unwrap();
        assert!((cost - 0.229).abs() < 1e-9);
    }

    #[test]
    fn gpt_6_1_terra长上下文及倍率边界按独立缓存价格计费() {
        for (input, expected) in [(300_000, 0.533), (272_000, 0.251), (272_001, 0.477_002)] {
            let cost =
                price_token_usage("gpt-6.1-terra", usage(input, 80_000, 20_000, 10_000)).unwrap();
            assert!((cost - expected).abs() < 1e-9, "input={input}");
        }
    }

    #[test]
    fn gpt_6_1_terra仅识别正式模型名() {
        assert!(model_price("gpt-6.1-terra").is_some());
        for model in [
            "gpt6.1",
            "gpt-6.1",
            "gpt-6-terra",
            "gpt-6.1-terra-fast",
            "gpt-6.1-terra-ultrafast",
            "gpt-6.1-terra-pro",
            "gpt-6.1-terra-2026-10-26",
            "GPT-6.1 Terra",
        ] {
            assert_eq!(price_token_usage(model, usage(1000, 0, 0, 100)), None);
        }
    }

    #[test]
    fn gpt_6系列缓存读取价格保持各模型独立() {
        for (model, expected) in [
            ("gpt-6.2-sol", 0.01),
            ("gpt-6.2-astra", 0.04),
            ("gpt-6.3-astra", 0.04),
            ("gpt-6.1-terra", 0.005),
            ("gpt-6.1-sol", 0.01),
            ("gpt-6-sol", 0.02),
            ("gpt-5.6-terra", 0.02),
        ] {
            let cost = price_token_usage(model, usage(100_000, 100_000, 0, 0)).unwrap();
            assert!((cost - expected).abs() < 0.000_001, "{model}");
        }
    }

    #[test]
    fn gpt_6_2和6_3混合计费含缓存写入且严格应用长上下文边界() {
        for (model, expected_costs) in [
            ("gpt-6.2-sol", [0.458, 1.066, 0.502, 0.954_004]),
            ("gpt-6.3-astra", [1.832, 4.264, 2.008, 3.816_016]),
            ("gpt-6.2-astra", [1.832, 4.264, 2.008, 3.816_016]),
        ] {
            for ((input, output), expected) in [
                (200_000, 20_000),
                (300_000, 10_000),
                (272_000, 10_000),
                (272_001, 10_000),
            ]
            .into_iter()
            .zip(expected_costs)
            {
                let cost = price_token_usage(model, usage(input, 80_000, 20_000, output)).unwrap();
                assert!((cost - expected).abs() < 1e-9, "{model}: input={input}");
            }
        }
    }

    #[test]
    fn gpt_6_2和6_3仅识别正式模型名() {
        for model in ["gpt-6.2-sol", "gpt-6.2-astra", "gpt-6.3-astra"] {
            assert!(model_price(model).is_some());
            for suffix in ["-fast", "-ultrafast", "-pro", "-2026-11-18", "-2026-12-13"] {
                assert_eq!(
                    price_token_usage(&format!("{model}{suffix}"), usage(1000, 0, 0, 100)),
                    None
                );
            }
        }
        for model in [
            "gpt6.3",
            "gpt-6.3",
            "GPT-6.3 Astra",
            "gpt-6.3-sol",
            "gpt6.2",
            "gpt-6.2",
            "GPT-6.2 Sol",
            "GPT-6.2 Astra",
        ] {
            assert_eq!(price_token_usage(model, usage(1000, 0, 0, 100)), None);
        }
    }

    #[test]
    fn 行业模型逐项计费并区分缺失的写入和长上下文价格() {
        // 每百万 Token 的输入、缓存读取、30 分钟写入、输出价格，以及是否公布长上下文价。
        for (model, input, read, write, output, long_priced) in [
            ("gpt-6-cyber", 20.00, 2.00, Some(25.00), 100.00, true),
            ("gpt-5.6-cyber", 12.50, 1.25, Some(15.625), 75.00, false),
            ("gpt-5.5-cyber-preview", 12.50, 1.25, None, 75.00, false),
            ("gpt-6-rosalind", 10.00, 1.00, Some(12.50), 50.00, true),
            ("gpt-rosalind-research", 5.00, 0.50, None, 25.00, false),
            ("gpt-rosalind-discovery", 5.00, 0.50, None, 25.00, false),
            ("gpt-6.2-astra-law", 8.00, 0.40, Some(10.00), 40.00, true),
            ("gpt-6-astra-law", 10.00, 1.00, None, 50.00, true),
            (
                "gpt-6.3-astra-healthcare",
                8.00,
                0.40,
                Some(10.00),
                40.00,
                true,
            ),
            (
                "gpt-6.2-astra-healthcare",
                8.00,
                0.40,
                Some(10.00),
                40.00,
                true,
            ),
            (
                "gpt-6.2-sol-healthcare",
                2.00,
                0.10,
                Some(2.50),
                10.00,
                true,
            ),
            ("gpt-6-astra-healthcare", 10.00, 1.00, None, 50.00, true),
            ("gpt-6.1-sol-healthcare", 2.00, 0.10, None, 10.00, true),
            (
                "gpt-6.1-terra-healthcare",
                1.00,
                0.05,
                Some(1.25),
                5.00,
                true,
            ),
            ("gpt-6-luna-healthcare", 0.10, 0.01, Some(0.125), 0.50, true),
        ] {
            for (tokens, expected) in [
                (usage(100_000, 0, 0, 0), Some(input / 10.0)),
                (usage(100_000, 100_000, 0, 0), Some(read / 10.0)),
                (usage(100_000, 0, 100_000, 0), write.map(|w| w / 10.0)),
                (usage(0, 0, 0, 100_000), Some(output / 10.0)),
                (usage(272_000, 0, 0, 0), Some(0.272 * input)),
                (
                    usage(272_001, 0, 0, 0),
                    long_priced.then_some(0.544_002 * input),
                ),
                (
                    usage(300_000, 100_000, 0, 20_000),
                    long_priced.then_some(0.4 * input + 0.2 * read + 0.03 * output),
                ),
                (
                    usage(300_000, 0, 100_000, 0),
                    write.filter(|_| long_priced).map(|w| 0.4 * input + 0.2 * w),
                ),
            ] {
                let actual = price_token_usage(model, tokens);
                match expected {
                    Some(cost) => assert!(
                        actual.is_some_and(|v| (v - cost).abs() < 1e-9),
                        "{model} {tokens:?}: {actual:?}"
                    ),
                    None => assert_eq!(actual, None, "{model} {tokens:?}"),
                }
            }
            assert!(model_price(&format!("{model}-fast")).is_none());
        }
    }

    #[test]
    fn 行业模型缺价日志中断当前区间且后续可恢复计价() {
        for (model, input, write, expected) in [
            ("gpt-6-astra-law", 100_000, 1, 100.0),
            ("gpt-5.6-cyber", 272_001, 0, 125.0),
        ] {
            // 3% 到 6% 的权重过半，若混入 2% 时未结算的费用，中位数就会偏高。
            let events = [0, 1, 2, 2, 3, 3, 3, 3, 6, 7]
                .into_iter()
                .enumerate()
                .map(|(index, percent)| {
                    let (input, write) = if index == 4 {
                        (input, write)
                    } else {
                        (100_000, 0)
                    };
                    let record = json!({
                        "timestamp": format!("1970-01-01T00:16:4{index}Z"),
                        "type": "event_msg",
                        "payload": {
                            "type": "token_count",
                            "info": { "last_token_usage": {
                                "input_tokens": input, "cache_write_input_tokens": write
                            }},
                            "rate_limits": { "secondary": {
                                "window_minutes": WEEKLY_WINDOW_MINS,
                                "used_percent": percent, "resets_at": 10_000
                            }}
                        }
                    });
                    let event = parse_usage_event(&record, Some(model)).unwrap();
                    assert_eq!(event.cost_usd.is_none(), index == 4);
                    event
                })
                .collect();
            let current = estimate_from_events(events, 10_000).current.unwrap();
            assert_eq!(current.status, EstimateStatus::Ready);
            assert_eq!(current.unpriced_event_count, 2);
            assert_eq!(current.sample_count, 3);
            assert_eq!(current.percent_span, 5);
            assert_eq!(current.full_quota_usd, Some(expected));
        }
    }

    #[test]
    fn gpt_6_sol和luna计入缓存写入及长上下文() {
        for (model, short, long) in [("gpt-6-sol", 0.466, 1.082), ("gpt-6-luna", 0.0233, 0.0541)] {
            let short_cost =
                price_token_usage(model, usage(200_000, 80_000, 20_000, 20_000)).unwrap();
            let long_cost =
                price_token_usage(model, usage(300_000, 80_000, 20_000, 10_000)).unwrap();
            assert!((short_cost - short).abs() < 0.000_001, "{model}");
            assert!((long_cost - long).abs() < 0.000_001, "{model}");
        }
    }

    #[test]
    fn gpt_6_sol和luna仅识别正式模型名且严格应用边界() {
        for (model, input_price, output_price) in
            [("gpt-6-sol", 2.0, 10.0), ("gpt-6-luna", 0.1, 0.5)]
        {
            for input in [272_000, 272_001] {
                let multiplier = if input > 272_000 { 2.0 } else { 1.0 };
                let output_multiplier = if input > 272_000 { 1.5 } else { 1.0 };
                let expected = (input as f64 * input_price * multiplier
                    + 10_000.0 * output_price * output_multiplier)
                    / 1_000_000.0;
                let actual = price_token_usage(model, usage(input, 0, 0, 10_000)).unwrap();
                assert!((actual - expected).abs() < 0.000_001, "{model}: {input}");
            }
            assert_eq!(
                price_token_usage(&format!("{model}-fast"), usage(1000, 0, 0, 100)),
                None
            );
        }
    }

    #[test]
    fn 长上下文应用输入和输出倍率() {
        let cost = price_token_usage("gpt-5.5", usage(300_000, 0, 0, 10_000)).unwrap();

        assert!((cost - 3.45).abs() < 0.000_001);
    }

    #[test]
    fn 未知模型和未公开缓存写入价格不猜价() {
        assert_eq!(price_token_usage("unknown", usage(10, 0, 0, 0)), None);
        assert_eq!(price_token_usage("gpt-5.5", usage(10, 0, 1, 0)), None);
    }

    #[test]
    fn codex_auto_review按_gpt_5_4_计价() {
        let token_usage = usage(200_000, 80_000, 20_000, 20_000);
        let gpt_54_cost = price_token_usage("gpt-5.4", token_usage).unwrap();
        let auto_review_cost = price_token_usage("codex-auto-review", token_usage).unwrap();

        assert!((gpt_54_cost - 0.62).abs() < 0.000_001);
        assert!((auto_review_cost - gpt_54_cost).abs() < 0.000_001);
    }

    #[test]
    fn gpt_5_4_缓存写入按普通输入价并应用长上下文倍率() {
        let cost = price_token_usage("gpt-5.4-2026-03-05", usage(300_000, 80_000, 20_000, 10_000))
            .unwrap();

        assert!((cost - 1.365).abs() < 0.000_001);
    }

    #[test]
    fn 支持已知模型别名和快照() {
        assert!(model_price("gpt-5.6").is_some());
        assert!(model_price("gpt-5.6-sol-2026-08-24").is_some());
        assert!(model_price("gpt-5.5-2026-04-23").is_some());
        assert!(model_price("gpt-5.4").is_some());
        assert!(model_price("gpt-5.4-2026-03-05").is_some());
        assert!(model_price("codex-auto-review").is_some());
        assert!(model_price("gpt-5.5-pro").is_none());
    }

    #[test]
    fn 活动和归档日志共同生成上下周期估值() {
        let codex_home = tempfile::tempdir().unwrap();
        let now = Utc::now().timestamp();
        let current_reset = now + 3 * 24 * 60 * 60;
        let previous_reset = current_reset - 7 * 24 * 60 * 60;
        write_rollout_file(
            codex_home.path(),
            "sessions",
            "rollout-current.jsonl",
            now - 300,
            current_reset,
        );
        write_rollout_file(
            codex_home.path(),
            "archived_sessions",
            "rollout-previous.jsonl",
            previous_reset - 300,
            previous_reset,
        );

        let estimate = estimate_from_home(codex_home.path(), current_reset, now).unwrap();
        let previous = estimate.previous.unwrap();
        let current = estimate.current.unwrap();

        assert_eq!(previous.status, EstimateStatus::Ready);
        assert_eq!(current.status, EstimateStatus::Ready);
        assert!((previous.full_quota_usd.unwrap() - 40.0).abs() < 0.000_001);
        assert!((current.full_quota_usd.unwrap() - 40.0).abs() < 0.000_001);
    }

    #[test]
    fn 任一会话目录存在时都能独立估算() {
        for directory in ["sessions", "archived_sessions"] {
            let codex_home = tempfile::tempdir().unwrap();
            let now = Utc::now().timestamp();
            let current_reset = now + 3 * 24 * 60 * 60;
            write_rollout_file(
                codex_home.path(),
                directory,
                "rollout-current.jsonl",
                now - 300,
                current_reset,
            );

            let estimate = estimate_from_home(codex_home.path(), current_reset, now).unwrap();

            assert_eq!(estimate.current.unwrap().status, EstimateStatus::Ready);
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn 并发估算共享缓存且结果一致() {
        let codex_home = tempfile::tempdir().unwrap();
        let now = Utc::now().timestamp();
        let current_reset = now + 3 * 24 * 60 * 60;
        write_rollout_file(
            codex_home.path(),
            "sessions",
            "rollout-concurrent.jsonl",
            now - 300,
            current_reset,
        );
        let estimator = QuotaEstimator::new();
        let first_home = codex_home.path().to_path_buf();
        let second_home = first_home.clone();

        let (first, second) = tokio::join!(
            estimator.estimate_from_codex_home(first_home, current_reset, now),
            estimator.estimate_from_codex_home(second_home, current_reset, now)
        );

        assert_eq!(first.unwrap(), second.unwrap());
    }

    #[test]
    fn 活动和归档目录都不存在时返回错误() {
        let codex_home = tempfile::tempdir().unwrap();
        let error = estimate_from_home(codex_home.path(), 10_000, 1_000)
            .unwrap_err()
            .to_string();

        assert!(error.contains("活动及归档会话目录均不存在"));
    }

    #[test]
    fn 同时兼容两个周窗口字段() {
        let base = json!({
            "timestamp": "2026-08-24T00:00:00Z",
            "type": "event_msg",
            "payload": {
                "type": "token_count",
                "info": { "last_token_usage": { "input_tokens": 1000 } },
                "rate_limits": {
                    "secondary": {
                        "used_percent": 5,
                        "window_minutes": 10080,
                        "resets_at": 1788134400_i64
                    }
                }
            }
        });

        let event = parse_usage_event(&base, Some("gpt-5.6-sol")).unwrap();
        assert_eq!(event.used_percent, 5.0);
    }

    #[test]
    fn 过期和超出八天的重置记录会跳过() {
        let record = json!({
            "timestamp": "2026-08-24T00:00:00Z",
            "type": "event_msg",
            "payload": {
                "type": "token_count",
                "rate_limits": {
                    "primary": {
                        "used_percent": 5,
                        "window_minutes": 10080,
                        "resets_at": 1786924800_i64
                    }
                }
            }
        });

        assert!(parse_usage_event(&record, Some("gpt-5.6-sol")).is_none());
    }

    #[test]
    fn 重置时间漂移会归入同一周期() {
        let events = vec![
            test_event(100, 1_000, 0.0, Some(1.0)),
            test_event(200, 1_500, 1.0, Some(1.0)),
            test_event(300, 3_000, 2.0, Some(1.0)),
        ];

        let clusters = cluster_events(events);
        assert_eq!(clusters.len(), 2);
        assert_eq!(clusters[0].events.len(), 2);
    }

    #[test]
    fn 稳定样本排除周期首段后恢复满额估值() {
        let reset_at = 10_000;
        let mut events = Vec::new();
        for percent in 0..=12 {
            events.push(test_event(
                1_000 + i64::from(percent),
                reset_at,
                f64::from(percent),
                Some(if percent == 0 { 0.0 } else { 1.0 }),
            ));
        }

        let result = estimate_from_events(events, reset_at);
        assert_eq!(result.price_table_as_of, PRICE_TABLE_AS_OF);
        let current = result.current.unwrap();
        assert_eq!(current.status, EstimateStatus::Ready);
        assert!((current.full_quota_usd.unwrap() - 100.0).abs() < 0.000_001);
        assert_eq!(current.sample_count, 11);
        assert_eq!(current.percent_span, 11);
        assert_eq!(current.unpriced_event_count, 1);
        assert_eq!(current.suspected_remote_interval_count, 0);
    }

    #[test]
    fn 周期首个有效候选优先于空闲跨设备判断() {
        let reset_at = 10_000;
        let events = vec![
            test_event(1_000, reset_at, 0.0, Some(0.0)),
            test_event(1_900, reset_at, 1.0, Some(1.0)),
            test_event(1_901, reset_at, 2.0, Some(1.0)),
            test_event(1_902, reset_at, 3.0, Some(1.0)),
            test_event(1_903, reset_at, 4.0, Some(1.0)),
        ];

        let current = estimate_from_events(events, reset_at).current.unwrap();
        assert_eq!(current.status, EstimateStatus::Ready);
        assert!((current.full_quota_usd.unwrap() - 100.0).abs() < 0.000_001);
        assert_eq!(current.sample_count, 3);
        assert_eq!(current.percent_span, 3);
        assert_eq!(current.unpriced_event_count, 1);
        assert_eq!(current.suspected_remote_interval_count, 0);
    }

    #[test]
    fn 首段后的十五分钟空闲边界会被隔离() {
        let reset_at = 10_000;
        let events = vec![
            test_event(1_000, reset_at, 0.0, Some(0.0)),
            test_event(1_001, reset_at, 1.0, Some(1.0)),
            test_event(1_002, reset_at, 2.0, Some(1.0)),
            test_event(1_902, reset_at, 22.0, Some(1.0)),
            test_event(1_903, reset_at, 23.0, Some(1.0)),
            test_event(1_904, reset_at, 24.0, Some(1.0)),
        ];

        let current = estimate_from_events(events, reset_at).current.unwrap();
        assert_eq!(current.status, EstimateStatus::Ready);
        assert!((current.full_quota_usd.unwrap() - 100.0).abs() < 0.000_001);
        assert_eq!(current.sample_count, 3);
        assert_eq!(current.percent_span, 3);
        assert_eq!(current.unpriced_event_count, 1);
        assert_eq!(current.suspected_remote_interval_count, 1);
    }

    #[test]
    fn 高低成本短时突发和模型切换全部进入估值() {
        let reset_at = 10_000;
        let sol_cost = price_token_usage("gpt-5.6-sol", usage(100_000, 0, 0, 0)).unwrap();
        let luna_cost = price_token_usage("gpt-5.6-luna", usage(100_000, 0, 0, 0)).unwrap();
        let costs = [0.0, sol_cost, sol_cost, luna_cost, 5.0, 0.01, luna_cost];
        let events = costs
            .into_iter()
            .enumerate()
            .map(|(index, cost)| {
                test_event(
                    1_000 + i64::try_from(index).unwrap(),
                    reset_at,
                    index as f64,
                    Some(cost),
                )
            })
            .collect();

        let current = estimate_from_events(events, reset_at).current.unwrap();
        assert_eq!(current.status, EstimateStatus::Ready);
        assert_eq!(current.sample_count, 5);
        assert_eq!(current.percent_span, 5);
        assert_eq!(current.unpriced_event_count, 1);
        assert_eq!(current.suspected_remote_interval_count, 0);
    }

    #[test]
    fn 无效候选计入未计价且不占用首个有效候选() {
        let reset_at = 10_000;
        let events = vec![
            test_event(1_000, reset_at, 0.0, Some(0.0)),
            test_event(1_900, reset_at, 1.0, Some(0.0)),
            test_event(1_901, reset_at, 2.0, Some(1.0)),
            test_event(1_902, reset_at, 3.0, Some(1.0)),
            test_event(1_903, reset_at, 4.0, Some(1.0)),
            test_event(1_904, reset_at, 5.0, Some(1.0)),
        ];

        let current = estimate_from_events(events, reset_at).current.unwrap();
        assert_eq!(current.status, EstimateStatus::Ready);
        assert_eq!(current.sample_count, 3);
        assert_eq!(current.percent_span, 3);
        assert_eq!(current.unpriced_event_count, 2);
        assert_eq!(current.suspected_remote_interval_count, 0);
    }

    #[test]
    fn 固定本周样本取消成本离群后得到预期估值() {
        let reset_at = 10_000;
        let full_quota_values = [
            44.602, 166.919, 161.708, 138.49, 79.2, 90.501, 95.0, 96.0, 97.1092, 98.56, 100.0,
        ];
        let mut events = vec![test_event(1_000, reset_at, 0.0, Some(0.0))];
        events.extend(
            full_quota_values
                .into_iter()
                .enumerate()
                .map(|(index, full_quota_usd)| {
                    test_event(
                        1_001 + i64::try_from(index).unwrap(),
                        reset_at,
                        (index + 1) as f64,
                        Some(full_quota_usd / 100.0),
                    )
                }),
        );

        let current = estimate_from_events(events, reset_at).current.unwrap();
        assert_eq!(current.status, EstimateStatus::Ready);
        assert!((current.full_quota_usd.unwrap() - 97.1092).abs() < 0.000_001);
        assert_eq!(current.sample_count, 10);
        assert_eq!(current.percent_span, 10);
        assert_eq!(current.unpriced_event_count, 1);
        assert_eq!(current.suspected_remote_interval_count, 0);
    }

    #[test]
    fn 非线性样本满足基础门槛即可展示估值() {
        let reset_at = 10_000;
        let percentages = [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 15.0];
        let events = percentages
            .into_iter()
            .enumerate()
            .map(|(index, percent)| {
                test_event(
                    1_000 + i64::try_from(index).unwrap(),
                    reset_at,
                    percent,
                    Some(1.0),
                )
            })
            .collect();

        let current = estimate_from_events(events, reset_at).current.unwrap();
        assert_eq!(current.status, EstimateStatus::Ready);
        assert!(current.full_quota_usd.is_some());
    }

    #[test]
    fn 样本和跨度恰好达到门槛时展示估值() {
        let reset_at = 10_000;
        let events = [(0.0, 0.0), (0.5, 0.5), (1.0, 0.5), (1.5, 0.5), (2.5, 1.0)]
            .into_iter()
            .enumerate()
            .map(|(index, (percent, cost))| {
                test_event(
                    1_000 + i64::try_from(index).unwrap(),
                    reset_at,
                    percent,
                    Some(cost),
                )
            })
            .collect();

        let current = estimate_from_events(events, reset_at).current.unwrap();
        assert_eq!(current.sample_count, 3);
        assert_eq!(current.percent_span, 2);
        assert_eq!(current.status, EstimateStatus::Ready);
        assert!(current.full_quota_usd.is_some());
    }

    #[test]
    fn 唯一跨度不足时不返回金额() {
        let reset_at = 10_000;
        let events = [0.0, 0.3, 0.6, 1.0]
            .into_iter()
            .enumerate()
            .map(|(index, percent)| {
                test_event(
                    1_000 + i64::try_from(index).unwrap(),
                    reset_at,
                    percent,
                    Some(if index == 0 { 0.0 } else { 1.0 }),
                )
            })
            .collect();

        let current = estimate_from_events(events, reset_at).current.unwrap();
        assert_eq!(current.sample_count, 2);
        assert_eq!(current.percent_span, 1);
        assert_eq!(current.unpriced_event_count, 1);
        assert_eq!(current.status, EstimateStatus::Collecting);
        assert_eq!(current.full_quota_usd, None);
    }

    #[test]
    fn 样本不足时不返回金额() {
        let reset_at = 10_000;
        let events = (0..=2)
            .map(|percent| {
                test_event(
                    1_000 + i64::from(percent),
                    reset_at,
                    f64::from(percent),
                    Some(1.0),
                )
            })
            .collect();

        let current = estimate_from_events(events, reset_at).current.unwrap();
        assert_eq!(current.sample_count, 1);
        assert_eq!(current.percent_span, 1);
        assert_eq!(current.unpriced_event_count, 1);
        assert_eq!(current.status, EstimateStatus::Collecting);
        assert_eq!(current.full_quota_usd, None);
    }

    #[test]
    fn 未计价事件会切断估算样本段() {
        let reset_at = 10_000;
        let mut events = (0..6)
            .map(|percent| {
                test_event(
                    1_000 + i64::from(percent),
                    reset_at,
                    f64::from(percent),
                    Some(1.0),
                )
            })
            .collect::<Vec<_>>();
        events.push(test_event(1_006, reset_at, 6.0, None));
        events.extend((7..=12).map(|percent| {
            test_event(
                1_000 + i64::from(percent),
                reset_at,
                f64::from(percent),
                Some(1.0),
            )
        }));

        let current = estimate_from_events(events, reset_at).current.unwrap();
        assert_eq!(current.unpriced_event_count, 2);
        assert_eq!(current.sample_count, 9);
        assert_eq!(current.percent_span, 9);
    }

    #[test]
    fn 重叠样本段只计算唯一覆盖跨度() {
        let reset_at = 10_000;
        let events = vec![
            test_event(1_000, reset_at, 0.0, Some(0.0)),
            test_event(1_001, reset_at, 55.0, Some(55.0)),
            test_event(1_002, reset_at, 33.0, Some(0.0)),
            test_event(1_003, reset_at, 60.0, Some(27.0)),
        ];

        let current = estimate_from_events(events, reset_at).current.unwrap();
        assert_eq!(current.sample_count, 1);
        assert_eq!(current.percent_span, 27);
        assert_eq!(current.unpriced_event_count, 1);
    }

    #[test]
    fn 分离样本段不会填补未观察区间() {
        let reset_at = 10_000;
        let events = vec![
            test_event(1_000, reset_at, 10.0, Some(0.0)),
            test_event(1_001, reset_at, 20.0, Some(10.0)),
            test_event(1_002, reset_at, 25.0, None),
            test_event(1_003, reset_at, 30.0, Some(0.0)),
            test_event(1_004, reset_at, 35.0, Some(5.0)),
        ];

        let current = estimate_from_events(events, reset_at).current.unwrap();
        assert_eq!(current.percent_span, 5);
        assert_eq!(current.unpriced_event_count, 2);
    }

    #[test]
    fn 估算序列化不包含_r_平方字段() {
        let current = estimate_from_events(vec![test_event(1_000, 10_000, 1.0, Some(0.0))], 10_000)
            .current
            .unwrap();
        let serialized = serde_json::to_value(current).unwrap();

        assert!(serialized.get("rSquared").is_none());
        assert_eq!(
            serialized.get("suspectedRemoteIntervalCount"),
            Some(&json!(0))
        );
    }

    #[test]
    fn gpt_6系列含缓存写入的日志可生成周额度估值() {
        let reset_at = 10_000;
        for (model, expected) in [
            ("gpt-6.2-sol", 45.8),
            ("gpt-6.2-astra", 183.2),
            ("gpt-6.3-astra", 183.2),
            ("gpt-6.3-astra-healthcare", 183.2),
            ("gpt-6-astra", 233.0),
            ("gpt-6.1-sol", 45.8),
            ("gpt-6.1-terra", 22.9),
        ] {
            let codex_home = tempfile::tempdir().unwrap();
            let sessions = codex_home.path().join("sessions");
            fs::create_dir_all(&sessions).unwrap();
            let mut file = File::create(sessions.join("rollout-cache-write.jsonl")).unwrap();
            writeln!(
                file,
                "{}",
                json!({
                    "type": "turn_context", "payload": { "model": model }
                })
            )
            .unwrap();
            for percent in 0..=4 {
                let timestamp = Utc
                    .timestamp_opt(1_000 + i64::from(percent), 0)
                    .single()
                    .unwrap()
                    .to_rfc3339_opts(SecondsFormat::Secs, true);
                let record = json!({
                    "timestamp": timestamp,
                    "type": "event_msg",
                    "payload": {
                        "type": "token_count",
                        "info": {
                            "last_token_usage": {
                                "input_tokens": 200_000,
                                "cached_input_tokens": 80_000,
                                "cache_write_input_tokens": 20_000,
                                "output_tokens": 20_000,
                                "reasoning_output_tokens": 10_000,
                                "total_tokens": 220_000
                            },
                            "total_token_usage": {
                                "input_tokens": 200_000 * (percent + 1),
                                "output_tokens": 20_000 * (percent + 1),
                                "total_tokens": 220_000 * (percent + 1)
                            }
                        },
                        "rate_limits": {
                            "secondary": {
                                "used_percent": percent,
                                "window_minutes": WEEKLY_WINDOW_MINS,
                                "resets_at": reset_at
                            }
                        }
                    }
                });
                writeln!(file, "{record}").unwrap();
            }
            drop(file);

            let estimate = estimate_from_home(codex_home.path(), reset_at, 1_010).unwrap();
            assert_eq!(estimate.price_table_as_of, "2026-12-13");
            let current = estimate.current.unwrap();
            assert_eq!(current.status, EstimateStatus::Ready);
            assert_eq!(current.sample_count, 3);
            assert_eq!(current.percent_span, 3);
            // 仅保留原有周期首段排除，缓存写入事件均正常计价。
            assert_eq!(current.unpriced_event_count, 1);
            assert!(
                (current.full_quota_usd.unwrap() - expected).abs() < 0.000_001,
                "{model}"
            );
        }
    }

    #[test]
    fn codex_auto_review缓存写入不会切断估算样本段() {
        let reset_at = 10_000;
        let event_cost =
            price_token_usage("codex-auto-review", usage(1_000, 200, 100, 100)).unwrap();
        let events = (0..=12)
            .map(|percent| {
                test_event(
                    1_000 + i64::from(percent),
                    reset_at,
                    f64::from(percent),
                    Some(if percent == 0 { 0.0 } else { event_cost }),
                )
            })
            .collect();

        let current = estimate_from_events(events, reset_at).current.unwrap();
        assert_eq!(current.unpriced_event_count, 1);
        assert_eq!(current.sample_count, 11);
        assert_eq!(current.status, EstimateStatus::Ready);
    }

    #[test]
    fn 会选择当前和紧邻上个周期() {
        let previous_reset = 20_000;
        let current_reset = 30_000;
        let mut events = Vec::new();
        for percent in 0..=10 {
            events.push(test_event(
                1_000 + i64::from(percent),
                previous_reset,
                f64::from(percent),
                Some(1.0),
            ));
            events.push(test_event(
                21_000 + i64::from(percent),
                current_reset,
                f64::from(percent),
                Some(1.0),
            ));
        }

        let result = estimate_from_events(events, current_reset + 60);
        assert!(result.previous.is_some());
        assert!(result.current.is_some());
        assert!(result.current.unwrap().cycle_ends_at.contains("1970-01-01"));
    }

    fn write_rollout_file(
        codex_home: &Path,
        directory: &str,
        file_name: &str,
        start_at: i64,
        reset_at: i64,
    ) -> PathBuf {
        let directory = codex_home.join(directory);
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join(file_name);
        let mut file = File::create(&path).unwrap();
        let start_timestamp = Utc
            .timestamp_opt(start_at, 0)
            .single()
            .unwrap()
            .to_rfc3339_opts(SecondsFormat::Secs, true);
        writeln!(
            file,
            "{}",
            json!({
                "timestamp": start_timestamp,
                "type": "turn_context",
                "payload": { "model": "gpt-5.6-sol" }
            })
        )
        .unwrap();

        for (index, used_percent) in [0.0, 1.0, 2.0, 3.0, 4.0].into_iter().enumerate() {
            let timestamp = Utc
                .timestamp_opt(start_at + i64::try_from(index).unwrap(), 0)
                .single()
                .unwrap()
                .to_rfc3339_opts(SecondsFormat::Secs, true);
            let last_input_tokens = if index == 0 { 0 } else { 100_000 };
            let total_input_tokens = u64::try_from(index).unwrap() * 100_000;
            writeln!(
                file,
                "{}",
                json!({
                    "timestamp": timestamp,
                    "type": "event_msg",
                    "payload": {
                        "type": "token_count",
                        "info": {
                            "last_token_usage": {
                                "input_tokens": last_input_tokens,
                                "output_tokens": 0,
                                "total_tokens": last_input_tokens
                            },
                            "total_token_usage": {
                                "input_tokens": total_input_tokens,
                                "output_tokens": 0,
                                "total_tokens": total_input_tokens
                            }
                        },
                        "rate_limits": {
                            "primary": {
                                "used_percent": used_percent,
                                "window_minutes": WEEKLY_WINDOW_MINS,
                                "resets_at": reset_at
                            }
                        }
                    }
                })
            )
            .unwrap();
        }

        path
    }

    fn test_event(
        timestamp: i64,
        reset_at: i64,
        used_percent: f64,
        cost_usd: Option<f64>,
    ) -> UsageEvent {
        UsageEvent {
            timestamp: Utc.timestamp_opt(timestamp, 0).single().unwrap(),
            reset_at,
            used_percent,
            cost_usd,
        }
    }
}
