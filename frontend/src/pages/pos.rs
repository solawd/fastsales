use leptos::*;
use shared::models::{
    Customer, Location, PaymentInput, PaymentMethod, Product, ProductType, Sale, SaleInput,
    SaleItemInput, SalesChannel, Staff, StockLevel,
};
use uuid::Uuid;

use crate::utils::CURRENCY;

#[cfg(target_arch = "wasm32")]
use gloo_net::http::Request;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[cfg(target_arch = "wasm32")]
fn session_storage_get(key: &str) -> String {
    window()
        .session_storage()
        .ok()
        .flatten()
        .and_then(|storage| storage.get_item(key).ok().flatten())
        .unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn session_storage_get(_key: &str) -> String {
    String::new()
}

#[cfg(target_arch = "wasm32")]
fn session_storage_set(key: &str, value: &str) {
    if let Some(storage) = window().session_storage().ok().flatten() {
        let _ = storage.set_item(key, value);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn session_storage_set(_key: &str, _value: &str) {}

#[cfg(target_arch = "wasm32")]
fn session_storage_clear() {
    if let Some(storage) = window().session_storage().ok().flatten() {
        let _ = storage.remove_item("pos_location_id");
        let _ = storage.remove_item("pos_location_name");
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn session_storage_clear() {}

#[derive(Clone, PartialEq, Debug)]
struct CartItem {
    product_id: Uuid,
    name: String,
    unit_price_cents: i64,
    quantity: i64,
}

fn stock_message(capacity: i64, location_name: &str) -> String {
    let where_ = if location_name.is_empty() {
        "this location"
    } else {
        location_name
    };
    if capacity <= 0 {
        format!("No stock at {}.", where_)
    } else {
        format!("Only {} available at {}.", capacity, where_)
    }
}

#[component]
pub fn PosPage() -> impl IntoView {
    let (profile, set_profile) = create_signal(Option::<Staff>::None);
    let (products, set_products) = create_signal(Vec::<Product>::new());
    let (stock_levels, set_stock_levels) = create_signal(Vec::<StockLevel>::new());
    let (customers, set_customers) = create_signal(Vec::<Customer>::new());
    let (cart, set_cart) = create_signal(Vec::<CartItem>::new());
    let (selected_customer, set_selected_customer) = create_signal(String::new());
    let (search, set_search) = create_signal(String::new());
    let (status, set_status) = create_signal(Option::<String>::None);
    let (last_sale, set_last_sale) = create_signal(Option::<Sale>::None);
    let (error, set_error) = create_signal(Option::<String>::None);
    let (submitting, set_submitting) = create_signal(false);
    let (recent, set_recent) = create_signal(Vec::<Sale>::new());
    let (recent_page, set_recent_page) = create_signal(1usize);
    let (payment_methods, set_payment_methods) = create_signal(Vec::<PaymentMethod>::new());
    let (payment_method, set_payment_method) = create_signal("cash".to_string());
    let (tendered, set_tendered) = create_signal(String::new());
    let (session_ready, set_session_ready) = create_signal(false);
    let (selected_location, set_selected_location) = create_signal(String::new());
    let (selected_location_name, set_selected_location_name) = create_signal(String::new());
    let (locations, set_locations) = create_signal(Vec::<Location>::new());
    let (locations_loading, set_locations_loading) = create_signal(false);
    let (locations_error, set_locations_error) = create_signal(Option::<String>::None);
    let (locations_refresh, set_locations_refresh) = create_signal(0u32);
    let (stock_loaded, set_stock_loaded) = create_signal(false);
    let (stock_attempted, set_stock_attempted) = create_signal(false);
    const RECENT_PAGE_SIZE: usize = 10;
    let recent_pages = move || ((recent.get().len() + RECENT_PAGE_SIZE - 1) / RECENT_PAGE_SIZE).max(1);
    let paged_recent = move || {
        let page = recent_page.get().clamp(1, recent_pages());
        recent
            .get()
            .into_iter()
            .skip((page - 1) * RECENT_PAGE_SIZE)
            .take(RECENT_PAGE_SIZE)
            .collect::<Vec<_>>()
    };

    #[cfg(target_arch = "wasm32")]
    create_effect(move |_| {
        let stored_id = session_storage_get("pos_location_id");
        let stored_name = session_storage_get("pos_location_name");
        if !stored_id.is_empty() {
            set_selected_location.set(stored_id);
            set_selected_location_name.set(stored_name);
        }
        set_session_ready.set(true);
    });

    // Load the active locations and validate a stored session choice.
    #[cfg(target_arch = "wasm32")]
    create_effect(move |_| {
        let _ = locations_refresh.get();
        set_locations_loading.set(true);
        set_locations_error.set(None);
        spawn_local(async move {
            let token = window()
                .local_storage()
                .ok()
                .flatten()
                .and_then(|s| s.get_item("jwt_token").ok().flatten())
                .unwrap_or_default();
            let auth = format!("Bearer {}", token);
            let result = Request::get("/api/locations/available")
                .header("Authorization", &auth)
                .send()
                .await;
            match result {
                Ok(res) if res.ok() => match res.json::<Vec<Location>>().await {
                    Ok(list) => {
                        let ids: Vec<String> =
                            list.iter().map(|loc| loc.id.to_string()).collect();
                        let current = selected_location.get_untracked();
                        if !current.is_empty() && !ids.contains(&current) {
                            // The stored store was removed or deactivated.
                            session_storage_clear();
                            set_selected_location.set(String::new());
                            set_selected_location_name.set(String::new());
                        }
                        set_locations.set(list);
                        set_locations_loading.set(false);
                    }
                    Err(_) => {
                        set_locations_error
                            .set(Some("Could not read the location list.".to_string()));
                        set_locations_loading.set(false);
                    }
                },
                Ok(_) => {
                    set_locations_error.set(Some(
                        "Could not load locations. If this persists, sign in again."
                            .to_string(),
                    ));
                    set_locations_loading.set(false);
                }
                Err(_) => {
                    set_locations_error.set(Some(
                        "Could not load locations. Check your connection and retry."
                            .to_string(),
                    ));
                    set_locations_loading.set(false);
                }
            }
        });
    });

    // Staff, product and customer data that does not depend on the store.
    #[cfg(target_arch = "wasm32")]
    create_effect(move |_| {
        spawn_local(async move {
            let token = window()
                .local_storage()
                .ok()
                .flatten()
                .and_then(|s| s.get_item("jwt_token").ok().flatten())
                .unwrap_or_default();
            if token.is_empty() {
                return;
            }
            let auth = format!("Bearer {}", token);

            if let Ok(res) = Request::get("/api/accounting/payment-methods")
                .header("Authorization", &auth)
                .send()
                .await
            {
                if let Ok(methods) = res.json::<Vec<PaymentMethod>>().await {
                    set_payment_methods.set(methods);
                }
            }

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
                    set_error.set(Some("Could not load your staff profile.".to_string()));
                    return;
                }
            };
            set_profile.set(Some(staff));

            if let Ok(res) = Request::get("/api/products")
                .header("Authorization", &auth)
                .send()
                .await
            {
                if let Ok(list) = res.json::<Vec<Product>>().await {
                    set_products.set(list);
                }
            }
            if let Ok(res) = Request::get("/api/customers")
                .header("Authorization", &auth)
                .send()
                .await
            {
                if let Ok(list) = res.json::<Vec<Customer>>().await {
                    set_customers.set(list);
                }
            }
        });
    });

    // Store-scoped stock and recent sales. Re-runs when the session location is set.
    #[cfg(target_arch = "wasm32")]
    create_effect(move |_| {
        let location = selected_location.get();
        if location.is_empty() {
            return;
        }
        let Some(staff) = profile.get() else {
            return;
        };
        set_stock_loaded.set(false);
        set_stock_attempted.set(false);
        spawn_local(async move {
            let token = window()
                .local_storage()
                .ok()
                .flatten()
                .and_then(|s| s.get_item("jwt_token").ok().flatten())
                .unwrap_or_default();
            let auth = format!("Bearer {}", token);

            let stock_url = format!("/api/stock/me?location_id={}", location);
            let stock_loaded_now = match Request::get(&stock_url)
                .header("Authorization", &auth)
                .send()
                .await
            {
                Ok(res) if res.ok() => match res.json::<Vec<StockLevel>>().await {
                    Ok(list) => {
                        set_stock_levels.set(list);
                        true
                    }
                    Err(_) => false,
                },
                _ => false,
            };
            set_stock_loaded.set(stock_loaded_now);
            set_stock_attempted.set(true);

            let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
            let url = format!(
                "/api/staff/{}/transactions?start_date={}&end_date={}&location_id={}",
                staff.id, today, today, location
            );
            if let Ok(res) = Request::get(&url)
                .header("Authorization", &auth)
                .send()
                .await
            {
                if let Ok(list) = res.json::<Vec<Sale>>().await {
                    set_recent.set(list);
                }
            }
        });
    });

    let available_count = move |product_id: Uuid| -> i64 {
        let is_service = products
            .get()
            .iter()
            .find(|product| product.id == product_id)
            .map(|product| product.product_type == ProductType::Service)
            .unwrap_or(false);
        if is_service {
            return i64::MAX;
        }
        // When the scoped stock could not be loaded, do not cap at zero; the
        // server validates at checkout. While it is still loading, adding is
        // blocked by the caller.
        if !stock_loaded.get() {
            return i64::MAX;
        }
        stock_levels
            .get()
            .iter()
            .find(|level| level.product_id == product_id)
            .map(|level| level.quantity)
            .unwrap_or(0)
    };

    let add_to_cart = move |product: Product| {
        set_error.set(None);
        if !stock_loaded.get() && !stock_attempted.get() {
            set_error.set(Some("Loading stock for this location...".to_string()));
            return;
        }
        let cap = available_count(product.id);
        let in_cart = cart
            .get()
            .iter()
            .find(|item| item.product_id == product.id)
            .map(|item| item.quantity)
            .unwrap_or(0);
        if in_cart >= cap {
            set_error.set(Some(stock_message(cap, &selected_location_name.get())));
            return;
        }
        set_cart.update(|items| {
            if let Some(item) = items.iter_mut().find(|item| item.product_id == product.id) {
                item.quantity += 1;
            } else {
                items.push(CartItem {
                    product_id: product.id,
                    name: product.name.clone(),
                    unit_price_cents: product.price_cents,
                    quantity: 1,
                });
            }
        });
    };

    let change_quantity = move |product_id: Uuid, delta: i64| {
        if delta > 0 {
            if !stock_loaded.get() && !stock_attempted.get() {
                set_error.set(Some("Loading stock for this location...".to_string()));
                return;
            }
            let cap = available_count(product_id);
            let current = cart
                .get()
                .iter()
                .find(|item| item.product_id == product_id)
                .map(|item| item.quantity)
                .unwrap_or(0);
            if current + delta > cap {
                set_error.set(Some(stock_message(cap, &selected_location_name.get())));
                return;
            }
        }
        set_error.set(None);
        set_cart.update(|items| {
            if let Some(item) = items.iter_mut().find(|item| item.product_id == product_id) {
                item.quantity += delta;
            }
            items.retain(|item| item.quantity > 0);
        });
    };

    let remove_item = move |product_id: Uuid| {
        set_cart.update(|items| items.retain(|item| item.product_id != product_id));
    };

    let total_cents = move || {
        cart.get()
            .iter()
            .map(|item| item.unit_price_cents * item.quantity)
            .sum::<i64>()
    };

    let complete_sale = move |_| {
        let items = cart.get();
        if items.is_empty() {
            set_error.set(Some("Add at least one product to the sale.".to_string()));
            return;
        }
        let staff = match profile.get() {
            Some(staff) => staff,
            None => {
                set_error.set(Some("Your staff profile is still loading.".to_string()));
                return;
            }
        };

        let location = selected_location.get();
        let location_id = Uuid::parse_str(&location).ok();
        if location_id.is_none() {
            set_error.set(Some(
                "Choose the store you are selling from before completing the sale."
                    .to_string(),
            ));
            return;
        }

        let customer_id = if selected_customer.get().is_empty() {
            None
        } else {
            Uuid::parse_str(&selected_customer.get()).ok()
        };
        let now = chrono::Utc::now();
        let total: i64 = items
            .iter()
            .map(|item| item.unit_price_cents * item.quantity)
            .sum();
        let receipt_suffix: String = Uuid::new_v4().to_string().chars().take(4).collect();
        let receipt_number = format!("POS-{}-{}", now.timestamp_millis(), receipt_suffix);
        let method = payment_method.get();
        let tendered_cents: i64 = tendered
            .get()
            .trim()
            .parse::<f64>()
            .map(|value| (value * 100.0).round() as i64)
            .unwrap_or(0);
        let applied = if tendered_cents > 0 {
            tendered_cents.min(total)
        } else {
            total
        };

        let sale_items = items
            .iter()
            .map(|item| SaleItemInput {
                sale_id: None,
                product_id: item.product_id,
                customer_id,
                date_of_sale: now,
                quantity: item.quantity,
                discount: 0,
                total_cents: item.unit_price_cents * item.quantity,
                total_resolved: item.unit_price_cents * item.quantity,
                note: Some("POS sale".to_string()),
                unit_price_cents: Some(item.unit_price_cents),
            })
            .collect();

        let input = SaleInput {
            customer_id,
            location_id,
            date_and_time: now,
            sale_items,
            total_cents: total,
            discount: 0,
            total_resolved: total,
            sales_channel: SalesChannel::Web,
            staff_responsible: staff.id,
            company_branch: "POS".to_string(),
            car_number: String::new(),
            receipt_number: receipt_number.clone(),
            payments: vec![PaymentInput {
                method: method.clone(),
                amount_cents: applied,
                reference: None,
            }],
        };

        set_submitting.set(true);
        set_error.set(None);
        set_status.set(None);
        set_last_sale.set(None);

        #[cfg(target_arch = "wasm32")]
        {
            let staff_id = staff.id;
            spawn_local(async move {
                let token = window()
                    .local_storage()
                    .ok()
                    .flatten()
                    .and_then(|s| s.get_item("jwt_token").ok().flatten())
                    .unwrap_or_default();
                let auth = format!("Bearer {}", token);

                let body = serde_json::to_string(&input).unwrap_or_default();
                let result = Request::post("/api/sales_transactions")
                    .header("Authorization", &auth)
                    .header("Content-Type", "application/json")
                    .body(body)
                    .unwrap()
                    .send()
                    .await;

                match result {
                    Ok(res) if res.ok() => {
                        let created = res.json::<Sale>().await.ok();
                        let created_receipt = created
                            .as_ref()
                            .map(|sale| sale.receipt_number.clone())
                            .unwrap_or_else(|| receipt_number.clone());
                        let total_text = format!("{} {:.2}", CURRENCY, total as f64 / 100.0);
                        set_cart.set(Vec::new());
                        set_selected_customer.set(String::new());
                        set_recent_page.set(1);
                        set_last_sale.set(created);
                        set_status.set(Some(format!(
                            "Sale {} completed for {}.",
                            created_receipt, total_text
                        )));

                        let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
                        let url = format!(
                            "/api/staff/{}/transactions?start_date={}&end_date={}&location_id={}",
                            staff_id, today, today, location
                        );
                        if let Ok(res) = Request::get(&url)
                            .header("Authorization", &auth)
                            .send()
                            .await
                        {
                            if let Ok(list) = res.json::<Vec<Sale>>().await {
                                set_recent.set(list);
                            }
                        }
                        let stock_url = format!("/api/stock/me?location_id={}", location);
                        let refreshed = match Request::get(&stock_url)
                            .header("Authorization", &auth)
                            .send()
                            .await
                        {
                            Ok(res) if res.ok() => match res
                                .json::<Vec<StockLevel>>()
                                .await
                            {
                                Ok(list) => {
                                    set_stock_levels.set(list);
                                    true
                                }
                                Err(_) => false,
                            },
                            _ => false,
                        };
                        set_stock_loaded.set(refreshed);
                        set_stock_attempted.set(true);
                    }
                    Ok(res) if res.status() == 409 => {
                        let detail = res.text().await.unwrap_or_default();
                        let detail = detail.trim();
                        set_error.set(Some(if detail.is_empty() {
                            "Sale not completed: one or more items no longer have enough stock at this location, or the accounting period is closed.".to_string()
                        } else {
                            format!("Sale not completed: {detail}")
                        }));
                        let stock_url = format!("/api/stock/me?location_id={}", location);
                        let refreshed = match Request::get(&stock_url)
                            .header("Authorization", &auth)
                            .send()
                            .await
                        {
                            Ok(res) if res.ok() => match res
                                .json::<Vec<StockLevel>>()
                                .await
                            {
                                Ok(list) => {
                                    set_stock_levels.set(list);
                                    true
                                }
                                Err(_) => false,
                            },
                            _ => false,
                        };
                        set_stock_loaded.set(refreshed);
                        set_stock_attempted.set(true);
                    }
                    Ok(res) if res.status() == 400 => {
                        session_storage_clear();
                        set_selected_location.set(String::new());
                        set_selected_location_name.set(String::new());
                        set_error.set(Some(
                            "The selected store is no longer available. Choose a store to continue."
                                .to_string(),
                        ));
                    }
                    Ok(res) if res.status() == 422 => {
                        set_error.set(Some(
                            "Sale not completed: the books would not accept it. The accounting period is probably closed or not yet set up."
                                .to_string(),
                        ));
                    }
                    Ok(res) => {
                        set_error.set(Some(format!(
                            "Could not complete the sale (HTTP {}).",
                            res.status()
                        )));
                    }
                    Err(_) => {
                        set_error.set(Some("Network error while saving the sale.".to_string()));
                    }
                }
                set_submitting.set(false);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = input;
            set_submitting.set(false);
            set_error.set(Some("The POS portal requires a browser.".to_string()));
        }
    };

    let filtered_products = move || {
        let query = search.get().to_lowercase();
        products
            .get()
            .into_iter()
            .filter(|product| {
                query.is_empty()
                    || product.name.to_lowercase().contains(&query)
                    || product.description.to_lowercase().contains(&query)
            })
            .collect::<Vec<_>>()
    };

    let can_prev = move || recent_page.get() > 1;
    let can_next = move || recent_page.get() < recent_pages();
    let prev_click = move |_| set_recent_page.update(|p| *p = p.saturating_sub(1).max(1));
    let next_click = move |_| set_recent_page.update(|p| *p = (*p + 1).min(recent_pages()));

    let card_style = "background: var(--bg-surface); border: 1px solid var(--border-subtle); border-radius: var(--radius-lg); padding: 1.5rem;";

    view! {
        <div style="display: flex; flex-direction: column; gap: 1.5rem;">
            <div style="display: flex; align-items: flex-end; justify-content: space-between; gap: 1rem; flex-wrap: wrap;">
                <div>
                    <h1 style="font-size: 2rem; font-weight: 700; color: var(--text-heading); margin: 0;">"Point of Sale"</h1>
                    <p style="color: var(--text-muted); margin: 0.25rem 0 0;">
                        {move || match profile.get() {
                            Some(staff) => format!("Signed in as {} {}", staff.first_name, staff.last_name),
                            None => "Loading staff...".to_string(),
                        }}
                    </p>
                    <Show when=move || !selected_location_name.get().is_empty()>
                        <p style="margin: 0.35rem 0 0; font-weight: 600; color: var(--brand-dark);">
                            {move || format!("Location: {}", selected_location_name.get())}
                        </p>
                    </Show>
                </div>
                <div style="font-size: 1.5rem; font-weight: 700; color: var(--brand-dark);">
                    {move || format!("{} {:.2}", CURRENCY, total_cents() as f64 / 100.0)}
                </div>
            </div>

            <Show when=move || status.get().is_some()>
                <div style="padding: 0.875rem 1rem; background: #ecfdf5; border: 1px solid #10b981; color: #065f46; border-radius: var(--radius-md);">
                    {move || status.get().unwrap_or_default()}
                </div>
            </Show>
            <Show when=move || last_sale.get().is_some()>
                <div style="display: flex; align-items: center; justify-content: space-between; gap: 1rem; padding: 0.75rem 1rem; background: var(--bg-surface); border: 1px solid var(--border-subtle); border-radius: var(--radius-md);">
                    <span style="font-weight: 600;">
                        {move || last_sale.get().map(|sale| format!("Receipt {}", sale.receipt_number)).unwrap_or_default()}
                    </span>
                    <a
                        href=move || last_sale.get().map(|sale| format!("/transactions/{}/receipt?print=1", sale.id)).unwrap_or_default()
                        target="_blank"
                        rel="noopener"
                        style="display: inline-block; padding: 0.55rem 1rem; background: var(--brand-primary); color: white; border-radius: var(--radius-md); text-decoration: none; font-weight: 600;"
                    >
                        "Print Receipt"
                    </a>
                </div>
            </Show>
            <Show when=move || error.get().is_some()>
                <div style="padding: 0.875rem 1rem; background: #fef2f2; border: 1px solid #ef4444; color: #991b1b; border-radius: var(--radius-md);">
                    {move || error.get().unwrap_or_default()}
                </div>
            </Show>
            <Show when=move || {
                stock_attempted.get()
                    && !stock_loaded.get()
                    && !selected_location.get().is_empty()
            }>
                <div style="padding: 0.875rem 1rem; background: #fffbeb; border: 1px solid #f59e0b; color: #92400e; border-radius: var(--radius-md);">
                    "Location stock could not be loaded. You can still record sales; the server will validate stock at checkout."
                </div>
            </Show>

            <div style="display: grid; grid-template-columns: repeat(auto-fit, minmax(340px, 1fr)); gap: 1.5rem; align-items: start;">
                <div style=card_style>
                    <div style="display: flex; align-items: center; justify-content: space-between; gap: 1rem; margin-bottom: 1rem;">
                        <h2 style="font-size: 1.15rem; font-weight: 600; margin: 0;">"Products"</h2>
                        <input
                            type="search"
                            placeholder="Search products..."
                            prop:value=search
                            on:input=move |ev| set_search.set(event_target_value(&ev))
                            style="max-width: 260px;"
                        />
                    </div>

                    <Show when=move || products.get().is_empty()>
                        <p style="color: var(--text-muted);">"No products available yet."</p>
                    </Show>

                    <div style="display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 0.75rem;">
                        <For
                            each=filtered_products
                            key=|product| product.id
                            children=move |product| {
                                let product_for_click = product.clone();
                                let product_id = product.id;
                                let product_type = product.product_type.clone();
                                let disabled_type = product_type.clone();
                                view! {
                                    <button
                                        on:click=move |_| add_to_cart(product_for_click.clone())
                                        disabled=move || disabled_type != ProductType::Service && available_count(product_id) == 0
                                        class="tile-btn"
                                        style="text-align: left; padding: 1rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-page); cursor: pointer; display: flex; flex-direction: column; gap: 0.35rem;"
                                    >
                                        <span style="font-weight: 600; color: var(--text-heading);">{product.name.clone()}</span>
                                        <span style="font-size: 0.85rem; color: var(--text-muted);">{product.description.clone()}</span>
                                        <span style="font-weight: 700; color: var(--brand-primary);">
                                            {format!("{} {:.2}", CURRENCY, product.price_cents as f64 / 100.0)}
                                        </span>
                                        <span style="font-size: 0.8rem; color: var(--text-muted);">
                                            {move || if product_type == ProductType::Service {
                                                "Service".to_string()
                                            } else if !stock_attempted.get() {
                                                "Checking stock…".to_string()
                                            } else if !stock_loaded.get() {
                                                // available_count falls back to i64::MAX so sales
                                                // are not blocked; never print that sentinel.
                                                "Stock unavailable".to_string()
                                            } else {
                                                format!("{} available here", available_count(product_id))
                                            }}
                                        </span>
                                    </button>
                                }
                            }
                        />
                    </div>
                </div>

                <div style=card_style>
                    <h2 style="font-size: 1.15rem; font-weight: 600; margin: 0 0 1rem;">"Current Sale"</h2>

                    <label style="display: block; font-weight: 500; margin-bottom: 0.35rem;">"Customer (optional)"</label>
                    <select
                        style="width: 100%; margin-bottom: 1rem;"
                        prop:value=selected_customer
                        on:change=move |ev| set_selected_customer.set(event_target_value(&ev))
                    >
                        <option value="">"Walk-in customer"</option>
                        <For
                            each=move || customers.get()
                            key=|customer| customer.id
                            children=move |customer| view! {
                                <option value=customer.id.to_string()>
                                    {format!("{} {}", customer.first_name, customer.last_name)}
                                </option>
                            }
                        />
                    </select>

                    <Show when=move || cart.get().is_empty()>
                        <p style="color: var(--text-muted); padding: 1rem 0;">"Tap a product to add it to the sale."</p>
                    </Show>

                    <div style="display: flex; flex-direction: column; gap: 0.75rem;">
                        <For
                            each=move || cart.get()
                            key=|item| item.product_id
                            children=move |item| {
                                let product_id = item.product_id;
                                let line_total = item.unit_price_cents * item.quantity;
                                let name = item.name.clone();
                                let quantity = item.quantity;
                                let unit_price = item.unit_price_cents;
                                view! {
                                    <div style="display: flex; align-items: center; gap: 0.5rem; padding-bottom: 0.75rem; border-bottom: 1px solid var(--border-subtle);">
                                        <div style="flex: 1;">
                                            <div style="font-weight: 600;">{name}</div>
                                            <div style="font-size: 0.85rem; color: var(--text-muted);">
                                                {format!("{} {:.2} each", CURRENCY, unit_price as f64 / 100.0)}
                                            </div>
                                        </div>
                                        <button on:click=move |_| change_quantity(product_id, -1) style="width: 28px; height: 28px; border-radius: 6px; border: 1px solid var(--border-subtle); background: var(--bg-page); cursor: pointer;">"−"</button>
                                        <span style="min-width: 1.5rem; text-align: center;">{quantity}</span>
                                        <button on:click=move |_| change_quantity(product_id, 1) style="width: 28px; height: 28px; border-radius: 6px; border: 1px solid var(--border-subtle); background: var(--bg-page); cursor: pointer;">"+"</button>
                                        <div style="min-width: 80px; text-align: right; font-weight: 600;">
                                            {format!("{} {:.2}", CURRENCY, line_total as f64 / 100.0)}
                                        </div>
                                        <button on:click=move |_| remove_item(product_id) style="background: none; border: none; color: #ef4444; cursor: pointer;">"×"</button>
                                    </div>
                                }
                            }
                        />
                    </div>

                    <div style="display: flex; justify-content: space-between; align-items: center; margin-top: 1.25rem; font-size: 1.2rem; font-weight: 700;">
                        <span>"Total"</span>
                        <span>{move || format!("{} {:.2}", CURRENCY, total_cents() as f64 / 100.0)}</span>
                    </div>

                    <div style="display: flex; gap: 0.75rem; align-items: flex-end; margin-top: 1rem; flex-wrap: wrap;">
                        <div style="display: flex; flex-direction: column; gap: 0.35rem; flex: 1; min-width: 140px;">
                            <label style="font-size: 0.85rem; color: var(--text-muted);">"Payment method"</label>
                            <select
                                on:change=move |ev| set_payment_method.set(event_target_value(&ev))
                                prop:value=move || payment_method.get()
                                style="padding: 0.6rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md);"
                            >
                                <For each=move || payment_methods.get() key=|method| method.code.clone() children=move |method| {
                                    let code = method.code.clone();
                                    let label = method.name.clone();
                                    view! { <option value=code>{label}</option> }
                                }/>
                            </select>
                        </div>
                        <div style="display: flex; flex-direction: column; gap: 0.35rem; flex: 1; min-width: 140px;">
                            <label style="font-size: 0.85rem; color: var(--text-muted);">{format!("Tendered ({})", CURRENCY)}</label>
                            <input
                                type="number"
                                step="0.01"
                                placeholder="Exact"
                                prop:value=move || tendered.get()
                                on:input=move |ev| set_tendered.set(event_target_value(&ev))
                                style="padding: 0.6rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md);"
                            />
                        </div>
                        <div style="display: flex; flex-direction: column; gap: 0.35rem; min-width: 120px;">
                            <label style="font-size: 0.85rem; color: var(--text-muted);">"Change"</label>
                            <span style="font-weight: 600; padding: 0.6rem 0;">
                                {move || {
                                    let total = total_cents();
                                    let paid: i64 = tendered
                                        .get()
                                        .trim()
                                        .parse::<f64>()
                                        .map(|value| (value * 100.0).round() as i64)
                                        .unwrap_or(0);
                                    let change = (paid - total).max(0);
                                    format!("{} {:.2}", CURRENCY, change as f64 / 100.0)
                                }}
                            </span>
                        </div>
                    </div>

                    <button
                        on:click=complete_sale
                        disabled=move || submitting.get() || cart.get().is_empty()
                        style="width: 100%; margin-top: 1rem; padding: 0.9rem 1.25rem; background: var(--brand-primary); color: white; border: none; border-radius: var(--radius-md); font-weight: 700; cursor: pointer;"
                    >
                        {move || if submitting.get() { "Saving..." } else { "Complete Sale" }}
                    </button>
                </div>
            </div>

            <div style=card_style>
                <h2 style="font-size: 1.15rem; font-weight: 600; margin: 0 0 1rem;">"Recent Sales for Today"</h2>
                <Show when=move || recent.get().is_empty()>
                    <p style="color: var(--text-muted);">"No sales recorded today."</p>
                </Show>
                <div style="overflow-x: auto;">
                    <table style="width: 100%; border-collapse: collapse;">
                        <thead>
                            <tr style="background-color: var(--bg-subtle); text-align: left;">
                                <th style="padding: 0.65rem 0.75rem; border-bottom: 1px solid var(--border-subtle);">"Receipt #"</th>
                                <th style="padding: 0.65rem 0.75rem; border-bottom: 1px solid var(--border-subtle);">"Time"</th>
                                <th style="padding: 0.65rem 0.75rem; border-bottom: 1px solid var(--border-subtle); text-align: right;">"Total"</th>
                            </tr>
                        </thead>
                        <tbody>
                            <For
                                each=paged_recent
                                key=|sale| sale.id
                                children=move |sale| view! {
                                    <tr style="border-bottom: 1px solid var(--border-subtle);">
                                        <td style="padding: 0.65rem 0.75rem; font-weight: 600;">{sale.receipt_number.clone()}</td>
                                        <td style="padding: 0.65rem 0.75rem; color: var(--text-muted);">{sale.date_and_time.format("%H:%M").to_string()}</td>
                                        <td style="padding: 0.65rem 0.75rem; text-align: right; font-weight: 600;">{format!("{} {:.2}", CURRENCY, sale.total_resolved as f64 / 100.0)}</td>
                                    </tr>
                                }
                            />
                        </tbody>
                    </table>
                </div>
                <div style="display: flex; align-items: center; justify-content: flex-end; gap: 0.75rem; margin-top: 1rem;">
                    <span style="color: var(--text-muted); font-size: 0.9rem;">
                        {move || format!("Page {} of {}", recent_page.get().clamp(1, recent_pages()), recent_pages())}
                    </span>
                    <button
                        on:click=prev_click
                        disabled=move || !can_prev()
                        style="padding: 0.45rem 0.85rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-page); font-weight: 600; cursor: pointer;"
                    >
                        "Previous"
                    </button>
                    <button
                        on:click=next_click
                        disabled=move || !can_next()
                        style="padding: 0.45rem 0.85rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-page); font-weight: 600; cursor: pointer;"
                    >
                        "Next"
                    </button>
                </div>
            </div>

            {move || {
                if !session_ready.get() {
                    view! {
                        <div style="position: fixed; inset: 0; background: var(--bg-page); z-index: 2000; display: flex; align-items: center; justify-content: center; color: var(--text-muted);">
                            "Loading session..."
                        </div>
                    }.into_view()
                } else if selected_location.get().is_empty() {
                    view! {
                        <div style="position: fixed; inset: 0; background: rgba(15, 23, 42, 0.45); z-index: 2000; display: flex; align-items: center; justify-content: center; padding: 2rem; overflow: auto;">
                            <div style="width: 100%; max-width: 720px; background: var(--bg-surface); border-radius: var(--radius-lg); padding: 2rem; box-shadow: 0 20px 45px rgba(15, 23, 42, 0.25);">
                                <h2 style="margin: 0 0 0.25rem; font-size: 1.5rem; color: var(--text-heading);">
                                    "Choose your location"
                                </h2>
                                <p style="margin: 0 0 1.5rem; color: var(--text-muted);">
                                    "You will sell from this store for the rest of the session. Sign in again to change it."
                                </p>
                                <Show when=move || locations_loading.get()>
                                    <p style="color: var(--text-muted);">"Loading locations..."</p>
                                </Show>
                                <Show when=move || locations_error.get().is_some()>
                                    <div style="padding: 0.75rem 1rem; background: #fef2f2; border: 1px solid #ef4444; color: #991b1b; border-radius: var(--radius-md); margin-bottom: 1rem;">
                                        {move || locations_error.get().unwrap_or_default()}
                                    </div>
                                    <button
                                        on:click=move |_| set_locations_refresh.update(|n| *n += 1)
                                        style="padding: 0.55rem 1rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-page); font-weight: 600; cursor: pointer;"
                                    >
                                        "Retry"
                                    </button>
                                </Show>
                                <Show when=move || {
                                    !locations_loading.get()
                                        && locations_error.get().is_none()
                                        && locations.get().is_empty()
                                }>
                                    <p style="color: var(--text-muted);">
                                        "No active locations are available. Ask an administrator to set one up."
                                    </p>
                                </Show>
                                <div style="display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 0.75rem; margin-top: 1rem;">
                                    <For
                                        each=move || locations.get()
                                        key=|location| location.id
                                        children=move |location| {
                                            let name = location.name.clone();
                                            let select_id = location.id.to_string();
                                            let select_name = name.clone();
                                            let details = if location.address.trim().is_empty() {
                                                format!("{} · {}", location.code, location.location_type)
                                            } else {
                                                format!(
                                                    "{} · {} · {}",
                                                    location.code,
                                                    location.location_type,
                                                    location.address.trim()
                                                )
                                            };
                                            view! {
                                                <button
                                                    on:click=move |_| {
                                                        session_storage_set("pos_location_id", &select_id);
                                                        session_storage_set("pos_location_name", &select_name);
                                                        set_selected_location.set(select_id.clone());
                                                        set_selected_location_name.set(select_name.clone());
                                                        set_error.set(None);
                                                    }
                                                    class="tile-btn"
                                                    style="text-align: left; padding: 1rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-page); cursor: pointer;"
                                                >
                                                    <div style="font-weight: 700; color: var(--text-heading);">
                                                        {name.clone()}
                                                    </div>
                                                    <div style="color: var(--text-muted); font-size: 0.85rem; margin-top: 0.25rem;">
                                                        {details.clone()}
                                                    </div>
                                                </button>
                                            }
                                        }
                                    />
                                </div>
                            </div>
                        </div>
                    }.into_view()
                } else {
                    ().into_view()
                }
            }}
        </div>
    }
}
