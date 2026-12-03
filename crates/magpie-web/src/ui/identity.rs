//! One identity / record, with its identifiers, profile, photos and searches.

use leptos::prelude::*;

use super::{empty, page_head, payload_values, shell, status, Icon};
use crate::views::IdentityDetailView;

pub struct IdentityData {
    pub user: String,
    pub identity: IdentityDetailView,
}

pub fn page(data: IdentityData) -> String {
    let IdentityData { user, identity } = data;

    let new_action = view! {
        <div class="head-actions">
            {if identity.map_url.is_empty() {
                ().into_any()
            } else {
                view! {
                    <a class="btn" href=identity.map_url.clone() target="_blank"
                        rel="noopener noreferrer">
                        <Icon name="location"/>
                        "Open map"
                    </a>
                }.into_any()
            }}
            <a class="btn primary" href=format!(
                "/search?type={}&identity={}",
                identity.record_type,
                identity.id
            )>"New search"</a>
        </div>
    }
    .into_any();

    let photos: AnyView = if identity.photos.is_empty() && identity.photo_url.is_empty() {
        ().into_any()
    } else {
        view! {
            <section class="section">
                <div class="section-head"><h2>"Photos"</h2></div>
                <ul class="photo-grid">
                    {if identity.photo_url.is_empty() {
                        ().into_any()
                    } else {
                        let src = identity.photo_url.clone();
                        view! {
                            <li>
                                <a href=src.clone() target="_blank" rel="noopener noreferrer">
                                    <img src=src.clone() alt="Photo from the linked image URL"
                                        loading="lazy" referrerpolicy="no-referrer"/>
                                </a>
                                <p class="quiet">"Image URL"</p>
                            </li>
                        }.into_any()
                    }}
                    {identity.photos.into_iter().map(|photo| {
                        let src = format!("/photos/{}", photo.id);
                        view! {
                            <li>
                                <a href=src.clone() target="_blank" rel="noopener noreferrer">
                                    <img src=src.clone() alt=if photo.caption.is_empty() {
                                        "Identity photo".to_string()
                                    } else {
                                        photo.caption.clone()
                                    } loading="lazy"/>
                                </a>
                                <p class="quiet">{photo.when}</p>
                            </li>
                        }
                    }).collect_view()}
                </ul>
            </section>
        }
        .into_any()
    };

    let identifiers: AnyView = if identity.identifiers.is_empty() {
        empty("No identifiers stored.")
    } else {
        view! {
            <div class="table-wrap">
            <table class="identity-table">
                <caption class="sr-only">"Identifiers"</caption>
                <thead>
                    <tr>
                        <th scope="col">"Kind"</th>
                        <th scope="col">"Value"</th>
                        <th scope="col">"Status"</th>
                        <th scope="col">"Origin"</th>
                    </tr>
                </thead>
                <tbody>
                    {identity.identifiers.into_iter().map(|row| view! {
                        <tr>
                            <td class="quiet">{row.kind}</td>
                            <td>{row.value}</td>
                            <td>{status(&row.status)}</td>
                            <td class="quiet">{row.origin}</td>
                        </tr>
                    }).collect_view()}
                </tbody>
            </table>
            </div>
        }
        .into_any()
    };

    let profile: AnyView = if identity.profile.is_empty() {
        empty("No further profile fields stored.")
    } else {
        view! {
            <dl class="profile-grid">
                {identity.profile.into_iter().map(|field| view! {
                    <div>
                        <dt>{field.label}</dt>
                        <dd>{payload_values(field.values)}</dd>
                    </div>
                }).collect_view()}
            </dl>
        }
        .into_any()
    };

    let searches: AnyView = if identity.searches.is_empty() {
        empty("No searches linked to this record.")
    } else {
        view! {
            <div class="table-wrap">
            <table class="search-table">
                <caption class="sr-only">"Linked searches"</caption>
                <thead>
                    <tr>
                        <th scope="col">"Query"</th>
                        <th scope="col">"Status"</th>
                        <th scope="col">"Results"</th>
                        <th scope="col">"When"</th>
                    </tr>
                </thead>
                <tbody>
                    {identity.searches.into_iter().map(|row| view! {
                        <tr>
                            <td><a href=format!("/searches/{}", row.id)>{row.selector}</a></td>
                            <td>{status(&row.status)}</td>
                            <td class="quiet nowrap">{row.results}</td>
                            <td class="quiet nowrap">{row.when}</td>
                        </tr>
                    }).collect_view()}
                </tbody>
            </table>
            </div>
        }
        .into_any()
    };

    let links: AnyView = if identity.links.is_empty() {
        empty("No linked records. A street address on a new search creates a Place record here automatically.")
    } else {
        view! {
            <ul class="record-list linked">
                {identity.links.into_iter().map(|link| {
                    let summary = if link.summary.is_empty() {
                        String::new()
                    } else {
                        format!(" / {}", link.summary)
                    };
                    view! {
                        <li>
                            <span class="link-relation">{link.relation}</span>
                            <a href=format!("/identities/{}", link.id)>{link.name}</a>
                            <span class="quiet">{format!("{}{summary}", link.type_label)}</span>
                            <a class="quiet mono link-open" href=format!("/identities/{}", link.id)>
                                "Open"
                            </a>
                        </li>
                    }
                }).collect_view()}
            </ul>
        }
        .into_any()
    };

    let name = identity.name.clone();
    let short = identity.short.clone();
    let type_label = identity.type_label.clone();
    let meta = format!(
        "{} / {} / updated {}",
        type_label, identity.record_type, identity.updated
    );

    let body = view! {
        <nav class="crumbs" aria-label="Breadcrumb">
            <a href="/browse/person">"Identities"</a>
            <span aria-hidden="true">"/"</span>
            <span class="mono">{short}</span>
        </nav>

        {page_head(&name, &meta, new_action)}

        <dl class="facts">
            <div><dt>"Record type"</dt><dd>{type_label.clone()}</dd></div>
            <div><dt>"Status"</dt><dd>{status(&identity.status)}</dd></div>
            <div><dt>"Created"</dt><dd>{identity.created}</dd></div>
            <div><dt>"ID"</dt><dd class="mono">{identity.id}</dd></div>
        </dl>

        {photos}

        <section class="section">
            <div class="section-head"><h2>"Identifiers"</h2></div>
            {identifiers}
        </section>

        <section class="section">
            <div class="section-head"><h2>"Profile"</h2></div>
            {profile}
        </section>

        <section class="section">
            <div class="section-head"><h2>"Linked records"</h2></div>
            {links}
        </section>

        <section class="section">
            <div class="section-head"><h2>"Searches"</h2></div>
            {searches}
        </section>
    };

    shell(
        &format!("{name} / {type_label}"),
        &format!("type:{}", identity.record_type),
        &user,
        ().into_any(),
        body.into_any(),
    )
}
