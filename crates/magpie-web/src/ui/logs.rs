//! Activity log: audit events and provider attempts, with sensitive values
//! omitted entirely rather than shown as redactions.

use leptos::prelude::*;
use serde_json::Value;

use super::{empty, page_head, shell, status, Icon};

pub struct AuditEntry {
    pub id: i64,
    pub action: String,
    pub action_label: String,
    pub icon: &'static str,
    pub who: String,
    pub target: String,
    pub when: String,
    pub meta: Vec<(String, String)>,
}

pub struct AttemptEntry {
    pub search_id: String,
    pub query: String,
    pub provider: String,
    pub status: String,
    pub http_status: String,
    pub latency: String,
    pub results: String,
    pub error: String,
    pub when: String,
}

pub struct LogsData {
    pub user: String,
    pub actions: Vec<(String, i64)>,
    pub action_filter: String,
    pub attempt_filter: String,
    pub audit: Vec<AuditEntry>,
    pub attempts: Vec<AttemptEntry>,
    pub total_audit: i64,
    pub total_attempts: i64,
}

/// Friendly names for the actions the app writes.
pub fn action_label(action: &str) -> String {
    match action {
        "setup_completed" => "Instance set up".into(),
        "login" => "Signed in".into(),
        "search_queued" => "Quick search queued".into(),
        "intake_search_queued" => "Record search queued".into(),
        "search_rescan" => "Record rescanned".into(),
        "case_created" => "Case created".into(),
        "settings_changed" => "Setting changed".into(),
        other => {
            let mut words = other.replace('_', " ");
            if let Some(first) = words.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            words
        }
    }
}

pub fn action_icon(action: &str) -> &'static str {
    match action {
        "login" | "setup_completed" => "lock",
        "search_queued" | "intake_search_queued" | "search_rescan" => "search",
        "case_created" => "folder",
        "settings_changed" => "settings",
        _ => "notepad",
    }
}

/// Keys that hold credentials, encrypted material or recovery data. The whole
/// key is dropped from the view: nothing is rendered as "[redacted]" because a
/// redaction still reveals that a secret exists and where it lives.
fn sensitive_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    [
        "password",
        "passwd",
        "secret",
        "token",
        "hash",
        "dek",
        "key",
        "recovery",
        "cipher",
        "encrypted",
        "authorization",
        "cookie",
        "session",
        "credential",
        "salt",
    ]
    .iter()
    .any(|needle| key.contains(needle))
}

/// Render a stored audit meta object as readable label/value pairs.
pub fn visible_meta(raw: &str) -> Vec<(String, String)> {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    map.into_iter()
        .filter(|(key, _)| !sensitive_key(key))
        .filter_map(|(key, value)| {
            let value = match value {
                Value::String(text) => text,
                Value::Null => return None,
                other => other.to_string(),
            };
            let value = value.trim();
            if value.is_empty() {
                return None;
            }
            let label = {
                let mut label = key.replace('_', " ");
                if let Some(first) = label.get_mut(0..1) {
                    first.make_ascii_uppercase();
                }
                label
            };
            let value = if value.chars().count() > 240 {
                format!("{}...", value.chars().take(240).collect::<String>())
            } else {
                value.to_string()
            };
            Some((label, value))
        })
        .collect()
}

