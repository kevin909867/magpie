//! Per-record-type history: every past search and saved record of one kind.

use leptos::prelude::*;

use super::{empty, page_head, shell, status};
use crate::views::{IdentityView, SearchView};
use magpie_core::intake::RecordKind;

pub struct BrowseData {
    pub user: String,
    pub kind: RecordKind,
    pub searches: Vec<SearchView>,
    pub identities: Vec<IdentityView>,
    pub searches_count: i64,
}

pub fn page(data: BrowseData) -> String {
    let BrowseData {
        user,
        kind,
        searches,
        identities,
        searches_count,
    } = data;

    let meta = format!(
        "{} {}, {} saved {}",
        searches_count,
        if searches_count == 1 {
            "search"
        } else {
            "searches"
        },
        identities.len(),
        if identities.len() == 1 {
            "record"
        } else {
            "records"
        }
    );
    let new_action = view! {
        <a class="btn primary" href=format!("/search?type={}", kind.slug())>
            {format!("New {} search", kind.label().to_lowercase())}
        </a>
    }
    .into_any();

    let search_table: AnyView = if searches.is_empty() {
        empty(&format!(
            "No {} searches yet. Every search you run from the intake is listed here.",
            kind.label().to_lowercase()
        ))
    } else {
        view! {
            <div class="table-wrap">
            <table class="search-table">
                <caption class="sr-only">{format!("{} searches", kind.label())}</caption>
                <thead>
                    <tr>
                        <th scope="col">"Query"</th>
                        <th scope="col">"Identity"</th>
                        <th scope="col">"Status"</th>
                        <th scope="col">"Results"</th>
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
                                <td>
                                    <a href=format!("/searches/{}", row.id)>{row.selector}</a>
                                </td>
                                <td>{identity}</td>
                                <td>{status(&row.status)}</td>
                                <td class="quiet nowrap">{row.results}</td>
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

    let identity_list: AnyView = if identities.is_empty() {
        empty("No saved records of this type.")
    } else {
        view! {
            <ul class="record-list">
                {identities.into_iter().map(|row| view! {
                    <li>
                        <a href=format!("/identities/{}", row.id)>{row.name}</a>
                        <span class="quiet mono">{row.short}</span>
                        <span class="quiet nowrap">{row.when}</span>
                    </li>
                }).collect_view()}
            </ul>
        }
        .into_any()
    };

    let body = view! {
        {page_head(kind.plural(), &meta, new_action)}

        <section class="section">
            <div class="section-head">
                <h2>"Search history"</h2>
            </div>
            {search_table}
        </section>

        <section class="section">
            <div class="section-head">
                <h2>"Saved records"</h2>
                {if kind == RecordKind::Person {
                    ().into_any()
                } else {
                    view! { <a class="link" href="/browse/person">"All identities"</a> }.into_any()
                }}
            </div>
            {identity_list}
        </section>
    };

    shell(
        kind.plural(),
        &format!("type:{}", kind.slug()),
        &user,
        ().into_any(),
        body.into_any(),
    )
}
