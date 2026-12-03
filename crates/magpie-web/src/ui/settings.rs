//! Instance settings, provider switches and locale.

use std::collections::BTreeSet;

use leptos::prelude::*;

use super::{page_head, shell, Icon};

pub struct SettingsData {
    pub user: String,
    pub timezone: String,
    pub zone: String,
    pub version: String,
    pub unlocked: bool,
    pub uptime: String,
    pub saved: bool,
    pub providers_enabled: usize,
    pub providers_total: usize,
}

pub fn page(data: SettingsData) -> String {
    let SettingsData {
        user,
        timezone,
        zone,
        version,
        unlocked,
        uptime,
        saved,
        providers_enabled,
        providers_total,
    } = data;

    let saved_view: AnyView = if saved {
        view! { <span class="notice inline" role="status">"Saved"</span> }.into_any()
    } else {
        ().into_any()
    };

    let key_state = if unlocked { "Unlocked" } else { "Locked" };
    let lock_hint = if unlocked {
        "Lock drops the data key from memory. Pages that need the key ask for the password again."
    } else {
        "The instance is locked. Unlock it with your password before searching."
    };

    let zones: BTreeSet<&'static str> = chrono_tz::TZ_VARIANTS
        .iter()
        .map(|timezone| timezone.name())
        .collect();

    let body = view! {
        <div class="narrow">
        {page_head("Settings", "", saved_view)}

        <section class="section">
            <div class="section-head">
                <h2>"Locale"</h2>
                <span class="quiet mono">{zone}</span>
            </div>
            <form class="settings-form" method="post" action="/settings">
                <label class="field">
                    <span>"Timezone"</span>
                    <input type="text" name="timezone" value=timezone list="zones"
                        placeholder="Start typing, e.g. Europe/London" maxlength="64"
                        autocomplete="off" required=true/>
                </label>
                <datalist id="zones">
                    <option value="inherit"></option>
                    {zones.into_iter().map(|name| view! {
                        <option value=name></option>
                    }).collect_view()}
                </datalist>
                <p class="form-note">
                    "The full IANA database is available: type part of a city or region and pick from the list. "
                    "\"inherit\" follows the server's TZ environment variable."
                </p>
                <button class="btn" type="submit">"Save"</button>
            </form>
        </section>

        <section class="section">
            <div class="section-head">
                <h2>"Security"</h2>
            </div>
            <dl class="facts">
                <div><dt>"Data key"</dt><dd>{key_state}</dd></div>
                <div><dt>"Uptime"</dt><dd>{uptime}</dd></div>
                <div><dt>"Version"</dt><dd class="mono">{version}</dd></div>
            </dl>
            <p class="form-note">{lock_hint}</p>
            <form method="post" action="/lock">
                <button class="btn" type="submit">
                    <Icon name="lock"/>
                    "Lock now"
                </button>
            </form>
        </section>

        <section class="section">
            <div class="section-head">
                <h2>"Providers"</h2>
                <span class="quiet mono">{format!("{providers_enabled} of {providers_total} enabled")}</span>
            </div>
            <p class="form-note">
                "Choose which live sources run for each search. Disabled providers are skipped and recorded as such."
            </p>
            <a class="btn" href="/settings/providers">"Manage providers"</a>
        </section>
        </div>
    };

    shell(
        "Settings",
        "settings",
        &user,
        ().into_any(),
        body.into_any(),
    )
}

pub struct ProviderRow {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub enabled: bool,
}

pub struct ProvidersData {
    pub user: String,
    pub groups: Vec<(&'static str, Vec<ProviderRow>)>,
    pub saved: bool,
}

pub fn providers(data: ProvidersData) -> String {
    let ProvidersData {
        user,
        groups,
        saved,
    } = data;

    let saved_view: AnyView = if saved {
        view! { <span class="notice inline" role="status">"Saved"</span> }.into_any()
    } else {
        ().into_any()
    };

    let enabled = groups
        .iter()
        .flat_map(|(_, items)| items)
        .filter(|row| row.enabled)
        .count();
    let total: usize = groups.iter().map(|(_, items)| items.len()).sum();
    let meta = format!("{enabled} of {total} enabled");

    let body = view! {
        <nav class="crumbs" aria-label="Breadcrumb">
            <a href="/settings">"Settings"</a>
            <span aria-hidden="true">"/"</span>
            <span>"Providers"</span>
        </nav>
        {page_head("Providers", &meta, saved_view)}

        <p class="form-note">
            "Toggles apply immediately to new searches. Existing results are never rewritten."
        </p>

        {groups.into_iter().map(|(group, rows)| view! {
            <section class="section">
                <div class="section-head"><h2>{group}</h2></div>
                <ul class="provider-list">
                    {rows.into_iter().map(|row| {
                        let status_pill = if row.enabled {
                            view! { <span class="pill on">"Enabled"</span> }.into_any()
                        } else {
                            view! { <span class="pill off">"Disabled"</span> }.into_any()
                        };
                        let next = if row.enabled { "0" } else { "1" };
                        let label = if row.enabled { "Disable" } else { "Enable" };
                        view! {
                            <li class="provider-row">
                                <div class="provider-copy">
                                    <p class="provider-name">
                                        {row.label}
                                        {status_pill}
                                    </p>
                                    <p class="quiet">{row.description}</p>
                                </div>
                                <form method="post" action="/settings/providers">
                                    <input type="hidden" name="provider" value=row.id/>
                                    <input type="hidden" name="enabled" value=next/>
                                    <button class="btn" type="submit">{label}</button>
                                </form>
                            </li>
                        }
                    }).collect_view()}
                </ul>
            </section>
        }).collect_view()}
    };

    shell(
        "Providers",
        "settings",
        &user,
        ().into_any(),
        body.into_any(),
    )
}
