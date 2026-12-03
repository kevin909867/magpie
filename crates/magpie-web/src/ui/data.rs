//! Cases.

use leptos::prelude::*;

use super::{empty, page_head, shell, status};
use crate::views::CaseView;

pub struct CasesData {
    pub user: String,
    pub cases: Vec<CaseView>,
}

pub fn cases(data: CasesData) -> String {
    let CasesData { user, cases } = data;
    let count = cases.len();
    let meta = format!("{count} records");

    let table: AnyView = if cases.is_empty() {
        empty("No cases.")
    } else {
        view! {
            <div class="table-wrap">
            <table class="case-table">
                <caption class="sr-only">"Cases"</caption>
                <thead>
                    <tr>
                        <th scope="col">"ID"</th>
                        <th scope="col">"Title"</th>
                        <th scope="col">"Status"</th>
                        <th scope="col">"Updated"</th>
                    </tr>
                </thead>
                <tbody>
                    {cases.into_iter().map(|row| view! {
                        <tr>
                            <td class="mono quiet">{row.short}</td>
                            <td>{row.title}</td>
                            <td>{status(&row.status)}</td>
                            <td class="quiet nowrap">{row.when}</td>
                        </tr>
                    }).collect_view()}
                </tbody>
            </table>
            </div>
        }
        .into_any()
    };

    let body = view! {
        {page_head("Cases", &meta, ().into_any())}

        <form class="toolbar" method="post" action="/cases">
            <input class="grow" type="text" name="title" placeholder="Case title"
                aria-label="Case title" maxlength="200" required=true/>
            <button class="btn" type="submit">"Create"</button>
        </form>

        {table}
    };

    shell("Cases", "cases", &user, ().into_any(), body.into_any())
}
