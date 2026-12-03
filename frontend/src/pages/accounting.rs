use leptos::*;
use leptos_router::{A, use_location};
use shared::models::{
    Account, AccountingSummary, BalanceSheet, FiscalPeriod, JournalEntry, ProfitAndLoss,
    ReconciliationReport, TrialBalance,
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
                        set_summary.set(Some(data));
                    }
                    match api_get::<ReconciliationReport>("/api/accounting/reconciliation").await {
                        Ok(data) => set_reconciliation.set(Some(data)),
                        Err(err) => set_error.set(Some(err)),
                    }
                }
            }
            set_loading.set(false);
        });
    };

    create_effect(move |_| {
        active_tab.get();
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

            <Show when=move || loading.get()>
                <p style="color: var(--text-muted);">"Loading..."</p>
            </Show>

            // ---------------------------------------------------------------- overview
            <Show when=move || active_tab.get() == "overview">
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