pub fn page(data: LogsData) -> String {
    let LogsData {
        user,
        actions,
        action_filter,
        attempt_filter,
        audit,
        attempts,
        total_audit,
        total_attempts,
    } = data;

    let action_options = actions
        .iter()
        .map(|(action, count)| {
            let selected = action == &action_filter;
            view! {
                <option value=action.clone() selected=selected>
                    {format!("{} ({count})", action_label(action))}
                </option>
            }
        })
        .collect_view();

    let audit_view: AnyView = if audit.is_empty() {
        empty("No audit events match this filter.")
    } else {
        view! {
            <ol class="log-list">
                {audit.into_iter().map(|entry| {
                    let meta = entry.meta.into_iter().map(|(label, value)| view! {
                        <div>
                            <dt>{label}</dt>
                            <dd>{value}</dd>
                        </div>
                    }).collect_view();
                    let target = if entry.target.is_empty() {
                        ().into_any()
                    } else {
                        view! { <span class="log-target mono">{entry.target}</span> }.into_any()
                    };
                    view! {
                        <li class="log-entry">
                            <span class="log-icon"><Icon name=entry.icon/></span>
                            <div class="log-main">
                                <div class="log-line">
                                    <span class="log-action">{entry.action_label}</span>
                                    <span class="quiet">{entry.who}</span>
                                    <span class="quiet nowrap log-when">{entry.when}</span>
                                </div>
                                {target}
                                {if meta.is_empty() {
                                    ().into_any()
                                } else {
                                    view! { <dl class="log-meta">{meta}</dl> }.into_any()
                                }}
                            </div>
                        </li>
                    }
                }).collect_view()}
            </ol>
        }
        .into_any()
    };

    let attempts_view: AnyView = if attempts.is_empty() {
        empty("No provider attempts match this filter.")
    } else {
        view! {
            <div class="table-wrap">
            <table class="attempts-table">
                <caption class="sr-only">"Provider attempts"</caption>
                <thead>
                    <tr>
                        <th scope="col">"Provider"</th>
                        <th scope="col">"Query"</th>
                        <th scope="col">"Status"</th>
                        <th scope="col">"HTTP"</th>
                        <th scope="col">"Time"</th>
                        <th scope="col">"Results"</th>
                        <th scope="col">"Detail"</th>
                        <th scope="col">"When"</th>
                    </tr>
                </thead>
                <tbody>
                    {attempts.into_iter().map(|attempt| {
                        let search = view! {
                            <a class="mono" href=format!("/searches/{}", attempt.search_id)>
                                {attempt.query.clone()}
                            </a>
                        }.into_any();
                        view! {
                            <tr>
                                <td class="mono">{attempt.provider}</td>
                                <td>{search}</td>
                                <td>{status(&attempt.status)}</td>
                                <td class="quiet nowrap">{attempt.http_status}</td>
                                <td class="quiet nowrap">{attempt.latency}</td>
                                <td class="quiet nowrap">{attempt.results}</td>
                                <td class="quiet wrap">{attempt.error}</td>
                                <td class="quiet nowrap">{attempt.when}</td>
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
            </table>
            </div>
        }
        .into_any()
    };

    let meta = format!("{total_audit} audit events / {total_attempts} provider attempts");
    let body = view! {
        {page_head("Activity log", &meta, ().into_any())}

        <section class="section">
            <div class="section-head">
                <h2>"Audit trail"</h2>
                <form class="filters" method="get" action="/logs">
                    <label class="sr-only" for="action">"Filter by action"</label>
                    <select id="action" name="action" data-auto-submit>
                        <option value="">"All actions"</option>
                        {action_options}
                    </select>
                    <noscript><button class="btn" type="submit">"Filter"</button></noscript>
                </form>
            </div>
            <p class="form-note">
                "Every sign in, search, rescan and settings change is recorded. Credentials, keys and encrypted values are not shown."
            </p>
            {audit_view}
        </section>

        <section class="section">
            <div class="section-head">
                <h2>"Provider attempts"</h2>
                <form class="filters" method="get" action="/logs">
                    <input type="hidden" name="action" value=action_filter.clone()/>
                    <label class="sr-only" for="attempt_status">"Filter by status"</label>
                    <select id="attempt_status" name="attempt_status" data-auto-submit>
                        <option value="" selected=attempt_filter.is_empty()>"All statuses"</option>
                        <option value="ok" selected=attempt_filter == "ok">"Succeeded"</option>
                        <option value="empty" selected=attempt_filter == "empty">"Empty"</option>
                        <option value="timeout" selected=attempt_filter == "timeout">"Timed out"</option>
                        <option value="rate" selected=attempt_filter == "rate">"Rate limited"</option>
                        <option value="blocked" selected=attempt_filter == "blocked">"Blocked"</option>
                        <option value="network" selected=attempt_filter == "network">"Network error"</option>
                        <option value="parse" selected=attempt_filter == "parse">"Parse error"</option>
                        <option value="skipped" selected=attempt_filter == "skipped">"Skipped"</option>
                    </select>
                    <noscript><button class="btn" type="submit">"Filter"</button></noscript>
                </form>
            </div>
            <p class="form-note">
                "One row per provider call, including failures and empty responses, so it is clear what ran and what did not."
            </p>
            {attempts_view}
        </section>
    };

    shell(
        "Activity log",
        "logs",
        &user,
        ().into_any(),
        body.into_any(),
    )
}
