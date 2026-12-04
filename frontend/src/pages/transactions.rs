use leptos::*;
use leptos_router::{A, use_navigate};
use shared::models::Sale;

use crate::components::location_filter::LocationFilter;
use crate::utils::CURRENCY;

#[cfg(target_arch = "wasm32")]
use gloo_net::http::Request;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

const DEFAULT_PAGE_SIZE: i64 = 10;

fn url_encode(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char)
            }
            _ => encoded.push_str(&format!("%{:02X}", byte)),
        }
    }
    encoded
}

#[component]
pub fn TransactionsPage() -> impl IntoView {
    let navigate = use_navigate();
    let (sales, set_sales) = create_signal(Vec::<Sale>::new());
    let (search_query, set_search_query) = create_signal(String::new());
    let (start_date, set_start_date) = create_signal(String::new());
    let (end_date, set_end_date) = create_signal(String::new());
    let (page, set_page) = create_signal(1i64);
    let (page_size, set_page_size) = create_signal(DEFAULT_PAGE_SIZE);
    let (has_next, set_has_next) = create_signal(false);
    let (loading, set_loading) = create_signal(true);
    let (error, set_error) = create_signal(Option::<String>::None);
    let selected_location = create_rw_signal(String::new());

    let load = {
        let navigate = navigate.clone();
        move || {
            let navigate = navigate.clone();
            let current_page = page.get();
            let size = page_size.get();
            let query = search_query.get();
            let from = start_date.get();
            let to = end_date.get();
            // Untracked: the picker applies through its own handler (which resets the
            // page first), so the mount effect must not re-run on it.
            let location = selected_location.get_untracked();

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

                let mut params = vec![
                    format!("page={}", current_page),
                    // Fetch one extra row to know whether a next page exists.
                    format!("limit={}", size + 1),
                ];
                if !query.is_empty() {
                    params.push(format!("query={}", url_encode(&query)));
                }
                if !from.is_empty() {
                    params.push(format!("start_date={}", url_encode(&from)));
                }
                if !to.is_empty() {
                    params.push(format!("end_date={}", url_encode(&to)));
                }
                if !location.is_empty() {
                    params.push(format!("location_id={}", url_encode(&location)));
                }
                let url = format!("/api/sales_transactions?{}", params.join("&"));

                match Request::get(&url)
                    .header("Authorization", &format!("Bearer {}", token))
                    .send()
                    .await
                {
                    Ok(res) if res.ok() => {
                        if let Ok(mut data) = res.json::<Vec<Sale>>().await {
                            set_has_next.set(data.len() as i64 > size);
                            data.truncate(size as usize);
                            set_sales.set(data);
                        }
                    }
                    Ok(res) if res.status() == 401 => navigate("/", Default::default()),
                    Ok(res) => {
                        set_error.set(Some(format!("Could not load transactions (HTTP {}).", res.status())))
                    }
                    Err(_) => set_error.set(Some("Network error while loading transactions.".to_string())),
                }
                set_loading.set(false);
            });
        }
    };

    {
        let load = load.clone();
        create_effect(move |_| load());
    }

    let apply_filters = {
        let load = load.clone();
        move |_| {
            set_page.set(1);
            load();
        }
    };

    let change_page = {
        let load = load.clone();
        move |delta: i64| {
            let next = (page.get() + delta).max(1);
            set_page.set(next);
            load();
        }
    };

    let change_page_size = {
        let load = load.clone();
        move |ev| {
            let size = event_target_value(&ev).parse::<i64>().unwrap_or(DEFAULT_PAGE_SIZE);
            set_page_size.set(size);
            set_page.set(1);
            load();
        }
    };

    let button_style = "padding: 0.55rem 1rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-surface); font-weight: 600; cursor: pointer;";

    view! {
        <div>
            <div style="width: 100%; display: flex; align-items: center; margin-bottom: 2rem;">
                <div>
                    <h1 style="font-size: 2rem; font-weight: 700; color: var(--text-heading); margin: 0;">"Transactions"</h1>
                    <p style="color: var(--text-muted); margin: 0.25rem 0 0;">"Browse and inspect recorded sales transactions"</p>
                </div>
                <A href="/sales/create" class="btn-primary" attr:style="margin-left: auto; text-decoration: none; display: inline-block; padding: 0.75rem 1.5rem; background-color: var(--brand-primary); color: white; border-radius: var(--radius-md); font-weight: 600;">
                    "New Transaction"
                </A>
            </div>

            <div style="background: var(--bg-surface); padding: 1rem; border-radius: var(--radius-md); border: 1px solid var(--border-subtle); margin-bottom: 1.5rem;">
                <div style="display: flex; gap: 1rem; align-items: flex-end; flex-wrap: wrap;">
                    <div style="display: flex; flex-direction: column; gap: 0.5rem; flex: 1; min-width: 200px;">
                        <label style="font-weight: 500; font-size: 0.9rem;">"Search"</label>
                        <input
                            type="text"
                            placeholder="Customer name or receipt #"
                            prop:value=search_query
                            on:input=move |ev| set_search_query.set(event_target_value(&ev))
                        />
                    </div>
                    <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                        <label style="font-weight: 500; font-size: 0.9rem;">"Start Date"</label>
                        <input type="date" prop:value=start_date on:input=move |ev| set_start_date.set(event_target_value(&ev)) />
                    </div>
                    <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                        <label style="font-weight: 500; font-size: 0.9rem;">"End Date"</label>
                        <input type="date" prop:value=end_date on:input=move |ev| set_end_date.set(event_target_value(&ev)) />
                    </div>
                    <LocationFilter
                        selected=selected_location
                        on_change={
                            let load = load.clone();
                            Callback::new(move |_| {
                                set_page.set(1);
                                load();
                            })
                        }
                    />
                    <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                        <label style="font-weight: 500; font-size: 0.9rem;">"Rows per page"</label>
                        <select on:change=change_page_size prop:value=move || page_size.get().to_string()>
                            <option value="10">"10"</option>
                            <option value="25">"25"</option>
                            <option value="50">"50"</option>
                        </select>
                    </div>
                    <button
                        on:click=apply_filters
                        style="padding: 0.75rem 1.5rem; background-color: var(--brand-primary); color: white; border-radius: var(--radius-md); border: none; font-weight: 600; cursor: pointer;"
                    >
                        "Filter"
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
                            <th style="padding: 0.85rem 1rem; border-bottom: 1px solid var(--border-subtle);">"Customer"</th>
                            <th style="padding: 0.85rem 1rem; border-bottom: 1px solid var(--border-subtle);">"Cashier"</th>
                            <th style="padding: 0.85rem 1rem; border-bottom: 1px solid var(--border-subtle);">"Store"</th>
                            <th style="padding: 0.85rem 1rem; border-bottom: 1px solid var(--border-subtle);">"Channel"</th>
                            <th style="padding: 0.85rem 1rem; border-bottom: 1px solid var(--border-subtle);">{format!("Total ({})", CURRENCY)}</th>
                            <th style="padding: 0.85rem 1rem; border-bottom: 1px solid var(--border-subtle);">{format!("Resolved ({})", CURRENCY)}</th>
                        </tr>
                    </thead>
                    <tbody>
                        <Show when=move || loading.get() && sales.get().is_empty()>
                            <tr>
                                <td colspan="8" style="padding: 1.25rem; color: var(--text-muted);">"Loading transactions..."</td>
                            </tr>
                        </Show>
                        <Show when=move || !loading.get() && sales.get().is_empty()>
                            <tr>
                                <td colspan="8" style="padding: 1.25rem; color: var(--text-muted);">"No transactions match these filters."</td>
                            </tr>
                        </Show>
                        <For
                            each=move || sales.get()
                            key=|sale| sale.id
                            children=move |sale| {
                                let href = format!("/transactions/{}", sale.id);
                                let navigate_row = navigate.clone();
                                view! {
                                    <tr
                                        on:click=move |_| navigate_row(&href, Default::default())
                                        style="border-bottom: 1px solid var(--border-subtle); cursor: pointer;"
                                    >
                                        <td style="padding: 0.85rem 1rem;">{sale.date_and_time.format("%Y-%m-%d %H:%M").to_string()}</td>
                                        <td style="padding: 0.85rem 1rem; font-weight: 600;">{sale.receipt_number.clone()}</td>
                                        <td style="padding: 0.85rem 1rem;">{sale.customer_name.clone().unwrap_or_else(|| "Walk-in".to_string())}</td>
                                        <td style="padding: 0.85rem 1rem;">{sale.staff_name.clone().unwrap_or_else(|| "—".to_string())}</td>
                                        <td style="padding: 0.85rem 1rem;">{sale.company_branch.clone()}</td>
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
                <span style="color: var(--text-muted);">{move || format!("Page {}", page.get())}</span>
                <button
                    style=button_style
                    disabled=move || page.get() <= 1
                    on:click={ let change_page = change_page.clone(); move |_| change_page(-1) }
                >
                    "Previous"
                </button>
                <button
                    style=button_style
                    disabled=move || !has_next.get()
                    on:click={ let change_page = change_page.clone(); move |_| change_page(1) }
                >
                    "Next"
                </button>
            </div>
        </div>
    }
}
