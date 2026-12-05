use leptos::*;
use chrono::{Datelike, Utc};
use leptos_router::use_navigate;
use shared::models::{Sale, Staff, StaffRole};
use std::str::FromStr;

use crate::utils::CURRENCY;

#[cfg(target_arch = "wasm32")]
use gloo_net::http::Request;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

const PAGE_SIZE: usize = 10;

#[component]
pub fn TransactionsHistoryPage() -> impl IntoView {
    let now = Utc::now();
    let month_start = format!("{}-{:02}-01", now.year(), now.month());
    let today = now.format("%Y-%m-%d").to_string();

    let navigate = use_navigate();
    let (start_date, set_start_date) = create_signal(month_start);
    let (end_date, set_end_date) = create_signal(today);
    let (sales, set_sales) = create_signal(Vec::<Sale>::new());
    let (is_admin, set_is_admin) = create_signal(false);
    let (page, set_page) = create_signal(1usize);
    let (loading, set_loading) = create_signal(true);
    let (error, set_error) = create_signal(Option::<String>::None);
    let (downloading, set_downloading) = create_signal(false);

    let total_pages = move || ((sales.get().len() + PAGE_SIZE - 1) / PAGE_SIZE).max(1);
    let paged_sales = move || {
        let current = page.get().clamp(1, total_pages());
        sales
            .get()
            .into_iter()
            .skip((current - 1) * PAGE_SIZE)
            .take(PAGE_SIZE)
            .collect::<Vec<_>>()
    };

    let load = {
        let navigate = navigate.clone();
        move || {
            let navigate = navigate.clone();
            let from = start_date.get();
            let to = end_date.get();

            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                set_loading.set(true);
                set_error.set(None);

                let token = window()
                    .local_storage()
                    .ok()
                    .flatten()
                    .and_then(|s| s.get_item("jwt_token").ok().flatten())
                    .unwrap_or_default();
                if token.is_empty() {
                    navigate("/", Default::default());
                    return;
                }
                let auth = format!("Bearer {}", token);

                let staff = match Request::get("/api/auth/profile")
                    .header("Authorization", &auth)
                    .send()
                    .await
                {
                    Ok(res) if res.ok() => res.json::<Staff>().await.ok(),
                    _ => None,
                };
                let staff = match staff {
                    Some(staff) => staff,
                    None => {
                        navigate("/", Default::default());
                        return;
                    }
                };

                let admin = StaffRole::from_str(staff.role.as_str())
                    .map(|role| role == StaffRole::Admin)
                    .unwrap_or(false);
                set_is_admin.set(admin);

                let url = if admin {
                    format!(
                        "/api/sales_transactions?start_date={}&end_date={}&page=1&limit=1000",
                        crate::utils::url_encode(&from),
                        crate::utils::url_encode(&to)
                    )
                } else {
                    format!(
                        "/api/staff/{}/transactions?start_date={}&end_date={}",
                        staff.id,
                        crate::utils::url_encode(&from),
                        crate::utils::url_encode(&to)
                    )
                };

                match Request::get(&url)
                    .header("Authorization", &auth)
                    .send()
                    .await
                {
                    Ok(res) if res.ok() => {
                        if let Ok(mut data) = res.json::<Vec<Sale>>().await {
                            data.sort_by(|a, b| b.date_and_time.cmp(&a.date_and_time));
                            set_sales.set(data);
                            set_page.set(1);
                        }
                    }
                    Ok(res) if res.status() == 401 => navigate("/", Default::default()),
                    Ok(res) => {
                        set_error.set(Some(format!("Could not load history (HTTP {}).", res.status())))
                    }
                    Err(_) => set_error.set(Some("Network error while loading history.".to_string())),
                }
                set_loading.set(false);
            });
        }
    };

    {
        let load = load.clone();
        create_effect(move |_| load());
    }

    let download_report = {
        let navigate = navigate.clone();
        move |_| {
            if downloading.get() {
                return;
            }
            let from = start_date.get();
            let to = end_date.get();
            let navigate = navigate.clone();
            set_error.set(None);
            set_downloading.set(true);

            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                match crate::utils::download_sales_report(&from, &to).await {
                    Ok(()) => {}
                    Err(message) if message == "SESSION_EXPIRED" => {
                        navigate("/", Default::default())
                    }
                    Err(message) => set_error.set(Some(message)),
                }
                set_downloading.set(false);
            });

            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (from, to, navigate);
                set_downloading.set(false);
            }
        }
    };

    let can_prev = move || page.get() > 1;
    let can_next = move || page.get() < total_pages();
    let prev_click = move |_| set_page.update(|p| *p = p.saturating_sub(1).max(1));
    let next_click = move |_| set_page.update(|p| *p = (*p + 1).min(total_pages()));

    let button_style = "padding: 0.55rem 1rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-surface); font-weight: 600; cursor: pointer;";

    view! {
        <div>
            <div style="margin-bottom: 2rem;">
                <h1 style="font-size: 2rem; font-weight: 700; color: var(--text-heading); margin: 0;">"Sales History"</h1>
                <p style="color: var(--text-muted); margin: 0.25rem 0 0;">
                    {move || if is_admin.get() { "All recorded transactions in the selected period" } else { "Your recorded transactions in the selected period" }}
                </p>
            </div>

            <div style="background: var(--bg-surface); padding: 1rem; border-radius: var(--radius-md); border: 1px solid var(--border-subtle); margin-bottom: 1.5rem;">
                <div style="display: flex; gap: 1rem; align-items: flex-end; flex-wrap: wrap;">
                    <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                        <label style="font-weight: 500; font-size: 0.9rem;">"Start Date"</label>
                        <input
                            type="date"
                            prop:value=start_date
                            on:input=move |ev| set_start_date.set(event_target_value(&ev))
                        />
                    </div>
                    <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                        <label style="font-weight: 500; font-size: 0.9rem;">"End Date"</label>
                        <input
                            type="date"
                            prop:value=end_date
                            on:input=move |ev| set_end_date.set(event_target_value(&ev))
                        />
                    </div>
                    <button
                        on:click={
                            let load = load.clone();
                            move |_| load()
                        }
                        style="padding: 0.75rem 1.5rem; background-color: var(--brand-primary); color: white; border-radius: var(--radius-md); border: none; font-weight: 600; cursor: pointer;"
                    >
                        "Filter"
                    </button>
                    <button
                        on:click=download_report
                        disabled=move || downloading.get()
                        title="Download this period as a PDF sales report"
                        style=move || format!(
                            "gap: 0.5rem; padding: 0 1.1rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-surface); color: var(--text-heading); font-weight: 600; cursor: {}; opacity: {};",
                            if downloading.get() { "progress" } else { "pointer" },
                            if downloading.get() { "0.65" } else { "1" }
                        )
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"></path><polyline points="7 10 12 15 17 10"></polyline><line x1="12" y1="15" x2="12" y2="3"></line></svg>
                        {move || if downloading.get() { "Preparing..." } else { "Download Report" }}
                    </button>
                </div>
            </div>

            <Show when=move || error.get().is_some()>
                <div style="padding: 0.875rem 1rem; margin-bottom: 1rem; background: #fef2f2; border: 1px solid #ef4444; color: #991b1b; border-radius: var(--radius-md);">
                    {move || error.get().unwrap_or_default()}
                </div>
            </Show>

            <div style="overflow-x: auto; background: var(--bg-surface); border-radius: var(--radius-lg); border: 1px solid var(--border-subtle);">
                <table style="width: 100%; border-collapse: collapse;">
                    <thead>
                        <tr style="background-color: var(--bg-subtle); text-align: left;">
                            <th style="padding: 0.85rem 1rem; border-bottom: 1px solid var(--border-subtle);">"Date"</th>
                            <th style="padding: 0.85rem 1rem; border-bottom: 1px solid var(--border-subtle);">"Receipt #"</th>
                            <Show when=move || is_admin.get()>
                                <th style="padding: 0.85rem 1rem; border-bottom: 1px solid var(--border-subtle);">"Customer"</th>
                                <th style="padding: 0.85rem 1rem; border-bottom: 1px solid var(--border-subtle);">"Cashier"</th>
                            </Show>
                            <th style="padding: 0.85rem 1rem; border-bottom: 1px solid var(--border-subtle);">"Channel"</th>
                            <th style="padding: 0.85rem 1rem; border-bottom: 1px solid var(--border-subtle);">{format!("Total ({})", CURRENCY)}</th>
                            <th style="padding: 0.85rem 1rem; border-bottom: 1px solid var(--border-subtle);">{format!("Resolved ({})", CURRENCY)}</th>
                        </tr>
                    </thead>
                    <tbody>
                        <Show when=move || loading.get() && sales.get().is_empty()>
                            <tr>
                                <td colspan="7" style="padding: 1.25rem; color: var(--text-muted);">"Loading transactions..."</td>
                            </tr>
                        </Show>
                        <Show when=move || !loading.get() && sales.get().is_empty()>
                            <tr>
                                <td colspan="7" style="padding: 1.25rem; color: var(--text-muted);">"No transactions found for this period."</td>
                            </tr>
                        </Show>
                        <For
                            each=paged_sales
                            key=|sale| sale.id
                            children=move |sale| {
                                let href = format!("/transactions/{}", sale.id);
                                let navigate_row = navigate.clone();
                                let admin = is_admin.get();
                                view! {
                                    <tr
                                        on:click=move |_| {
                                            if admin {
                                                navigate_row(&href, Default::default());
                                            }
                                        }
                                        style=if admin {
                                            "border-bottom: 1px solid var(--border-subtle); cursor: pointer;"
                                        } else {
                                            "border-bottom: 1px solid var(--border-subtle);"
                                        }
                                    >
                                        <td style="padding: 0.85rem 1rem;">{sale.date_and_time.format("%Y-%m-%d %H:%M").to_string()}</td>
                                        <td style="padding: 0.85rem 1rem; font-weight: 600;">{sale.receipt_number.clone()}</td>
                                        <Show when=move || is_admin.get()>
                                            <td style="padding: 0.85rem 1rem;">{sale.customer_name.clone().unwrap_or_else(|| "Walk-in".to_string())}</td>
                                            <td style="padding: 0.85rem 1rem;">{sale.staff_name.clone().unwrap_or_else(|| "—".to_string())}</td>
                                        </Show>
                                        <td style="padding: 0.85rem 1rem;">{sale.sales_channel.to_string()}</td>
                                        <td style="padding: 0.85rem 1rem;">{format!("{:.2}", sale.total_cents as f64 / 100.0)}</td>
                                        <td style="padding: 0.85rem 1rem;">{format!("{:.2}", sale.total_resolved as f64 / 100.0)}</td>
                                    </tr>
                                }
                            }
                        />
                    </tbody>
                </table>
            </div>

            <div style="display: flex; align-items: center; justify-content: flex-end; gap: 1rem; margin-top: 1rem;">
                <span style="color: var(--text-muted);">
                    {move || format!("Page {} of {}", page.get().clamp(1, total_pages()), total_pages())}
                </span>
                <button
                    style=button_style
                    disabled=move || !can_prev()
                    on:click=prev_click
                >
                    "Previous"
                </button>
                <button
                    style=button_style
                    disabled=move || !can_next()
                    on:click=next_click
                >
                    "Next"
                </button>
            </div>
        </div>
    }
}
