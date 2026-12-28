//! What the widgets show, asked by the server: the browser never talks to the services itself,
//! so tokens stay here and self-signed certificates are not its problem.
//!
//! Answers are kept for a while — weather and feeds for minutes, container and node states for
//! seconds — so a dashboard open on three devices asks no more than one.

use crate::auth::Owner;
use crate::net;
use crate::store::Integration;
use crate::{ApiError, ApiResult, AppState};
use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::{Duration, Instant};

type Answer = Result<Value, String>;

#[derive(Default)]
pub struct Cache {
    answers: Mutex<HashMap<String, (Instant, Answer)>>,
}

impl Cache {
    pub fn clear(&self) {
        self.answers.lock().clear();
    }

    fn get(&self, key: &str, fresh: Duration) -> Option<Result<Value, String>> {
        let answers = self.answers.lock();
        let (at, answer) = answers.get(key)?;
        // A failure is asked again sooner.
        let fresh = if answer.is_ok() { fresh } else { fresh.min(Duration::from_secs(20)) };
        (at.elapsed() < fresh).then(|| answer.clone())
    }

    fn put(&self, key: String, answer: Result<Value, String>) {
        let mut answers = self.answers.lock();
        if answers.len() > 1000 {
            answers.clear();
        }
        answers.insert(key, (Instant::now(), answer));
    }
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/widgets/{id}", get(widget))
}

fn freshness(kind: &str) -> Duration {
    Duration::from_secs(match kind {
        "weather" => 600,
        "rss" => 600,
        "immich" => 300,
        "loki" => 60,
        _ => 15,
    })
}

async fn widget(State(state): State<AppState>, _: Owner, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let board = crate::board::load(&state)?;
    let item = board.item(&id).ok_or_else(ApiError::not_found)?.clone();
    if let Some(answer) = state.widgets.get(&id, freshness(&item.kind)) {
        return Ok(Json(wrap(answer)));
    }
    let answer = match item.kind.as_str() {
        "weather" => weather(&state, &item.options).await,
        "rss" => rss(&state, &item.options).await,
        "immich" | "kuma" | "docker" | "proxmox" | "loki" | "prometheus" => match item.integration.as_deref() {
            Some(integration) => match state.store.integration(integration)? {
                Some(it) if it.kind == item.kind => read_integration(&state, &it, &item.options).await,
                Some(_) => Err("die Integration ist von anderer Art".into()),
                None => Err("die Integration gibt es nicht mehr".into()),
            },
            None => Err("keine Integration gewählt".into()),
        },
        _ => Err("diese Kachel hat keine Daten".into()),
    };
    state.widgets.put(id, answer.clone());
    Ok(Json(wrap(answer)))
}

fn wrap(answer: Result<Value, String>) -> Value {
    match answer {
        Ok(data) => json!({ "ok": true, "data": data }),
        Err(error) => json!({ "ok": false, "error": error }),
    }
}

/// What an integration's service says now, for a widget with these options.
pub async fn read_integration(state: &AppState, it: &Integration, options: &Value) -> Result<Value, String> {
    let secret = crate::integrations::secret(state, it);
    let needs = crate::integrations::KINDS.iter().any(|(kind, needs)| *kind == it.kind && *needs);
    if needs && secret.is_none() {
        return Err("kein API-Token hinterlegt".into());
    }
    let client = state.net.client(it.insecure_tls);
    let base = it.url.trim_end_matches('/');
    let secret = secret.unwrap_or_default();
    match it.kind.as_str() {
        "immich" => immich(client, base, &secret).await,
        "kuma" => kuma(client, base, &secret).await,
        "docker" => docker(client, base).await,
        "proxmox" => proxmox(client, base, &secret).await,
        "loki" => loki(client, base, options).await,
        "prometheus" => prometheus(client, base, options).await,
        _ => Err("unbekannte Integration".into()),
    }
}

// ── Weather: Open-Meteo, no key needed ──

