//! The typed search intake: every field for the selected record kind, a
//! required identity association and an optional photo upload.

use std::collections::BTreeMap;

use leptos::prelude::*;

use super::{page_head, record_icon, shell, Icon};
use magpie_core::intake::{Field, FieldKind, RecordKind};

pub struct IntakeData {
    pub user: String,
    pub kind: RecordKind,
    pub values: BTreeMap<String, String>,
    pub identities: Vec<(String, String)>,
    pub selected_identity: Option<String>,
    pub error: String,
    pub max_upload_mb: u64,
}

pub fn page(data: IntakeData) -> String {
    let IntakeData {
        user,
        kind,
        values,
        identities,
        selected_identity,
        error,
        max_upload_mb,
    } = data;

    let active = kind.slug();
    let tabs = RecordKind::ALL
        .into_iter()
        .map(|tab| {
            let class = if tab == kind {
                "type-card active"
            } else {
                "type-card"
            };
            let current = if tab == kind { "page" } else { "false" };
            view! {
                <a href=format!("/search?type={}", tab.slug()) class=class aria-current=current
                    data-nav>
                    <Icon name=record_icon(tab)/>
                    {tab.label()}
                </a>
            }
        })
        .collect_view();

    let past_action = view! {
        <a class="btn" href=format!("/browse/{}", kind.slug())>
            {format!("Past {} searches", kind.label().to_lowercase())}
        </a>
    }
    .into_any();

    let error_view: AnyView = if error.is_empty() {
        ().into_any()
    } else {
        view! { <p class="alert" role="alert">{error}</p> }.into_any()
    };

    let inputs = kind
        .fields()
        .iter()
        .map(|field| field_input(*field, &values))
        .collect_view();

    let selected = selected_identity.clone();
    let assoc_size = (identities.len() + 1).clamp(2, 6).to_string();
    let options = identities
        .into_iter()
        .map(|(id, name)| {
            let is_selected = selected.as_deref() == Some(id.as_str());
            view! {
                <option value=id selected=is_selected>{name}</option>
            }
        })
        .collect_view();

    let new_hint = if selected_identity.is_some() {
        "The search is attached to the selected record."
    } else {
        "A new record is created from the fields in this form, then the search is attached to it."
    };
    let type_hint = format!(
        "Only saved {} records are offered. Switch record type above to associate with another kind.",
        kind.plural().to_lowercase()
    );
    let action_hint = format!(
        "Providers run for every name, contact and domain field you fill in. Photos up to {} MB.",
        max_upload_mb
    );

    let body = view! {
        {page_head(
            &format!("New {} search", kind.label().to_lowercase()),
            kind.description(),
            past_action,
        )}

        <section class="type-picker" aria-labelledby="picker-title" data-no-swap>
            <div class="type-picker-head">
                <h2 id="picker-title">"Record type"</h2>
                <p>"Choose what this search is about."</p>
            </div>
            <nav class="type-grid" aria-label="Record type">{tabs}</nav>
        </section>

        {error_view}

        <form class="intake" method="post" action="/intake" enctype="multipart/form-data">
            <input type="hidden" name="record_type" value=active/>

            <div class="intake-main">
                <div class="field-grid">{inputs}</div>
            </div>

            <aside class="intake-side">
                <section class="assoc" aria-labelledby="assoc-title">
                    <div class="assoc-head">
                        <h2 id="assoc-title">"Save this search under"</h2>
                        <span class="req">"Required"</span>
                    </div>
                    <label class="field">
                        <span>"Identity association"</span>
                        <input type="text" class="assoc-filter" data-filter-select="identity_id"
                            placeholder="Type to filter saved records"
                            aria-label="Filter saved records" autocomplete="off"/>
                        <select name="identity_id" id="identity_id" required=true size=assoc_size>
                            <option value="new" selected=selected_identity.is_none()>
                                "New identity"
                            </option>
                            {options}
                        </select>
                    </label>
                    <p class="assoc-hint">{new_hint}</p>
                    <p class="assoc-hint quiet">{type_hint}</p>
                </section>

                <div class="side-actions">
                    <button class="btn primary wide" type="submit">"Search and save"</button>
                    <p class="form-note">{action_hint}</p>
                </div>
            </aside>
        </form>
    };

    shell(
        &format!("New {} search", kind.label().to_lowercase()),
        &format!("type:{active}"),
        &user,
        ().into_any(),
        body.into_any(),
    )
}

fn field_input(field: Field, values: &BTreeMap<String, String>) -> AnyView {
    let value = values.get(field.key).cloned().unwrap_or_default();
    match field.kind {
        FieldKind::Long => {
            let name = format!("field_{}", field.key);
            view! {
                <label class="field field-wide">
                    <span>{field.label}</span>
                    <textarea name=name rows="3" placeholder=field.hint>{value}</textarea>
                </label>
            }
            .into_any()
        }
        FieldKind::Date => {
            let name = format!("field_{}", field.key);
            view! {
                <label class="field">
                    <span>{field.label}</span>
                    <input type="date" name=name value=value required=field.required/>
                </label>
            }
            .into_any()
        }
        FieldKind::Image => view! {
            <fieldset class="field field-wide photo-field">
                <legend>{field.label}</legend>
                <div class="photo-inputs">
                    <label class="photo-input">
                        <span>"Upload a file"</span>
                        <input type="file" name="photo"
                            accept="image/jpeg,image/png,image/webp,image/gif"/>
                    </label>
                    <label class="photo-input">
                        <span>"Or paste an image URL"</span>
                        <input type="url" name="photo_url" value=value
                            placeholder="https://example.com/photo.jpg" maxlength="1024"/>
                    </label>
                </div>
                <small class="quiet">{field.hint}</small>
            </fieldset>
        }
        .into_any(),
        FieldKind::Text => {
            let name = format!("field_{}", field.key);
            let list = field
                .options
                .map(|_| format!("options-{}", field.key))
                .unwrap_or_default();
            let list_attr = (!list.is_empty()).then(|| list.clone());
            let datalist: AnyView = match field.options {
                Some(options) => view! {
                    <datalist id=list.clone()>
                        {options.iter().map(|option| view! { <option value=*option></option> }).collect_view()}
                    </datalist>
                }
                .into_any(),
                None => ().into_any(),
            };
            view! {
                <label class="field">
                    <span>{field.label}</span>
                    <input type="text" name=name value=value placeholder=field.hint
                        maxlength="512" required=field.required list=list_attr autocomplete="off"/>
                    {datalist}
                </label>
            }
            .into_any()
        }
    }
}
