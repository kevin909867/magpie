//! Login, first-time setup, unlock and error pages.

use leptos::prelude::*;

use super::{auth_shell, Icon};

pub struct LoginData {
    pub error: String,
    pub notice: String,
    pub next: String,
    pub setup_required: bool,
}

pub fn login(data: LoginData) -> String {
    let LoginData {
        error,
        notice,
        next,
        setup_required,
    } = data;

    let error_view: AnyView = if error.is_empty() {
        ().into_any()
    } else {
        view! { <div class="alert" role="alert">{error}</div> }.into_any()
    };
    let notice_view: AnyView = if notice.is_empty() {
        ().into_any()
    } else {
        view! { <p class="notice" role="status">{notice}</p> }.into_any()
    };

    let form: AnyView = if setup_required {
        view! {
            <p class="meta">"No account on this instance."</p>
            <a class="btn primary wide" href="/setup">"Run setup"</a>
        }
        .into_any()
    } else {
        view! {
            <form method="post" action="/login">
                <input type="hidden" name="next" value=next/>
                <label class="field">
                    <span>"Username"</span>
                    <input type="text" name="username" autocomplete="username"
                        maxlength="64" required=true autofocus=true/>
                </label>
                <label class="field">
                    <span>"Password"</span>
                    <input type="password" name="password" autocomplete="current-password"
                        maxlength="1024" required=true/>
                </label>
                <button class="btn primary wide" type="submit">"Sign in"</button>
            </form>
        }
        .into_any()
    };

    auth_shell(
        "Sign in",
        view! {
            <h1>"Sign in"</h1>
            {error_view}
            {notice_view}
            {form}
        }
        .into_any(),
    )
}

pub struct SetupData {
    pub error: String,
}

pub fn setup(data: SetupData) -> String {
    let error_view: AnyView = if data.error.is_empty() {
        ().into_any()
    } else {
        view! { <div class="alert" role="alert">{data.error}</div> }.into_any()
    };

    auth_shell(
        "Setup",
        view! {
            <h1>"Setup"</h1>
            {error_view}
            <form method="post" action="/setup">
                <label class="field">
                    <span>"Setup token"</span>
                    <input type="text" name="token" autocomplete="off" maxlength="128" required=true/>
                </label>
                <label class="field">
                    <span>"Username"</span>
                    <input type="text" name="username" autocomplete="username" maxlength="64" required=true/>
                </label>
                <label class="field">
                    <span>"Password: 12+ characters"</span>
                    <input type="password" name="password" autocomplete="new-password"
                        minlength="12" maxlength="1024" required=true/>
                </label>
                <label class="field">
                    <span>"Confirm password"</span>
                    <input type="password" name="confirm" autocomplete="new-password"
                        minlength="12" maxlength="1024" required=true/>
                </label>
                <button class="btn primary wide" type="submit">"Create account"</button>
            </form>
            <p class="meta foot">"Recovery key is printed once in the server log."</p>
        }
        .into_any(),
    )
}

pub struct UnlockData {
    pub error: String,
}

pub fn unlock(data: UnlockData) -> String {
    let error_view: AnyView = if data.error.is_empty() {
        ().into_any()
    } else {
        view! { <div class="alert" role="alert">{data.error}</div> }.into_any()
    };

    auth_shell(
        "Unlock",
        view! {
            <h1>"Unlock"</h1>
            {error_view}
            <form method="post" action="/unlock">
                <label class="field">
                    <span>"Password or recovery key"</span>
                    <input type="password" name="secret" autocomplete="current-password"
                        maxlength="256" required=true autofocus=true/>
                </label>
                <label class="check">
                    <input type="checkbox" name="recovery" value="1"/>
                    <span>"Recovery key"</span>
                </label>
                <button class="btn primary wide" type="submit">
                    <Icon name="lock"/>
                    "Unlock"
                </button>
            </form>
        }
        .into_any(),
    )
}

pub fn error(status: u16, title: &str, message: &str) -> String {
    let title_text = title.to_string();
    let message = message.to_string();
    let status_text = status.to_string();

    auth_shell(
        title,
        view! {
            <h1>{title_text}</h1>
            <p class="status-code">{status_text}</p>
            <p>{message}</p>
            <a class="btn wide" href="/">"Back to home"</a>
        }
        .into_any(),
    )
}