async fn weather(state: &AppState, options: &Value) -> Result<Value, String> {
    let latitude = options["latitude"].as_f64().ok_or("kein Ort eingestellt")?;
    let longitude = options["longitude"].as_f64().ok_or("kein Ort eingestellt")?;
    let unit = if options["fahrenheit"].as_bool() == Some(true) { "fahrenheit" } else { "celsius" };
    let request = state.net.verified.get("https://api.open-meteo.com/v1/forecast").query(&[
        ("latitude", latitude.to_string()),
        ("longitude", longitude.to_string()),
        (
            "current",
            "temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,is_day,wind_speed_10m".into(),
        ),
        ("daily", "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max".into()),
        ("timezone", "auto".into()),
        ("forecast_days", "7".into()),
        ("temperature_unit", unit.into()),
    ]);
    let answer = net::json(request).await?;
    Ok(json!({ "current": answer["current"], "daily": answer["daily"], "unit": unit }))
}

// ── Feeds ──

async fn rss(state: &AppState, options: &Value) -> Result<Value, String> {
    let feeds: Vec<&str> =
        options["feeds"].as_array().map(|feeds| feeds.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    if feeds.is_empty() {
        return Err("kein Feed eingestellt".into());
    }
    let max = options["max"].as_u64().unwrap_or(10).clamp(1, 50) as usize;
    let mut entries = Vec::new();
    let mut errors = Vec::new();
    for url in feeds.iter().take(10) {
        if !crate::is_web_url(url) {
            errors.push(format!("{url}: keine http(s)-Adresse"));
            continue;
        }
        match fetch_feed(state, url).await {
            Ok(mut found) => entries.append(&mut found),
            Err(error) => errors.push(error),
        }
    }
    if entries.is_empty() && !errors.is_empty() {
        return Err(errors.join("; "));
    }
    entries.sort_by(|a: &Value, b: &Value| b["date"].as_str().cmp(&a["date"].as_str()));
    entries.truncate(max);
    Ok(json!({ "entries": entries }))
}

async fn fetch_feed(state: &AppState, url: &str) -> Result<Vec<Value>, String> {
    let response = state.net.verified.get(url).send().await.map_err(net::describe)?;
    if !response.status().is_success() {
        return Err(format!("antwortet mit {}", response.status()));
    }
    let body = net::body(response).await?;
    let feed = feed_rs::parser::parse(body.as_slice()).map_err(|_| "kein Feed".to_string())?;
    let source = feed.title.map(|title| title.content).unwrap_or_default();
    Ok(feed
        .entries
        .into_iter()
        .map(|entry| {
            let date = entry.published.or(entry.updated).map(|date| date.to_rfc3339());
            let summary =
                entry.summary.map(|text| text.content).or_else(|| entry.content.and_then(|content| content.body));
            json!({
                "title": entry.title.map(|title| plain(&title.content, 300)).unwrap_or_default(),
                "link": entry.links.first().map(|link| link.href.clone()).filter(|href| crate::is_web_url(href)),
                "date": date,
                "summary": summary.map(|text| plain(&text, 600)).unwrap_or_default(),
                "source": source,
            })
        })
        .collect())
}

/// Text without its HTML, the usual entities decoded, at most `max` characters.
pub fn plain(html: &str, max: usize) -> String {
    let mut out = String::with_capacity(html.len().min(max * 2));
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#039;", "'")
        .replace("&amp;", "&");
    let words = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() > max {
        let cut: String = words.chars().take(max).collect();
        format!("{}…", cut.trim_end())
    } else {
        words
    }
}

// ── Immich ──

async fn immich(client: &reqwest::Client, base: &str, key: &str) -> Result<Value, String> {
    let stats = net::json(client.get(format!("{base}/api/server/statistics")).header("x-api-key", key)).await?;
    Ok(json!({
        "photos": stats["photos"],
        "videos": stats["videos"],
        "usage": stats["usage"],
        "users": stats["usageByUser"].as_array().map_or(0, Vec::len),
    }))
}

// ── Uptime Kuma: its Prometheus metrics, with an API key ──

async fn kuma(client: &reqwest::Client, base: &str, key: &str) -> Result<Value, String> {
    let text = net::text(client.get(format!("{base}/metrics")).basic_auth("", Some(key))).await?;
    let monitors = kuma_monitors(&text);
    if monitors.is_empty() && !text.contains("monitor_status") {
        return Err("die Antwort hat keine Monitore – ist das Uptime Kuma?".into());
    }
    let up = monitors.iter().filter(|monitor| monitor["status"] == 1).count();
    Ok(json!({ "monitors": monitors, "up": up, "total": monitors.len() }))
}

/// The monitors in Uptime Kuma's metrics: name, status (0 down, 1 up, 2 pending, 3
/// maintenance), response time and certificate days.
pub fn kuma_monitors(text: &str) -> Vec<Value> {
    let mut monitors: Vec<(String, Value)> = Vec::new();
    for line in text.lines() {
        let Some((metric, rest)) = line.split_once('{') else { continue };
        let field = match metric {
            "monitor_status" => "status",
            "monitor_response_time" => "ms",
            "monitor_cert_days_remaining" => "cert_days",
            _ => continue,
        };
        let Some((labels, value)) = rest.rsplit_once('}') else { continue };
        let Ok(value) = value.trim().parse::<f64>() else { continue };
        let labels = prometheus_labels(labels);
        let Some(name) = labels.get("monitor_name").cloned() else { continue };
        let index = match monitors.iter().position(|(known, _)| *known == name) {
            Some(index) => index,
            None => {
                let url = labels.get("monitor_url").filter(|url| crate::is_web_url(url)).cloned();
                monitors.push((
                    name.clone(),
                    json!({ "name": name, "type": labels.get("monitor_type"), "url": url, "status": null, "ms": null }),
                ));
                monitors.len() - 1
            }
        };
        monitors[index].1[field] = if value.fract() == 0.0 { json!(value as i64) } else { json!(value) };
    }
    monitors.into_iter().map(|(_, monitor)| monitor).collect()
}

fn prometheus_labels(text: &str) -> HashMap<String, String> {
    let mut labels = HashMap::new();
    let mut rest = text;
    while let Some((key, after)) = rest.split_once("=\"") {
        let mut value = String::new();
        let mut chars = after.char_indices();
        let mut end = after.len();
        while let Some((index, c)) = chars.next() {
            match c {
                '\\' => {
                    if let Some((_, escaped)) = chars.next() {
                        value.push(if escaped == 'n' { '\n' } else { escaped });
                    }
                }
                '"' => {
                    end = index + 1;
                    break;
                }
                _ => value.push(c),
            }
        }
        labels.insert(key.trim().trim_start_matches(',').trim().to_string(), value);
        rest = &after[end..];
    }
    labels
}

// ── Docker, through a read-only socket proxy ──

async fn docker(client: &reqwest::Client, base: &str) -> Result<Value, String> {
    let containers = net::json(client.get(format!("{base}/containers/json?all=1"))).await?;
    let info = net::json(client.get(format!("{base}/info"))).await.unwrap_or(Value::Null);
    let mut list: Vec<Value> = containers
        .as_array()
        .ok_or("die Antwort ist keine Container-Liste")?
        .iter()
        .map(|container| {
            let name = container["Names"][0].as_str().unwrap_or_default().trim_start_matches('/');
            json!({
                "name": name,
                "image": container["Image"],
                "state": container["State"],
                "status": container["Status"],
                "health": health(container["Status"].as_str().unwrap_or_default()),
            })
        })
        .collect();
    list.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    let running = list.iter().filter(|container| container["state"] == "running").count();
    Ok(json!({
        "containers": list,
        "running": running,
        "total": list.len(),
        "host": info["Name"],
        "cpus": info["NCPU"],
        "memory": info["MemTotal"],
        "version": info["ServerVersion"],
    }))
}

fn health(status: &str) -> Option<&'static str> {
    if status.contains("(healthy)") {
        Some("healthy")
    } else if status.contains("(unhealthy)") {
        Some("unhealthy")
    } else if status.contains("(health: starting)") {
        Some("starting")
    } else {
        None
    }
}

