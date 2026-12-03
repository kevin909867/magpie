//! Search ledger and individual search results.

use leptos::prelude::*;

use super::{empty, page_head, payload_values, shell, status, Icon};
use crate::views::{FindingView, SearchDetailView, SearchView};

pub struct LedgerData {
    pub user: String,
    pub searches: Vec<SearchView>,
}

pub fn ledger(data: LedgerData) -> String {
    let LedgerData { user, searches } = data;
    let count = searches.len();
    let meta = format!("{count} records");

    let table: AnyView = if searches.is_empty() {
        empty("No searches yet.")
    } else {
        view! {
            <div class="table-wrap">
            <table class="search-table">
                <caption class="sr-only">"Search ledger"</caption>
                <thead>
                    <tr>
                        <th scope="col">"Query"</th>
                        <th scope="col">"Type"</th>
                        <th scope="col">"Identity"</th>
                        <th scope="col">"Status"</th>
                        <th scope="col">"When"</th>
                    </tr>
                </thead>
                <tbody>
                    {searches.into_iter().map(|row| {
                        let identity = match row.identity_id.clone() {
                            Some(id) => view! {
                                <a class="mono" href=format!("/identities/{id}")>{row.identity.clone()}</a>
                            }.into_any(),
                            None => view! { <span class="quiet">"None"</span> }.into_any(),
                        };
                        view! {
                            <tr>
                                <td><a href=format!("/searches/{}", row.id)>{row.selector}</a></td>
                                <td class="quiet">{row.type_label}</td>
                                <td>{identity}</td>
                                <td>{status(&row.status)}</td>
                                <td class="quiet nowrap">{row.when}</td>
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
            </table>
            </div>
        }
        .into_any()
    };

    let body = view! {
        {page_head("Search ledger", &meta, ().into_any())}
        {table}
    };

    shell(
        "Search ledger",
        "searches",
        &user,
        ().into_any(),
        body.into_any(),
    )
}

pub struct DetailData {
    pub user: String,
    pub search: SearchDetailView,
}

pub fn detail(data: DetailData) -> String {
    let DetailData { user, search } = data;
    let SearchDetailView {
        id,
        short,
        raw,
        normalized: _,
        kind,
        status: state,
        status_class: _,
        when,
        result_count: _,
        running,
        identity_id,
        identity_name,
        identity_type,
        record_type,
        payload,
        photo_id,
        photo_url,
        duplicate,
        previous_id,
        previous_label,
        changes,
        providers,
        manual_sources,
        attempts,
        highlights,
        coverage,
        source_count,
        manual_count,
        fact_count,
        skipped_count,
        failed_count,
    } = search;

    let attempt_count = attempts.len();
    let unavailable_count = skipped_count + failed_count;
    let payload_count = payload.len();
    let intake = record_type != "quick"
        && !record_type.is_empty()
        && (!payload.is_empty() || record_type == "image");
    let rerun = raw.clone();
    let action_id = id.clone();
    let actions: AnyView = if intake {
        view! {
            <form method="post" action=format!("/searches/{action_id}/rescan")>
                <button class="btn" type="submit">
                    <Icon name="sync"/>
                    "Rescan"
                </button>
            </form>
        }
        .into_any()
    } else {
        view! {
            <form method="post" action="/investigate">
                <input type="hidden" name="q" value=rerun/>
                <button class="btn" type="submit">
                    <Icon name="sync"/>
                    "Run again"
                </button>
            </form>
        }
        .into_any()
    };

    let title = raw.clone();
    let doc_title = raw.clone();

    let identity_view: AnyView = match identity_id.clone() {
        Some(identity_id) => view! {
            <p class="meta">
                "Saved under "
                <a href=format!("/identities/{identity_id}")>{identity_name.clone()}</a>
                {if identity_type.is_empty() {
                    String::new()
                } else {
                    format!(" / {identity_type}")
                }}
            </p>
        }
        .into_any(),
        None => ().into_any(),
    };

    let duplicate_view: AnyView = if duplicate {
        let rescan_id = id.clone();
        view! {
            <div class="callout callout-warn" role="status">
                <h2>"Already searched"</h2>
                <p>"Nothing new was submitted: this is the same record with the same information. "
                    "The existing search has been opened instead of creating a duplicate."</p>
                <form method="post" action=format!("/searches/{rescan_id}/rescan")>
                    <button class="btn primary" type="submit">"Rescan for new information"</button>
                </form>
            </div>
        }
        .into_any()
    } else {
        ().into_any()
    };

    let new_info_view: AnyView = match previous_id.clone() {
        Some(previous_id) => {
            let summary = if changes.is_empty() {
                "A fresh scan was requested for the same record.".to_string()
            } else {
                format!(
                    "New information compared with the previous scan: {}.",
                    changes
                        .iter()
                        .map(|change| change.label.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            let rows = changes
                .into_iter()
                .map(|change| {
                    view! {
                        <tr>
                            <th scope="row">{change.label}</th>
                            <td class="quiet">{change.previous}</td>
                            <td>{change.current}</td>
                        </tr>
                    }
                })
                .collect_view();
            view! {
                <div class="callout callout-info" role="status">
                    <h2>"Compared with an earlier scan"</h2>
                    <p>{summary}</p>
                    <div class="table-wrap">
                        <table class="changes-table">
                            <caption class="sr-only">"Changed fields"</caption>
                            <thead>
                                <tr>
                                    <th scope="col">"Field"</th>
                                    <th scope="col">"Before"</th>
                                    <th scope="col">"Now"</th>
                                </tr>
                            </thead>
                            <tbody>{rows}</tbody>
                        </table>
                    </div>
                    <p>
                        <a href=format!("/searches/{previous_id}")>
                            {if previous_label.is_empty() {
                                "Open previous search".to_string()
                            } else {
                                previous_label.clone()
                            }}
                        </a>
                    </p>
                </div>
            }
            .into_any()
        }
        None => ().into_any(),
    };

    let payload_view: AnyView = if payload.is_empty() {
        ().into_any()
    } else {
        view! {
            <details class="disclosure submitted-record">
                <summary>{format!("Submitted record ({payload_count} fields)")}</summary>
                <dl class="profile-grid">
                    {payload.into_iter().map(|field| view! {
                        <div>
                            <dt>{field.label}</dt>
                            <dd>{payload_values(field.values)}</dd>
                        </div>
                    }).collect_view()}
                </dl>
            </details>
        }
        .into_any()
    };

    let photo_view: AnyView = match photo_id {
        Some(photo_id) => {
            let src = format!("/photos/{photo_id}");
            view! {
                <figure class="detail-photo">
                    <a href=src.clone() target="_blank" rel="noopener noreferrer">
                        <img src=src.clone() alt="Photo submitted with this search" loading="lazy"/>
                    </a>
                </figure>
            }
            .into_any()
        }
        None if !photo_url.is_empty() => {
            let src = photo_url;
            view! {
                <figure class="detail-photo">
                    <a href=src.clone() target="_blank" rel="noopener noreferrer">
                        <img src=src.clone() alt="Image URL submitted with this search"
                            loading="lazy" referrerpolicy="no-referrer"/>
                    </a>
                </figure>
            }
            .into_any()
        }
        None => ().into_any(),
    };

    let header = view! {
        <header class="page-head">
            <div class="grow">
                <h1 class="query">{title}</h1>
                <p class="meta">
                    <span>{kind}</span>
                    <span class="sep" aria-hidden="true">"/"</span>
                    {status(&state)}
                    <span class="sep" aria-hidden="true">"/"</span>
                    <span>{format!("{fact_count} evidence facts")}</span>
                    {if manual_count > 0 {
                        view! {
                            <span class="sep" aria-hidden="true">"/"</span>
                            <span>{format!("{manual_count} source pages")}</span>
                        }
                        .into_any()
                    } else {
                        ().into_any()
                    }}
                    <span class="sep" aria-hidden="true">"/"</span>
                    <span>{when}</span>
                    <span class="sep" aria-hidden="true">"/"</span>
                    <span class="mono">{short.clone()}</span>
                </p>
                {identity_view}
            </div>
            {actions}
        </header>
    };

    let stats_view: AnyView = if running {
        ().into_any()
    } else {
        view! {
            <dl class="result-stats" aria-label="Search summary">
                <div>
                    <dt>"Sources with evidence"</dt>
                    <dd>{source_count}</dd>
                </div>
                <div>
                    <dt>"Unique facts"</dt>
                    <dd>{fact_count}</dd>
                </div>
                <div>
                    <dt>"Source attempts"</dt>
                    <dd>{attempt_count}</dd>
                </div>
                <div>
                    <dt>"Skipped or failed"</dt>
                    <dd>{unavailable_count}</dd>
                </div>
            </dl>
        }
        .into_any()
    };

    let highlights_view: AnyView = if running {
        ().into_any()
    } else if highlights.is_empty() {
        view! {
            <section class="highlights-section" aria-labelledby="highlights-heading">
                <div class="section-head">
                    <div>
                        <h2 id="highlights-heading">"Highlights"</h2>
                        <p class="section-note">"The most useful facts from the sources that returned evidence."</p>
                    </div>
                </div>
                {empty("No automatic evidence highlights were returned. Full source detail is below.")}
            </section>
        }
        .into_any()
    } else {
        let count = highlights.len();
        view! {
            <section class="highlights-section" aria-labelledby="highlights-heading">
                <div class="section-head">
                    <div>
                        <h2 id="highlights-heading">"Highlights"</h2>
                        <p class="section-note">"The most useful facts from the sources that returned evidence."</p>
                    </div>
                    <span class="quiet">{format!("{count} key facts")}</span>
                </div>
                <div class="highlight-grid">
                    {highlights.into_iter().map(|fact| {
                        let image: AnyView = if fact.image.is_empty() {
                            ().into_any()
                        } else {
                            view! {
                                <a class="highlight-image" href=fact.image.clone() target="_blank"
                                    rel="noopener noreferrer">
                                    <img src=fact.image.clone() alt=format!("{} evidence", fact.title)
                                        loading="lazy" decoding="async" referrerpolicy="no-referrer"/>
                                </a>
                            }
                            .into_any()
                        };
                        let detail: AnyView = if fact.detail.is_empty() {
                            ().into_any()
                        } else {
                            view! { <p class="highlight-detail">{fact.detail}</p> }.into_any()
                        };
                        let source: AnyView = if fact.url.is_empty() {
                            ().into_any()
                        } else {
                            view! {
                                <a class="highlight-source" href=fact.url target="_blank"
                                    rel="noopener noreferrer"
                                    aria-label=format!("Open source for {}", fact.title)>
                                    <Icon name="external"/>
                                    "Open"
                                </a>
                            }
                            .into_any()
                        };
                        let also: AnyView = if fact.also_from.is_empty() {
                            ().into_any()
                        } else {
                            view! {
                                <p class="highlight-also">
                                    {format!("Also seen in {}", fact.also_from.join(", "))}
                                </p>
                            }
                            .into_any()
                        };
                        let shared = if fact.sources > 1 {
                            format!("{} sources", fact.sources)
                        } else {
                            String::new()
                        };
                        view! {
                            <article class=format!("highlight {}", fact.category)>
                                <div class="highlight-head">
                                    <span class=format!("evidence-tag {}", fact.category)>
                                        {fact.category_label}
                                    </span>
                                    <span class="confidence">{fact.confidence}</span>
                                </div>
                                {image}
                                <p class="highlight-label">{fact.title}</p>
                                <p class="highlight-value">{fact.value}</p>
                                {detail}
                                <div class="highlight-foot">
                                    <span class="provider-chip">{fact.provider}</span>
                                    {if shared.is_empty() {
                                        ().into_any()
                                    } else {
                                        view! { <span class="quiet">{shared}</span> }.into_any()
                                    }}
                                    {source}
                                </div>
                                {also}
                            </article>
                        }
                    }).collect_view()}
                </div>
            </section>
        }
        .into_any()
    };

    let coverage_view: AnyView = if coverage.is_empty() || running {
        ().into_any()
    } else {
        view! {
            <div class="coverage-block">
                <p class="coverage-label">"Evidence coverage"</p>
                <div class="coverage-strip" aria-label="Evidence categories">
                    {coverage.into_iter().map(|category| view! {
                        <span class=format!("coverage-chip {}", category.class)>
                            <span class="coverage-name">{category.label}</span>
                            <strong>{category.count}</strong>
                        </span>
                    }).collect_view()}
                </div>
            </div>
        }
        .into_any()
    };

    let results: AnyView = if running {
        let live_id = id.clone();
        let live_state = state.clone();
        view! {
            <div class="running" data-live-search=live_id data-status=live_state>
                <div class="running-head">
                    <span class="spinner" aria-hidden="true"></span>
                    <div>
                        <p>"Searching public sources"</p>
                        <p class="quiet" data-live-note>
                            "Results appear here automatically. This page no longer reloads itself."
                        </p>
                    </div>
                </div>
                <progress aria-label="Search in progress"></progress>
            </div>
        }
        .into_any()
    } else if providers.is_empty() {
        empty("No results.")
    } else {
        view! {
            <section class="detail-section" aria-labelledby="source-detail-heading">
                <div class="section-head">
                    <div>
                        <h2 id="source-detail-heading">"Full source detail"</h2>
                        <p class="section-note">
                            "Every finding, grouped by the source that returned it and ordered by relevance."
                        </p>
                    </div>
                    <span class="quiet">
                        {format!("{source_count} sources / {fact_count} evidence facts")}
                    </span>
                </div>
                <div class="provider-list">
                    {providers.into_iter().enumerate().map(|(index, group)| {
                        let count = group.findings.len();
                        let top = group
                            .findings
                            .first()
                            .map(|fact| format!("{}: {}", fact.title, fact.value))
                            .unwrap_or_default();
                        let open = index < 4;
                        view! {
                            <details class="provider-panel" open=open>
                                <summary>
                                    <span class="provider-title">{group.provider}</span>
                                    <span class="provider-count">{count}</span>
                                    <span class="provider-top">{top}</span>
                                </summary>
                                <ul class="findings detail-findings">
                                    {group.findings.into_iter().map(|finding| {
                                        let FindingView {
                                            title,
                                            value,
                                            detail,
                                            url,
                                            image,
                                            category,
                                            category_label,
                                            confidence_label,
                                            ..
                                        } = finding;
                                        let source: AnyView = if url.is_empty() {
                                            ().into_any()
                                        } else {
                                            view! {
                                                <a class="source" href=url target="_blank"
                                                    rel="noopener noreferrer"
                                                    aria-label=format!("Open source for {title}")>
                                                    <Icon name="external"/>
                                                </a>
                                            }
                                            .into_any()
                                        };
                                        let detail_view: AnyView = if detail.is_empty() {
                                            ().into_any()
                                        } else {
                                            view! { <p class="f-detail">{detail}</p> }.into_any()
                                        };
                                        let is_photo = !image.is_empty();
                                        let media: AnyView = if !is_photo {
                                            ().into_any()
                                        } else {
                                            view! {
                                                <a class="f-photo" href=image.clone() target="_blank"
                                                    rel="noopener noreferrer">
                                                    <img src=image.clone() alt=format!("{title} image")
                                                        loading="lazy" decoding="async"
                                                        referrerpolicy="no-referrer"/>
                                                </a>
                                            }
                                            .into_any()
                                        };
                                        let value_view: AnyView = if !is_photo {
                                            view! { <p class="f-value">{value}</p> }.into_any()
                                        } else {
                                            ().into_any()
                                        };
                                        view! {
                                            <li>
                                                {media}
                                                <div class="f-main">
                                                    <p class="f-label">{title}</p>
                                                    {value_view}
                                                    {detail_view}
                                                    <div class="f-meta">
                                                        <span class=format!("evidence-tag {}", category)>
                                                            {category_label}
                                                        </span>
                                                        <span class="quiet">{confidence_label}</span>
                                                    </div>
                                                </div>
                                                {source}
                                            </li>
                                        }
                                    }).collect_view()}
                                </ul>
                            </details>
                        }
                    }).collect_view()}
                </div>
            </section>
        }
        .into_any()
    };

    let manual_view: AnyView = if manual_sources.is_empty() || running {
        ().into_any()
    } else {
        view! {
            <details class="disclosure source-directory">
                <summary>{format!("Additional source pages ({manual_count})")}</summary>
                <p class="section-note">
                    "Catalogue links for sources that need a browser session, paid access or an interactive tool. They are kept separate from automatic evidence."
                </p>
                <ul class="source-directory-list">
                    {manual_sources.into_iter().map(|group| {
                        let provider = group.provider;
                        match group.findings.into_iter().next() {
                            Some(FindingView { url, detail, .. }) => {
                                let link: AnyView = if url.is_empty() {
                                    view! { <span>{provider.clone()}</span> }.into_any()
                                } else {
                                    view! {
                                        <a href=url target="_blank" rel="noopener noreferrer">
                                            {provider.clone()}
                                        </a>
                                    }
                                    .into_any()
                                };
                                view! {
                                    <li>
                                        {link}
                                        <span class="source-directory-note">{detail}</span>
                                    </li>
                                }
                                .into_any()
                            }
                            None => ().into_any(),
                        }
                    }).collect_view()}
                </ul>
            </details>
        }
        .into_any()
    };

    let attempts_view: AnyView = if attempts.is_empty() {
        ().into_any()
    } else {
        let count = attempts.len();
        view! {
            <details class="disclosure">
                <summary>{format!("Provider attempts ({count})")}</summary>
                <div class="table-wrap">
                <table class="attempts-table">
                    <caption class="sr-only">"Provider attempts"</caption>
                    <thead>
                        <tr>
                            <th scope="col">"Provider"</th>
                            <th scope="col">"Status"</th>
                            <th scope="col">"Time"</th>
                            <th scope="col">"Detail"</th>
                        </tr>
                    </thead>
                    <tbody>
                        {attempts.into_iter().map(|attempt| {
                            let detail = attempt.error;
                            view! {
                                <tr>
                                    <td class="mono">{attempt.provider}</td>
                                    <td>{status(&attempt.status)}</td>
                                    <td class="quiet nowrap">{attempt.latency}</td>
                                    <td class="quiet">{detail}</td>
                                </tr>
                            }
                        }).collect_view()}
                    </tbody>
                </table>
                </div>
            </details>
        }
        .into_any()
    };

    let body = view! {
        <nav class="crumbs" aria-label="Breadcrumb">
            <a href="/searches">"Ledger"</a>
            <span aria-hidden="true">"/"</span>
            <span class="mono">{short}</span>
        </nav>
        {header}
        {duplicate_view}
        {new_info_view}
        {photo_view}
        {stats_view}
        {highlights_view}
        {coverage_view}
        {payload_view}
        {results}
        {manual_view}
        {attempts_view}
    };

    shell(
        &doc_title,
        "searches",
        &user,
        ().into_any(),
        body.into_any(),
    )
}
