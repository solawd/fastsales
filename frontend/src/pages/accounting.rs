use leptos::*;
use leptos_router::{A, use_location};
use shared::models::{
    Account, AccountingSummary, BalanceSheet, FiscalPeriod, JournalEntry, PostPendingResult,
    ProfitAndLoss, ReconciliationReport, TrialBalance,
};

use crate::utils::CURRENCY;

#[cfg(target_arch = "wasm32")]
use gloo_net::http::Request;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[cfg(target_arch = "wasm32")]
fn auth_token() -> String {
    window()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|storage| storage.get_item("jwt_token").ok().flatten())
        .unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
async fn api_get<T: serde::de::DeserializeOwned>(url: &str) -> Result<T, String> {
    let token = auth_token();
    let response = Request::get(url)
        .header("Authorization", &format!("Bearer {}", token))
        .send()
        .await
        .map_err(|_| "Network error".to_string())?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if (200..300).contains(&status) {
        serde_json::from_str::<T>(&text).map_err(|_| "Unexpected response format".to_string())
    } else if status == 401 {
        Err("Session expired. Please sign in again.".to_string())
    } else if status == 403 {
        Err("You do not have access to the accounting books.".to_string())
    } else if text.trim().is_empty() {
        Err(format!("Request failed (HTTP {status})"))
    } else {
        Err(format!("Request failed (HTTP {status}): {text}"))
    }
}

#[cfg(target_arch = "wasm32")]
async fn api_send(
    method: &str,
    url: &str,
    body: Option<serde_json::Value>,
) -> Result<String, String> {
    let token = auth_token();
    let request = match method {
        "POST" => Request::post(url),
        "PUT" => Request::put(url),
        _ => Request::get(url),
    }
    .header("Authorization", &format!("Bearer {}", token));
    let request = match body {
        Some(value) => request
            .header("Content-Type", "application/json")
            .body(value.to_string())
            .map_err(|_| "Could not encode the request".to_string())?,
        None => request
            .build()
            .map_err(|_| "Could not build the request".to_string())?,
    };
    let response = request
        .send()
        .await
        .map_err(|_| "Network error".to_string())?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if (200..300).contains(&status) {
        Ok(text)
    } else if status == 401 {
        Err("Session expired. Please sign in again.".to_string())
    } else if status == 403 {
        Err("Only an admin can change the ledger settings.".to_string())
    } else if text.trim().is_empty() {
        Err(format!("Request failed (HTTP {status})"))
    } else {
        Err(format!("Request failed (HTTP {status}): {text}"))
    }
}

fn money(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let absolute = cents.abs();
    let units = absolute / 100;
    let fraction = absolute % 100;
    format!("{sign}{CURRENCY} {units}.{fraction:02}")
}

fn today() -> String {
    chrono::Utc::now().date_naive().to_string()
}

#[derive(Clone, Copy)]
struct ObRow {
    id: usize,
    account_code: RwSignal<String>,
    amount: RwSignal<String>,
    side: RwSignal<String>,
}

/// Seeds the form with the Inventory gap the ledger is still missing, plus a cash row.
fn suggest_opening_rows(slots: &[ObRow], report: &ReconciliationReport) {
    // The difference is ledger minus subledger, so the amount still missing from the
    // books is its negation.
    let inventory_gap = report
        .rows
        .iter()
        .find(|row| row.account_code == "1200")
        .map(|row| -row.difference_cents)
        .unwrap_or(0);
    if let Some(slot) = slots.first() {
        slot.account_code.set("1200".to_string());
        slot.side.set("debit".to_string());
        slot.amount
            .set(if inventory_gap > 0 { cedis(inventory_gap) } else { String::new() });
    }
    if let Some(slot) = slots.get(1) {
        slot.account_code.set("1000".to_string());
        slot.side.set("debit".to_string());
        slot.amount.set(String::new());
    }
}

/// Renders cents as an editable decimal amount.
fn cedis(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents.abs() % 100)
}

fn parse_cedis(value: &str) -> i64 {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return 0;
    }
    trimmed
        .parse::<f64>()
        .map(|amount| (amount * 100.0).round() as i64)
        .unwrap_or(0)
}