// ── Proxmox, with a read-only API token ──

async fn proxmox(client: &reqwest::Client, base: &str, token: &str) -> Result<Value, String> {
    let token = token.strip_prefix("PVEAPIToken=").unwrap_or(token);
    let answer = net::json(
        client
            .get(format!("{base}/api2/json/cluster/resources"))
            .header("Authorization", format!("PVEAPIToken={token}")),
    )
    .await?;
    let resources = answer["data"].as_array().ok_or("die Antwort hat keine Ressourcen")?;
    let mut nodes = Vec::new();
    let mut guests = Vec::new();
    let mut storage = Vec::new();
    for resource in resources {
        match resource["type"].as_str() {
            Some("node") => nodes.push(json!({
                "name": resource["node"], "status": resource["status"], "cpu": resource["cpu"],
                "cpus": resource["maxcpu"], "mem": resource["mem"], "maxmem": resource["maxmem"],
                "disk": resource["disk"], "maxdisk": resource["maxdisk"], "uptime": resource["uptime"],
            })),
            Some(kind @ ("qemu" | "lxc")) => guests.push(json!({
                "id": resource["vmid"], "name": resource["name"], "type": kind, "status": resource["status"],
                "node": resource["node"], "cpu": resource["cpu"], "mem": resource["mem"], "maxmem": resource["maxmem"],
                "template": resource["template"].as_i64() == Some(1),
            })),
            Some("storage") if resource["status"] == "available" => storage.push(json!({
                "name": resource["storage"], "node": resource["node"],
                "disk": resource["disk"], "maxdisk": resource["maxdisk"],
            })),
            _ => {}
        }
    }
    guests.retain(|guest| guest["template"] != true);
    guests.sort_by_key(|guest| guest["id"].as_i64());
    nodes.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    let running = guests.iter().filter(|guest| guest["status"] == "running").count();
    Ok(json!({ "nodes": nodes, "guests": guests, "running": running, "storage": storage }))
}

// ── Loki: errors per service, counted in buckets ──

/// What counts as an error, in the two ways logs say it: Docker's lines carry a `level`, syslog
/// and the journal a `severity`. One selector cannot ask for either, so there are two.
const LOKI_ERRORS: &[&str] = &[
    r#"{level=~"(?i)(error|err|critical|crit|fatal|panic|alert|emerg)"}"#,
    r#"{severity=~"(?i)(error|err|critical|crit|alert|emerg)"}"#,
];
const BUCKETS: u64 = 24;

async fn loki(client: &reqwest::Client, base: &str, options: &Value) -> Result<Value, String> {
    let hours = options["hours"].as_u64().unwrap_or(24).clamp(1, 168);
    let max = options["max"].as_u64().unwrap_or(8).clamp(1, 30) as usize;
    let custom = options["query"].as_str().map(str::trim).filter(|query| !query.is_empty());
    if custom.is_some_and(|query| query.len() > 1000) {
        return Err("die Abfrage ist zu lang".into());
    }
    let selectors: Vec<&str> = custom.map_or_else(|| LOKI_ERRORS.to_vec(), |query| vec![query]);
    let step = hours * 3600 / BUCKETS;
    let end = now();
    let start = end - step * (BUCKETS - 1);
    let mut results = Vec::new();
    let mut errors = Vec::new();
    for selector in selectors {
        let query =
            format!("sum by (host, container, syslog_identifier, unit, app) (count_over_time({selector}[{step}s]))");
        let request = client.get(format!("{base}/loki/api/v1/query_range")).query(&[
            ("query", query),
            ("start", start.to_string()),
            ("end", end.to_string()),
            ("step", step.to_string()),
        ]);
        match net::json(request).await {
            Ok(answer) => match answer["data"]["result"].as_array() {
                Some(found) => results.extend(found.iter().cloned()),
                None => errors.push("die Antwort hat keine Ergebnisse – ist das Loki?".to_string()),
            },
            Err(error) => errors.push(error),
        }
    }
    if results.is_empty() && !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let mut services = loki_services(&results, start, step);
    let total: u64 = services.iter().map(|service| service["total"].as_u64().unwrap_or(0)).sum();
    let count = services.len();
    services.truncate(max);
    Ok(json!({ "services": services, "total": total, "count": count, "hours": hours }))
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Loki's matrix, one entry per host and service, most errors first: the counts in
/// [`BUCKETS`] buckets from `start` on, `step` seconds each.
pub fn loki_services(results: &[Value], start: u64, step: u64) -> Vec<Value> {
    let mut services: Vec<(String, String, Vec<u64>)> = Vec::new();
    for series in results {
        let metric = &series["metric"];
        let host = metric["host"].as_str().unwrap_or_default().to_string();
        let name = loki_source(metric);
        let index = match services.iter().position(|(h, n, _)| *h == host && *n == name) {
            Some(index) => index,
            None => {
                services.push((host, name, vec![0; BUCKETS as usize]));
                services.len() - 1
            }
        };
        for point in series["values"].as_array().into_iter().flatten() {
            let at = point[0].as_f64().unwrap_or(0.0) as u64;
            let count = point[1].as_str().and_then(|count| count.parse::<f64>().ok()).unwrap_or(0.0) as u64;
            let bucket = (at.saturating_sub(start) / step.max(1)).min(BUCKETS - 1) as usize;
            services[index].2[bucket] += count;
        }
    }
    let mut services: Vec<Value> = services
        .into_iter()
        .map(|(host, name, buckets)| {
            let total: u64 = buckets.iter().sum();
            json!({ "host": host, "name": name, "total": total, "buckets": buckets })
        })
        .filter(|service| service["total"] != 0)
        .collect();
    services.sort_by(|a, b| b["total"].as_u64().cmp(&a["total"].as_u64()));
    services
}

/// Which service a log line comes from: the container, the program, the unit, or the app — as
/// long as that is a name and not a device's MAC and firmware. Empty: the host itself.
fn loki_source(metric: &Value) -> String {
    for label in ["container", "syslog_identifier", "unit"] {
        if let Some(name) = metric[label].as_str().filter(|name| !name.is_empty()) {
            return name.to_string();
        }
    }
    metric["app"].as_str().filter(|app| !app.contains(',')).unwrap_or_default().to_string()
}

// ── Prometheus: what node_exporter says about each host ──

async fn prometheus(client: &reqwest::Client, base: &str, options: &Value) -> Result<Value, String> {
    let job = options["job"].as_str().map(str::trim).filter(|job| !job.is_empty()).unwrap_or("node");
    let by = options["label"].as_str().map(str::trim).filter(|label| !label.is_empty()).unwrap_or("host");
    let fine = |text: &str| text.len() <= 100 && text.chars().all(|c| c.is_ascii_alphanumeric() || "_-.:".contains(c));
    if !fine(job) || !fine(by) || by.contains(['-', '.', ':']) {
        return Err("Job oder Label sind nicht verwendbar".into());
    }
    let on = format!(r#"job="{job}""#);
    let queries = [
        ("cpu", format!(r#"1 - avg by ({by}) (rate(node_cpu_seconds_total{{{on},mode="idle"}}[5m]))"#)),
        ("cpus", format!(r#"count by ({by}) (node_cpu_seconds_total{{{on},mode="idle"}})"#)),
        ("load", format!("max by ({by}) (node_load1{{{on}}})")),
        ("mem", format!("sum by ({by}) (node_memory_MemTotal_bytes{{{on}}} - node_memory_MemAvailable_bytes{{{on}}})")),
        ("maxmem", format!("sum by ({by}) (node_memory_MemTotal_bytes{{{on}}})")),
        (
            "disk",
            format!(
                r#"sum by ({by}) (node_filesystem_size_bytes{{{on},mountpoint="/"}} - node_filesystem_avail_bytes{{{on},mountpoint="/"}})"#
            ),
        ),
        ("maxdisk", format!(r#"sum by ({by}) (node_filesystem_size_bytes{{{on},mountpoint="/"}})"#)),
        ("uptime", format!("max by ({by}) (time() - node_boot_time_seconds{{{on}}})")),
        ("up", format!("max by ({by}) (up{{{on}}})")),
    ];
    let answers = futures_util::future::join_all(
        queries
            .iter()
            .map(|(_, query)| net::json(client.get(format!("{base}/api/v1/query")).query(&[("query", query)]))),
    )
    .await;
    let mut hosts: Vec<(String, Value)> = Vec::new();
    for ((field, _), answer) in queries.iter().zip(answers) {
        let answer = answer?;
        let results =
            answer["data"]["result"].as_array().ok_or("die Antwort hat keine Ergebnisse – ist das Prometheus?")?;
        for result in results {
            let name = result["metric"][by].as_str().unwrap_or_default().to_string();
            let Some(value) = result["value"][1].as_str().and_then(|value| value.parse::<f64>().ok()) else { continue };
            let index = match hosts.iter().position(|(known, _)| *known == name) {
                Some(index) => index,
                None => {
                    hosts.push((name.clone(), json!({ "name": name })));
                    hosts.len() - 1
                }
            };
            hosts[index].1[*field] = if value.is_finite() { json!(value) } else { Value::Null };
        }
    }
    if hosts.is_empty() {
        return Err(format!("keine Werte für den Job {job:?}"));
    }
    hosts.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(json!({ "hosts": hosts.into_iter().map(|(_, host)| host).collect::<Vec<_>>() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kuma_metrics_become_monitors() {
        let text = r#"# HELP monitor_status Monitor Status (1 = UP, 0= DOWN, 2= PENDING, 3= MAINTENANCE)
monitor_status{monitor_name="Mail",monitor_type="http",monitor_url="https://mail.example.com",monitor_hostname="null",monitor_port="null"} 1
monitor_status{monitor_name="NAS \"main\"",monitor_type="ping",monitor_url="null",monitor_hostname="192.0.2.4",monitor_port="null"} 0
monitor_response_time{monitor_name="Mail",monitor_type="http",monitor_url="https://mail.example.com",monitor_hostname="null",monitor_port="null"} 42
monitor_cert_days_remaining{monitor_name="Mail",monitor_type="http",monitor_url="https://mail.example.com",monitor_hostname="null",monitor_port="null"} 61
"#;
        let monitors = kuma_monitors(text);
        assert_eq!(monitors.len(), 2);
        assert_eq!(monitors[0]["name"], "Mail");
        assert_eq!(monitors[0]["status"], 1);
        assert_eq!(monitors[0]["ms"], 42);
        assert_eq!(monitors[0]["cert_days"], 61);
        assert_eq!(monitors[0]["url"], "https://mail.example.com");
        assert_eq!(monitors[1]["name"], "NAS \"main\"");
        assert_eq!(monitors[1]["status"], 0);
        assert_eq!(monitors[1]["url"], Value::Null);
    }

    #[test]
    fn html_becomes_plain_text() {
        assert_eq!(plain("<p>Fish &amp; <b>chips</b></p>\n\n<br/>today", 100), "Fish & chips today");
        assert_eq!(plain("abcdef", 3), "abc…");
    }

    #[test]
    fn container_health_is_read_from_the_status() {
        assert_eq!(health("Up 3 hours (healthy)"), Some("healthy"));
        assert_eq!(health("Up 3 hours"), None);
    }

    #[test]
    fn loki_series_become_services() {
        let results = vec![
            json!({ "metric": { "host": "web", "container": "proxy" }, "values": [[1000, "2"], [1100, "3"]] }),
            json!({ "metric": { "host": "web", "syslog_identifier": "cron", "unit": "cron.service" }, "values": [[1000, "1"]] }),
            json!({ "metric": { "host": "web", "syslog_identifier": "cron" }, "values": [[1300, "1"]] }),
            json!({ "metric": { "host": "ap-1", "app": "00a0c9000001,AP-1.2.3" }, "values": [[3300, "9"]] }),
            json!({ "metric": { "host": "web", "container": "quiet" }, "values": [[1000, "0"]] }),
        ];
        let services = loki_services(&results, 1000, 100);
        assert_eq!(services.len(), 3);
        assert_eq!(services[0]["host"], "ap-1");
        assert_eq!(services[0]["name"], "");
        assert_eq!(services[0]["buckets"][23], 9);
        assert_eq!(services[1]["name"], "proxy");
        assert_eq!(services[1]["total"], 5);
        assert_eq!(services[1]["buckets"][0], 2);
        assert_eq!(services[1]["buckets"][1], 3);
        assert_eq!(services[2]["name"], "cron");
        assert_eq!(services[2]["total"], 2);
    }
}