#[component]
pub fn AccountingPage() -> impl IntoView {
    let location = use_location();
    let active_tab = create_memo(move |_| {
        let path = location.pathname.get();
        match path.trim_start_matches("/accounting").trim_start_matches('/') {
            "journal" => "journal",
            "trial-balance" => "trial-balance",
            "profit-and-loss" => "profit-and-loss",
            "balance-sheet" => "balance-sheet",
            "periods" => "periods",
            "accounts" => "accounts",
            _ => "overview",
        }
        .to_string()
    });

    let (summary, set_summary) = create_signal(Option::<AccountingSummary>::None);
    let (trial, set_trial) = create_signal(Option::<TrialBalance>::None);
    let (pnl, set_pnl) = create_signal(Option::<ProfitAndLoss>::None);
    let (sheet, set_sheet) = create_signal(Option::<BalanceSheet>::None);
    let (journal, set_journal) = create_signal(Vec::<JournalEntry>::new());
    let (periods, set_periods) = create_signal(Vec::<FiscalPeriod>::new());
    let (accounts, set_accounts) = create_signal(Vec::<Account>::new());
    let (reconciliation, set_reconciliation) = create_signal(Option::<ReconciliationReport>::None);
    let (error, set_error) = create_signal(Option::<String>::None);
    let (loading, set_loading) = create_signal(false);

    let (start_date, set_start_date) = create_signal(String::new());
    let (end_date, set_end_date) = create_signal(String::new());

    let role = use_context::<ReadSignal<String>>()
        .unwrap_or_else(|| create_signal(String::new()).0);
    let is_admin = move || role.get() == "admin";
    let (posting_busy, set_posting_busy) = create_signal(false);
    let (notice, set_notice) = create_signal(Option::<String>::None);
    let (go_live_input, set_go_live_input) = create_signal(String::new());
    let (opening_entry, set_opening_entry) = create_signal(Option::<JournalEntry>::None);
    // Row signals are created once during setup; later updates only change their values,
    // because creating signals inside a spawned task has no reactive owner.
    let ob_slots = store_value(
        (0..8)
            .map(|id| ObRow {
                id,
                account_code: create_rw_signal(String::new()),
                amount: create_rw_signal(String::new()),
                side: create_rw_signal("debit".to_string()),
            })
            .collect::<Vec<_>>(),
    );
    let (ob_row_count, set_ob_row_count) = create_signal(2usize);
    let (ob_prefilled, set_ob_prefilled) = create_signal(false);

    let reload = move || {
        let tab = active_tab.get();
        let start = start_date.get();
        let end = end_date.get();
        let range = if start.is_empty() || end.is_empty() {
            String::new()
        } else {
            format!("?start_date={start}&end_date={end}")
        };
        set_loading.set(true);
        set_error.set(None);
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            match tab.as_str() {
                "journal" => {
                    let url = if range.is_empty() {
                        "/api/accounting/journal?limit=50".to_string()
                    } else {
                        format!("/api/accounting/journal{range}&limit=50")
                    };
                    match api_get::<Vec<JournalEntry>>(&url).await {
                        Ok(data) => set_journal.set(data),
                        Err(err) => set_error.set(Some(err)),
                    }
                }
                "trial-balance" => {
                    match api_get::<TrialBalance>(&format!("/api/accounting/trial-balance{range}"))
                        .await
                    {
                        Ok(data) => set_trial.set(Some(data)),
                        Err(err) => set_error.set(Some(err)),
                    }
                }
                "profit-and-loss" => {
                    match api_get::<ProfitAndLoss>(&format!("/api/accounting/profit-and-loss{range}"))
                        .await
                    {
                        Ok(data) => set_pnl.set(Some(data)),
                        Err(err) => set_error.set(Some(err)),
                    }
                }
                "balance-sheet" => {
                    match api_get::<BalanceSheet>("/api/accounting/balance-sheet").await {
                        Ok(data) => set_sheet.set(Some(data)),
                        Err(err) => set_error.set(Some(err)),
                    }
                }
                "periods" => match api_get::<Vec<FiscalPeriod>>("/api/accounting/periods").await {
                    Ok(data) => set_periods.set(data),
                    Err(err) => set_error.set(Some(err)),
                },
                "accounts" => match api_get::<Vec<Account>>("/api/accounting/accounts").await {
                    Ok(data) => set_accounts.set(data),
                    Err(err) => set_error.set(Some(err)),
                },
                _ => {
                    if let Ok(data) = api_get::<AccountingSummary>("/api/accounting/summary").await {
                        set_go_live_input.set(
                            data.go_live_date
                                .map(|date| date.to_string())
                                .unwrap_or_default(),
                        );
                        set_summary.set(Some(data));
                    }
                    match api_get::<ReconciliationReport>("/api/accounting/reconciliation").await {
                        Ok(report) => {
                            if !ob_prefilled.get_untracked() {
                                ob_slots.with_value(|slots| suggest_opening_rows(slots, &report));
                                set_ob_prefilled.set(true);
                            }
                            set_reconciliation.set(Some(report));
                        }
                        Err(err) => set_error.set(Some(err)),
                    }
                    if accounts.get_untracked().is_empty() {
                        if let Ok(data) = api_get::<Vec<Account>>("/api/accounting/accounts").await {
                            set_accounts.set(data);
                        }
                    }
                    match api_get::<Vec<JournalEntry>>(
                        "/api/accounting/journal?source_type=opening_balance&limit=1",
                    )
                    .await
                    {
                        Ok(entries) => set_opening_entry.set(entries.into_iter().next()),
                        Err(_) => set_opening_entry.set(None),
                    }
                }
            }
            set_loading.set(false);
        });
    };

    create_effect(move |_| {
        active_tab.get();
        set_notice.set(None);
        reload();
    });

    let tab_link = |key: &'static str, label: &'static str| {
        view! {
            <A
                href=format!("/accounting/{}", key)
                attr:class=move || if active_tab.get() == key { "tab-link active" } else { "tab-link" }
            >
                {label}
            </A>
        }
    };

    let card_style = "background: var(--bg-surface); border: 1px solid var(--border-subtle); border-radius: var(--radius-lg); padding: 1.25rem;";
    let stat_style = "display: flex; flex-direction: column; gap: 0.35rem;";
    let th = "text-align: left; padding: 0.6rem 0.5rem; border-bottom: 1px solid var(--border-subtle); font-size: 0.85rem; text-transform: uppercase; letter-spacing: 0.04em; color: var(--text-muted);";
    let td = "padding: 0.55rem 0.5rem; border-bottom: 1px solid var(--border-subtle);";

    let save_go_live = move |_| {
        let value = go_live_input.get();
        if value.trim().is_empty() {
            set_error.set(Some("Choose a go-live date first.".to_string()));
            return;
        }
        let posting_enabled = summary
            .get_untracked()
            .map(|data| data.posting_enabled)
            .unwrap_or(false);
        set_posting_busy.set(true);
        set_error.set(None);
        set_notice.set(None);
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let body = serde_json::json!({
                "posting_enabled": posting_enabled,
                "go_live_date": value.trim(),
            });
            match api_send("PUT", "/api/accounting/settings", Some(body)).await {
                Ok(_) => {
                    set_notice.set(Some("Go-live date saved.".to_string()));
                    reload();
                }
                Err(err) => set_error.set(Some(err)),
            }
            set_posting_busy.set(false);
        });
    };

    let run_catchup = move |_| {
        if posting_busy.get() {
            return;
        }
        set_posting_busy.set(true);
        set_error.set(None);
        set_notice.set(None);
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            match api_send("POST", "/api/accounting/post-pending", None).await {
                Ok(text) => {
                    let mut message = match serde_json::from_str::<PostPendingResult>(&text) {
                        Ok(result) => {
                            if result.failed > 0 {
                                let mut text = format!("Posted {} sale(s).", result.posted);
                                text.push_str(&format!(
                                    " {} failed: {}",
                                    result.failed,
                                    result.errors.join("; ")
                                ));
                                text
                            } else if result.posted == 0 {
                                "Nothing to post.".to_string()
                            } else if result.posted >= 500 {
                                format!(
                                    "Posted {} sale(s). More are pending - run the catch-up again.",
                                    result.posted
                                )
                            } else {
                                format!("Posted {} sale(s).", result.posted)
                            }
                        }
                        Err(_) => "Catch-up finished.".to_string(),
                    };
                    if summary
                        .get_untracked()
                        .map(|data| data.unposted_sales > 500)
                        .unwrap_or(false)
                        && !message.contains("run the catch-up again")
                    {
                        message.push_str(" More were pending - run the catch-up again.");
                    }
                    set_notice.set(Some(message));
                    reload();
                }
                Err(err) => set_error.set(Some(err)),
            }
            set_posting_busy.set(false);
        });
    };

    let enable_posting = move |_| {
        if posting_busy.get() {
            return;
        }
        let Some(data) = summary.get_untracked() else {
            return;
        };
        if data.posting_enabled || data.unposted_sales > 0 {
            return;
        }
        set_posting_busy.set(true);
        set_error.set(None);
        set_notice.set(None);
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let mut body = serde_json::json!({ "posting_enabled": true });
            if let Some(date) = data.go_live_date {
                body["go_live_date"] = serde_json::json!(date.to_string());
            }
            match api_send("PUT", "/api/accounting/settings", Some(body)).await {
                Ok(_) => {
                    set_notice.set(Some(
                        "Ledger posting is enabled. New sales are journalised from now on."
                            .to_string(),
                    ));
                    reload();
                }
                Err(err) => set_error.set(Some(err)),
            }
            set_posting_busy.set(false);
        });
    };

    let submit_opening_balances = move |_| {
        if posting_busy.get() {
            return;
        }
        let rows = ob_slots.with_value(|slots| slots[..ob_row_count.get().min(slots.len())].to_vec());
        let lines: Vec<serde_json::Value> = rows
            .iter()
            .filter_map(|row| {
                let cents = parse_cedis(&row.amount.get());
                let code = row.account_code.get();
                if cents <= 0 || code.trim().is_empty() {
                    return None;
                }
                let debit = if row.side.get() == "debit" { cents } else { 0 };
                let credit = if row.side.get() == "debit" { 0 } else { cents };
                Some(serde_json::json!({
                    "account_code": code,
                    "debit_cents": debit,
                    "credit_cents": credit,
                }))
            })
            .collect();
        if lines.is_empty() {
            set_error.set(Some(
                "Enter at least one account and amount before posting.".to_string(),
            ));
            return;
        }
        set_posting_busy.set(true);
        set_error.set(None);
        set_notice.set(None);
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let body = serde_json::json!({ "lines": lines });
            match api_send("POST", "/api/accounting/opening-balances", Some(body)).await {
                Ok(text) => {
                    let message = match serde_json::from_str::<JournalEntry>(&text) {
                        Ok(entry) => format!("Opening balances posted as entry #{}.", entry.entry_no),
                        Err(_) => "Opening balances posted.".to_string(),
                    };
                    set_notice.set(Some(message));
                    reload();
                }
                Err(err) => set_error.set(Some(err)),
            }
            set_posting_busy.set(false);
        });
    };

    let add_ob_row = move |_| {
        let count = ob_row_count.get();
        if count < 8 {
            set_ob_row_count.set(count + 1);
        }
    };

    let remove_ob_row = move |_| {
        let count = ob_row_count.get();
        if count > 1 {
            set_ob_row_count.set(count - 1);
        }
    };

    view! {
        <div>
            <div style="margin-bottom: 1.5rem; display: flex; justify-content: space-between; align-items: flex-end; gap: 1rem; flex-wrap: wrap;">
                <div>
                    <h1 style="font-size: 2rem; font-weight: 700; color: var(--text-heading); margin: 0;">"Accounting"</h1>
                    <p style="color: var(--text-muted); margin: 0.25rem 0 0;">"Double-entry ledger, statements, and fiscal control"</p>
                </div>
                <div style="display: flex; gap: 0.5rem; align-items: center;">
                    <input type="date" prop:value=move || start_date.get() on:change=move |ev| { set_start_date.set(event_target_value(&ev)); reload(); } />
                    <span style="color: var(--text-muted);">"to"</span>
                    <input type="date" prop:value=move || end_date.get() on:change=move |ev| { set_end_date.set(event_target_value(&ev)); reload(); } />
                </div>
            </div>

            <div class="tabs" style="display: flex; gap: 0.25rem; flex-wrap: wrap; margin-bottom: 1.5rem; border-bottom: 1px solid var(--border-subtle);">
                {tab_link("overview", "Overview")}
                {tab_link("journal", "Journal")}
                {tab_link("trial-balance", "Trial Balance")}
                {tab_link("profit-and-loss", "Profit & Loss")}
                {tab_link("balance-sheet", "Balance Sheet")}
                {tab_link("periods", "Periods")}
                {tab_link("accounts", "Chart of Accounts")}
            </div>

            <Show when=move || error.get().is_some()>
                <div style="padding: 0.875rem 1rem; margin-bottom: 1rem; background: #fef2f2; border: 1px solid #ef4444; color: #991b1b; border-radius: var(--radius-md);">
                    {move || error.get().unwrap_or_default()}
                </div>
            </Show>

            <Show when=move || notice.get().is_some()>
                <div style="padding: 0.875rem 1rem; margin-bottom: 1rem; background: #ecfdf5; border: 1px solid #10b981; color: #065f46; border-radius: var(--radius-md);">
                    {move || notice.get().unwrap_or_default()}
                </div>
            </Show>

            <Show when=move || loading.get()>
                <p style="color: var(--text-muted);">"Loading..."</p>
            </Show>

            // ---------------------------------------------------------------- overview
            <Show when=move || active_tab.get() == "overview">
                <div style="display: flex; flex-direction: column; gap: 1rem; margin-bottom: 1rem;">

                {move || summary.get().map(|data| {
                    let unposted = data.unposted_sales;
                    let enabled = data.posting_enabled;
                    let has_go_live = data.go_live_date.is_some();
                    let go_live_text = data
                        .go_live_date
                        .map(|date| date.to_string())
                        .unwrap_or_else(|| "not set".to_string());
                    view! {
                        <div style=card_style>
                            <div style="display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; flex-wrap: wrap;">
                                <div>
                                    <h2 style="margin: 0; font-size: 1.1rem;">"Ledger go-live"</h2>
                                    <p style="margin: 0.25rem 0 0; color: var(--text-muted); font-size: 0.9rem;">
                                        {format!("Posting {} - go-live {}", if enabled { "enabled" } else { "disabled" }, go_live_text)}
                                    </p>
                                </div>
                                <Show when=is_admin>
                                    <div style="display: flex; gap: 0.5rem; flex-wrap: wrap;">
                                        <button
                                            on:click=run_catchup
                                            disabled=move || posting_busy.get() || unposted == 0 || !has_go_live
                                            title=move || {
                                                if !has_go_live {
                                                    "Set a go-live date first".to_string()
                                                } else if unposted == 0 {
                                                    "No sales are waiting to be posted".to_string()
                                                } else {
                                                    "Post the sales recorded while posting was off".to_string()
                                                }
                                            }
                                            style="padding: 0.6rem 1rem; background: var(--bg-subtle); color: var(--text-heading); border: 1px solid var(--border-subtle); border-radius: var(--radius-md); font-weight: 600; cursor: pointer;"
                                        >
                                            {move || if unposted > 0 {
                                                format!("Post pending sales ({unposted})")
                                            } else {
                                                "No pending sales".to_string()
                                            }}
                                        </button>
                                        <button
                                            on:click=enable_posting
                                            disabled=move || posting_busy.get() || enabled || (unposted > 0) || !has_go_live
                                            title=move || {
                                                if enabled {
                                                    "Posting is already enabled".to_string()
                                                } else if !has_go_live {
                                                    "Set a go-live date first".to_string()
                                                } else if unposted > 0 {
                                                    "Run the catch-up first".to_string()
                                                } else {
                                                    "Journal every new sale from now on".to_string()
                                                }
                                            }
                                            style="padding: 0.6rem 1rem; background: var(--brand-primary); color: white; border: none; border-radius: var(--radius-md); font-weight: 600; cursor: pointer;"
                                        >
                                            {if enabled { "Posting enabled" } else { "Enable posting" }}
                                        </button>
                                    </div>
                                </Show>
                            </div>

                            <Show when=is_admin>
                                <div style="display: flex; gap: 0.75rem; align-items: flex-end; margin-top: 1.25rem; flex-wrap: wrap;">
                                    <div style="display: flex; flex-direction: column; gap: 0.35rem;">
                                        <label style="font-size: 0.85rem; color: var(--text-muted);">"Go-live date"</label>
                                        <input
                                            type="date"
                                            prop:value=move || go_live_input.get()
                                            on:change=move |ev| set_go_live_input.set(event_target_value(&ev))
                                            style="padding: 0.55rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md);"
                                        />
                                    </div>
                                    <button
                                        on:click=save_go_live
                                        disabled=move || posting_busy.get()
                                        style="padding: 0.6rem 1rem; background: var(--bg-subtle); color: var(--text-heading); border: 1px solid var(--border-subtle); border-radius: var(--radius-md); font-weight: 600; cursor: pointer;"
                                    >
                                        "Save go-live date"
                                    </button>
                                </div>
                            </Show>

                            {(unposted > 0 && !enabled).then(|| view! {
                                <p style="margin: 0.85rem 0 0; font-size: 0.85rem; color: #b45309;">
                                    {format!("{unposted} sale(s) were recorded while posting was off. Run the catch-up before enabling, or the ledger will start mid-stream.")}
                                </p>
                            })}

                            <div style="border-top: 1px solid var(--border-subtle); margin-top: 1.25rem; padding-top: 1rem;">
                                <h3 style="margin: 0 0 0.25rem; font-size: 1rem;">"Opening balances"</h3>
                                {move || match opening_entry.get() {
                                    Some(entry) => view! {
                                        <p style="margin: 0; font-size: 0.9rem; color: var(--text-muted);">
                                            {format!("Posted as entry #{} on {}. Corrections are posted through the journal API as adjusting entries.", entry.entry_no, entry.entry_date)}
                                        </p>
                                    }.into_view(),
                                    None => view! {
                                        <>
                                            <p style="margin: 0 0 0.75rem; font-size: 0.85rem; color: var(--text-muted);">
                                                "Enter what the business owns and owes on the go-live date. Any difference is parked in 3000 Opening Balance Equity."
                                            </p>
                                            <Show when=is_admin>
                                                <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                                                    <For each=move || { (0..ob_row_count.get()).collect::<Vec<_>>() } key=|id| *id children=move |id| {
                                                        let slot = ob_slots.with_value(|slots| slots[id]);
                                                        view! {
                                                            <div style="display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap;">
                                                                <select
                                                                    on:change=move |ev| slot.account_code.set(event_target_value(&ev))
                                                                    prop:value=move || slot.account_code.get()
                                                                    style="flex: 2; min-width: 200px; padding: 0.5rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md);"
                                                                >
                                                                    <option value="">"Select account"</option>
                                                                    <For each=move || { accounts.get().into_iter().filter(|account| account.is_postable && account.is_active).collect::<Vec<_>>() } key=|account| account.id children=move |account| {
                                                                        let value_code = account.code.clone();
                                                                        let selected_code = account.code.clone();
                                                                        let label = format!("{} {}", account.code, account.name);
                                                                        view! {
                                                                            <option
                                                                                value=value_code
                                                                                selected=move || slot.account_code.get() == selected_code
                                                                            >{label}</option>
                                                                        }
                                                                    }/>
                                                                </select>
                                                                <select
                                                                    on:change=move |ev| slot.side.set(event_target_value(&ev))
                                                                    prop:value=move || slot.side.get()
                                                                    style="padding: 0.5rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md);"
                                                                >
                                                                    <option value="debit">"Debit"</option>
                                                                    <option value="credit">"Credit"</option>
                                                                </select>
                                                                <input
                                                                    type="number"
                                                                    step="0.01"
                                                                    placeholder=format!("Amount ({})", CURRENCY)
                                                                    prop:value=move || slot.amount.get()
                                                                    on:input=move |ev| slot.amount.set(event_target_value(&ev))
                                                                    style="flex: 1; min-width: 130px; padding: 0.5rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md);"
                                                                />
                                                            </div>
                                                        }
                                                    }/>
                                                    <div style="display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; margin-top: 0.5rem;">
                                                        <button on:click=add_ob_row style="padding: 0.45rem 0.9rem; background: var(--bg-subtle); color: var(--text-heading); border: 1px solid var(--border-subtle); border-radius: var(--radius-md); font-weight: 600; cursor: pointer;">"Add line"</button>
                                                        <button on:click=remove_ob_row style="padding: 0.45rem 0.9rem; background: var(--bg-subtle); color: var(--text-heading); border: 1px solid var(--border-subtle); border-radius: var(--radius-md); font-weight: 600; cursor: pointer;">"Remove line"</button>
                                                        <span style="font-size: 0.85rem; color: var(--text-muted);">
                                                            {move || {
                                                                let mut debit = 0i64;
                                                                let mut credit = 0i64;
                                                                let count = ob_row_count.get();
                                                                ob_slots.with_value(|slots| {
                                                                    for slot in slots.iter().take(count) {
                                                                        let cents = parse_cedis(&slot.amount.get());
                                                                        if slot.side.get() == "debit" {
                                                                            debit += cents;
                                                                        } else {
                                                                            credit += cents;
                                                                        }
                                                                    }
                                                                });
                                                                let difference = debit - credit;
                                                                if difference == 0 {
                                                                    "Balanced.".to_string()
                                                                } else if difference > 0 {
                                                                    format!("{} will be credited to 3000 Opening Balance Equity.", money(difference))
                                                                } else {
                                                                    format!("{} will be debited to 3000 Opening Balance Equity.", money(-difference))
                                                                }
                                                            }}
                                                        </span>
                                                        <button
                                                            on:click=submit_opening_balances
                                                            disabled=move || posting_busy.get()
                                                            style="margin-left: auto; padding: 0.55rem 1rem; background: var(--brand-primary); color: white; border: none; border-radius: var(--radius-md); font-weight: 600; cursor: pointer;"
                                                        >
                                                            "Post opening balances"
                                                        </button>
                                                    </div>
                                                </div>
                                            </Show>
                                        </>
                                    }.into_view(),
                                }}
                            </div>
                        </div>
                    }
                })}

                </div>
                <div style="display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 1rem;">
                    {move || summary.get().map(|data| view! {
                        <>
                            <div style=card_style>
                                <div style=stat_style>
                                    <span style="font-size: 0.8rem; color: var(--text-muted); text-transform: uppercase;">"Ledger posting"</span>
                                    <strong style="font-size: 1.15rem;">{if data.posting_enabled { "Enabled" } else { "Disabled" }}</strong>
                                    <span style="font-size: 0.85rem; color: var(--text-muted);">
                                        {match data.go_live_date { Some(date) => format!("Go-live {date}"), None => "Go-live not set".to_string() }}
                                    </span>
                                </div>
                            </div>
                            <div style=card_style>
                                <div style=stat_style>
                                    <span style="font-size: 0.8rem; color: var(--text-muted); text-transform: uppercase;">"Taxation"</span>
                                    <strong style="font-size: 1.15rem;">{if data.tax_enabled { "Enabled" } else { "Disabled" }}</strong>
                                    <span style="font-size: 0.85rem; color: var(--text-muted);">"Levies are split out on every sale"</span>
                                </div>
                            </div>
                            <div style=card_style>
                                <div style=stat_style>
                                    <span style="font-size: 0.8rem; color: var(--text-muted); text-transform: uppercase;">"Unposted sales"</span>
                                    <strong style="font-size: 1.15rem;">{data.unposted_sales}</strong>
                                    <span style="font-size: 0.85rem; color: var(--text-muted);">{format!("Open period {}", data.open_period.unwrap_or_else(|| "-".to_string()))}</span>
                                </div>
                            </div>
                            <div style=card_style>
                                <div style=stat_style>
                                    <span style="font-size: 0.8rem; color: var(--text-muted); text-transform: uppercase;">"Cash & bank"</span>
                                    <strong style="font-size: 1.15rem;">{money(data.cash_and_bank_cents)}</strong>
                                </div>
                            </div>
                            <div style=card_style>
                                <div style=stat_style>
                                    <span style="font-size: 0.8rem; color: var(--text-muted); text-transform: uppercase;">"Receivables"</span>
                                    <strong style="font-size: 1.15rem;">{money(data.ar_outstanding_cents)}</strong>
                                </div>
                            </div>
                            <div style=card_style>
                                <div style=stat_style>
                                    <span style="font-size: 0.8rem; color: var(--text-muted); text-transform: uppercase;">"Inventory at cost"</span>
                                    <strong style="font-size: 1.15rem;">{money(data.inventory_value_cents)}</strong>
                                </div>
                            </div>
                            <div style=card_style>
                                <div style=stat_style>
                                    <span style="font-size: 0.8rem; color: var(--text-muted); text-transform: uppercase;">"Revenue this period"</span>
                                    <strong style="font-size: 1.15rem;">{money(data.revenue_this_period_cents)}</strong>
                                </div>
                            </div>
                            <div style=card_style>
                                <div style=stat_style>
                                    <span style="font-size: 0.8rem; color: var(--text-muted); text-transform: uppercase;">"Expenses this period"</span>
                                    <strong style="font-size: 1.15rem;">{money(data.expenses_this_period_cents)}</strong>
                                </div>
                            </div>
                        </>
                    })}
                </div>

                {move || reconciliation.get().map(|report| view! {
                    <div style=card_style>
                        <h2 style="margin: 0 0 0.75rem; font-size: 1.1rem;">"Subledger reconciliation"</h2>
                        <p style="margin: 0 0 1rem; color: var(--text-muted); font-size: 0.9rem;">
                            {if report.all_reconciled {
                                "Ledger and subledger agree.".to_string()
                            } else {
                                "Differences found. Post opening balances or investigate movements.".to_string()
                            }}
                        </p>
                        <table style="width: 100%; border-collapse: collapse;">
                            <thead>
                                <tr>
                                    <th style=th>"Account"</th>
                                    <th style=th>"Ledger"</th>
                                    <th style=th>"Subledger"</th>
                                    <th style=th>"Difference"</th>
                                </tr>
                            </thead>
                            <tbody>
                                <For each=move || report.rows.clone() key=|row| row.account_code.clone() children=move |row| {
                                    view! {
                                        <tr>
                                            <td style=td>{format!("{} {}", row.account_code, row.account_name)}</td>
                                            <td style=td>{money(row.ledger_balance_cents)}</td>
                                            <td style=td>{money(row.source_balance_cents)}</td>
                                            <td style=td>{money(row.difference_cents)}</td>
                                        </tr>
                                    }
                                }/>
                            </tbody>
                        </table>
                    </div>
                })}
            </Show>

            // ---------------------------------------------------------------- trial balance
            <Show when=move || active_tab.get() == "trial-balance">
                {move || trial.get().map(|data| view! {
                    <div style=card_style>
                        <h2 style="margin: 0 0 1rem; font-size: 1.1rem;">{format!("Trial balance {} to {}", data.start_date, data.end_date)}</h2>
                        <table style="width: 100%; border-collapse: collapse;">
                            <thead>
                                <tr>
                                    <th style=th>"Code"</th>
                                    <th style=th>"Account"</th>
                                    <th style=th>"Debit"</th>
                                    <th style=th>"Credit"</th>
                                </tr>
                            </thead>
                            <tbody>
                                <For each=move || data.rows.clone() key=|row| row.account_id children=move |row| {
                                    view! {
                                        <tr>
                                            <td style=td>{row.code}</td>
                                            <td style=td>{row.name}</td>
                                            <td style=td>{if row.debit_cents == 0 { String::new() } else { money(row.debit_cents) }}</td>
                                            <td style=td>{if row.credit_cents == 0 { String::new() } else { money(row.credit_cents) }}</td>
                                        </tr>
                                    }
                                }/>
                                <tr>
                                    <td style=td></td>
                                    <td style=td><strong>"Total"</strong></td>
                                    <td style=td><strong>{money(data.total_debit_cents)}</strong></td>
                                    <td style=td><strong>{money(data.total_credit_cents)}</strong></td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                })}
            </Show>

            // ---------------------------------------------------------------- profit and loss
            <Show when=move || active_tab.get() == "profit-and-loss">
                {move || pnl.get().map(|data| view! {
                    <div style=card_style>
                        <h2 style="margin: 0 0 1rem; font-size: 1.1rem;">{format!("Profit & loss {} to {}", data.start_date, data.end_date)}</h2>
                        <table style="width: 100%; border-collapse: collapse;">
                            <tbody>
                                <tr><td colspan="2" style="padding-top: 0.75rem; font-weight: 600;">"Revenue"</td></tr>
                                <For each=move || data.revenue.clone() key=|row| row.account_id children=move |row| {
                                    view! { <tr><td style=td>{format!("{} {}", row.code, row.name)}</td><td style=td>{money(row.amount_cents)}</td></tr> }
                                }/>
                                <tr>
                                    <td style=td><strong>"Total revenue"</strong></td>
                                    <td style=td><strong>{money(data.total_revenue_cents)}</strong></td>
                                </tr>
                                <tr><td colspan="2" style="padding-top: 0.75rem; font-weight: 600;">"Cost of sales"</td></tr>
                                <For each=move || data.cost_of_sales.clone() key=|row| row.account_id children=move |row| {
                                    view! { <tr><td style=td>{format!("{} {}", row.code, row.name)}</td><td style=td>{money(row.amount_cents)}</td></tr> }
                                }/>
                                <tr>
                                    <td style=td><strong>"Gross profit"</strong></td>
                                    <td style=td><strong>{money(data.gross_profit_cents)}</strong></td>
                                </tr>
                                <tr><td colspan="2" style="padding-top: 0.75rem; font-weight: 600;">"Operating expenses"</td></tr>
                                <For each=move || data.expenses.clone() key=|row| row.account_id children=move |row| {
                                    view! { <tr><td style=td>{format!("{} {}", row.code, row.name)}</td><td style=td>{money(row.amount_cents)}</td></tr> }
                                }/>
                                <tr>
                                    <td style=td><strong>"Net profit"</strong></td>
                                    <td style=td><strong>{money(data.net_profit_cents)}</strong></td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                })}
            </Show>

            // ---------------------------------------------------------------- balance sheet
            <Show when=move || active_tab.get() == "balance-sheet">
                {move || sheet.get().map(|data| view! {
                    <div style=card_style>
                        <h2 style="margin: 0 0 1rem; font-size: 1.1rem;">{format!("Balance sheet as of {}", data.as_of)}</h2>
                        <table style="width: 100%; border-collapse: collapse;">
                            <tbody>
                                <tr><td colspan="2" style="padding-top: 0.75rem; font-weight: 600;">"Assets"</td></tr>
                                <For each=move || data.assets.clone() key=|row| row.account_id children=move |row| {
                                    view! { <tr><td style=td>{format!("{} {}", row.code, row.name)}</td><td style=td>{money(row.amount_cents)}</td></tr> }
                                }/>
                                <tr><td style=td><strong>"Total assets"</strong></td><td style=td><strong>{money(data.total_assets_cents)}</strong></td></tr>
                                <tr><td colspan="2" style="padding-top: 0.75rem; font-weight: 600;">"Liabilities"</td></tr>
                                <For each=move || data.liabilities.clone() key=|row| row.account_id children=move |row| {
                                    view! { <tr><td style=td>{format!("{} {}", row.code, row.name)}</td><td style=td>{money(row.amount_cents)}</td></tr> }
                                }/>
                                <tr><td style=td><strong>"Total liabilities"</strong></td><td style=td><strong>{money(data.total_liabilities_cents)}</strong></td></tr>
                                <tr><td colspan="2" style="padding-top: 0.75rem; font-weight: 600;">"Equity"</td></tr>
                                <For each=move || data.equity.clone() key=|row| row.account_id children=move |row| {
                                    view! { <tr><td style=td>{format!("{} {}", row.code, row.name)}</td><td style=td>{money(row.amount_cents)}</td></tr> }
                                }/>
                                <tr><td style=td>"Current period earnings"</td><td style=td>{money(data.current_year_earnings_cents)}</td></tr>
                                <tr><td style=td><strong>"Total liabilities and equity"</strong></td><td style=td><strong>{money(data.total_liabilities_and_equity_cents)}</strong></td></tr>
                            </tbody>
                        </table>
                        <p style="margin: 0.75rem 0 0; font-size: 0.9rem; color: var(--text-muted);">
                            {if data.balanced { "Assets equal liabilities plus equity." } else { "The sheet does not balance - investigate the journal." }}
                        </p>
                    </div>
                })}
            </Show>

            // ---------------------------------------------------------------- journal
            <Show when=move || active_tab.get() == "journal">
                <div style="display: flex; flex-direction: column; gap: 1rem;">
                    <For each=move || journal.get() key=|entry| entry.id children=move |entry| {
                        let debit: i64 = entry.lines.iter().map(|line| line.debit_cents).sum();
                        view! {
                            <div style=card_style>
                                <div style="display: flex; justify-content: space-between; gap: 1rem; flex-wrap: wrap; margin-bottom: 0.5rem;">
                                    <strong>{format!("#{} {} - {}", entry.entry_no, entry.entry_date, entry.memo)}</strong>
                                    <span style="color: var(--text-muted); font-size: 0.85rem;">
                                        {format!("{} / {} / {}", entry.source_type, entry.kind, entry.period_name)}
                                    </span>
                                </div>
                                <table style="width: 100%; border-collapse: collapse;">
                                    <tbody>
                                        <For each={
                                            let lines = entry.lines.clone();
                                            move || lines.clone()
                                        } key=|line| line.id children=move |line| {
                                            view! {
                                                <tr>
                                                    <td style=td>{format!("{} {}", line.account_code, line.account_name)}</td>
                                                    <td style=td>{if line.debit_cents > 0 { money(line.debit_cents) } else { String::new() }}</td>
                                                    <td style=td>{if line.credit_cents > 0 { money(line.credit_cents) } else { String::new() }}</td>
                                                    <td style=td><span style="color: var(--text-muted); font-size: 0.85rem;">{line.memo.unwrap_or_default()}</span></td>
                                                </tr>
                                            }
                                        }/>
                                        <tr>
                                            <td style=td><strong>"Balance"</strong></td>
                                            <td style=td><strong>{money(debit)}</strong></td>
                                            <td style=td><strong>{money(debit)}</strong></td>
                                            <td style=td></td>
                                        </tr>
                                    </tbody>
                                </table>
                                <p style="margin: 0.5rem 0 0; font-size: 0.8rem; color: var(--text-muted);">
                                    {format!("Posted by {}", entry.posted_by_name.unwrap_or_else(|| "system".to_string()))}
                                </p>
                            </div>
                        }
                    }/>
                </div>
            </Show>

            // ---------------------------------------------------------------- periods
            <Show when=move || active_tab.get() == "periods">
                <div style=card_style>
                    <table style="width: 100%; border-collapse: collapse;">
                        <thead>
                            <tr>
                                <th style=th>"Period"</th>
                                <th style=th>"Start"</th>
                                <th style=th>"End"</th>
                                <th style=th>"Entries"</th>
                                <th style=th>"Status"</th>
                            </tr>
                        </thead>
                        <tbody>
                            <For each=move || periods.get() key=|period| period.id children=move |period| {
                                view! {
                                    <tr>
                                        <td style=td>{period.name}</td>
                                        <td style=td>{period.start_date.to_string()}</td>
                                        <td style=td>{period.end_date.to_string()}</td>
                                        <td style=td>{period.entry_count}</td>
                                        <td style=td>{period.status.as_str()}</td>
                                    </tr>
                                }
                            }/>
                        </tbody>
                    </table>
                    <p style="margin: 0.75rem 0 0; font-size: 0.85rem; color: var(--text-muted);">
                        "Periods open and close through the accounting API; closing blocks further postings in that month."
                    </p>
                </div>
            </Show>

            // ---------------------------------------------------------------- accounts
            <Show when=move || active_tab.get() == "accounts">
                <div style=card_style>
                    <table style="width: 100%; border-collapse: collapse;">
                        <thead>
                            <tr>
                                <th style=th>"Code"</th>
                                <th style=th>"Name"</th>
                                <th style=th>"Type"</th>
                                <th style=th>"Normal"</th>
                            </tr>
                        </thead>
                        <tbody>
                            <For each=move || accounts.get() key=|account| account.id children=move |account| {
                                view! {
                                    <tr>
                                        <td style=td>{account.code}</td>
                                        <td style=td>{account.name}</td>
                                        <td style=td>{account.account_type.as_str()}</td>
                                        <td style=td>{account.normal_side}</td>
                                    </tr>
                                }
                            }/>
                        </tbody>
                    </table>
                </div>
            </Show>

            <p style="margin-top: 1.5rem; font-size: 0.8rem; color: var(--text-muted);">
                {format!("Figures are in {}. Journal entries are append-only: corrections are posted as reversals.", today())}
            </p>
        </div>
    }
}
