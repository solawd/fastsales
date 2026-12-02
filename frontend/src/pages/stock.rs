use leptos::*;
use leptos_router::{A, use_location};
use shared::models::{Location, Product, ProductType, StockLevel, StockMovement};
use uuid::Uuid;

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
async fn api_call(
    method: &str,
    url: &str,
    body: Option<serde_json::Value>,
) -> Result<String, String> {
    let token = auth_token();
    let request = match method {
        "POST" => Request::post(url),
        "PUT" => Request::put(url),
        "DELETE" => Request::delete(url),
        _ => Request::get(url),
    }
    .header("Authorization", &format!("Bearer {}", token));
    let request = if let Some(value) = body {
        request
            .header("Content-Type", "application/json")
            .body(value.to_string())
            .map_err(|_| "Could not encode request".to_string())?
    } else {
        request
            .build()
            .map_err(|_| "Could not build request".to_string())?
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
    } else if status == 409 {
        Err("Conflict: not enough stock or the record is still in use.".to_string())
    } else if text.trim().is_empty() {
        Err(format!("Request failed (HTTP {status})"))
    } else {
        Err(format!("Request failed (HTTP {status}): {text}"))
    }
}

#[derive(Clone)]
struct LineDraft {
    id: usize,
    product_id: RwSignal<String>,
    quantity: RwSignal<String>,
}

#[component]
pub fn StockPage() -> impl IntoView {
    let location = use_location();
    let active_tab = create_memo(move |_| {
        let path = location.pathname.get();
        match path.trim_start_matches("/stock").trim_start_matches('/') {
            "levels" => "levels",
            "transfers" => "transfers",
            "movements" => "movements",
            _ => "locations",
        }
        .to_string()
    });

    let (locations, set_locations) = create_signal(Vec::<Location>::new());
    let active_locations = move || {
        locations
            .get()
            .into_iter()
            .filter(|location| location.is_active)
            .collect::<Vec<_>>()
    };
    let (products, set_products) = create_signal(Vec::<Product>::new());
    let physical_products = move || {
        products
            .get()
            .into_iter()
            .filter(|product| product.product_type == ProductType::PhysicalGood)
            .collect::<Vec<_>>()
    };
    let (levels, set_levels) = create_signal(Vec::<StockLevel>::new());
    let (movements, set_movements) = create_signal(Vec::<StockMovement>::new());
    let (error, set_error) = create_signal(Option::<String>::None);
    let (message, set_message) = create_signal(Option::<String>::None);
    let (loading, set_loading) = create_signal(false);

    let load_locations = move || {
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            match api_call("GET", "/api/locations", None).await {
                Ok(text) => {
                    if let Ok(data) = serde_json::from_str::<Vec<Location>>(&text) {
                        set_locations.set(data);
                    }
                }
                Err(err) => set_error.set(Some(err)),
            }
        });
    };

    let load_products = move || {
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            match api_call("GET", "/api/products?limit=500", None).await {
                Ok(text) => {
                    if let Ok(data) = serde_json::from_str::<Vec<Product>>(&text) {
                        set_products.set(data);
                    }
                }
                Err(err) => set_error.set(Some(err)),
            }
        });
    };

    let selected_location = create_rw_signal(String::new());
    let level_search = create_rw_signal(String::new());
    let load_levels = move || {
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let mut params = Vec::new();
            let location_id = selected_location.get();
            if !location_id.is_empty() {
                params.push(format!("location_id={location_id}"));
            }
            let search = level_search.get();
            if !search.trim().is_empty() {
                params.push(format!("search={}", encode(&search)));
            }
            let url = if params.is_empty() {
                "/api/stock".to_string()
            } else {
                format!("/api/stock?{}", params.join("&"))
            };
            set_loading.set(true);
            match api_call("GET", &url, None).await {
                Ok(text) => {
                    if let Ok(data) = serde_json::from_str::<Vec<StockLevel>>(&text) {
                        set_levels.set(data);
                    }
                }
                Err(err) => set_error.set(Some(err)),
            }
            set_loading.set(false);
        });
    };

    let movement_type = create_rw_signal(String::new());
    let movement_location = create_rw_signal(String::new());
    let movement_start = create_rw_signal(String::new());
    let movement_end = create_rw_signal(String::new());
    let movement_page = create_rw_signal(1i64);
    let load_movements = move || {
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let mut params = vec![
                format!("page={}", movement_page.get()),
                "limit=10".to_string(),
            ];
            if !movement_type.get().is_empty() {
                params.push(format!("movement_type={}", movement_type.get()));
            }
            if !movement_location.get().is_empty() {
                params.push(format!("location_id={}", movement_location.get()));
            }
            if !movement_start.get().is_empty() {
                params.push(format!("start_date={}", movement_start.get()));
            }
            if !movement_end.get().is_empty() {
                params.push(format!("end_date={}", movement_end.get()));
            }
            set_loading.set(true);
            match api_call("GET", &format!("/api/stock/movements?{}", params.join("&")), None).await {
                Ok(text) => {
                    if let Ok(data) = serde_json::from_str::<Vec<StockMovement>>(&text) {
                        set_movements.set(data);
                    }
                }
                Err(err) => set_error.set(Some(err)),
            }
            set_loading.set(false);
        });
    };

    create_effect(move |_| {
        load_locations();
        load_products();
    });

    create_effect(move |_| match active_tab.get().as_str() {
        "levels" => load_levels(),
        "transfers" => load_levels(),
        "movements" => load_movements(),
        _ => {}
    });

    let editing_id = create_rw_signal(Option::<Uuid>::None);
    let form_open = create_rw_signal(false);
    let form_name = create_rw_signal(String::new());
    let form_code = create_rw_signal(String::new());
    let form_type = create_rw_signal("shop".to_string());
    let form_address = create_rw_signal(String::new());
    let form_active = create_rw_signal(true);

    let reset_location_form = move || {
        editing_id.set(None);
        form_open.set(false);
        form_name.set(String::new());
        form_code.set(String::new());
        form_type.set("shop".to_string());
        form_address.set(String::new());
        form_active.set(true);
    };

    let start_new_location = move |_| {
        reset_location_form();
        form_open.set(true);
    };

    let save_location = move |_| {
        let name = form_name.get();
        let code = form_code.get();
        if name.trim().is_empty() || code.trim().is_empty() {
            set_error.set(Some("Location name and code are required.".to_string()));
            return;
        }
        let payload = serde_json::json!({
            "name": name,
            "code": code,
            "location_type": form_type.get(),
            "address": form_address.get(),
            "is_active": form_active.get(),
        });
        let id = editing_id.get();
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let (method, url) = match id {
                Some(id) => ("PUT", format!("/api/locations/{id}")),
                None => ("POST", "/api/locations".to_string()),
            };
            set_error.set(None);
            match api_call(method, &url, Some(payload)).await {
                Ok(_) => {
                    set_message.set(Some("Location saved.".to_string()));
                    reset_location_form();
                    load_locations();
                }
                Err(err) => set_error.set(Some(err)),
            }
        });
    };

    let edit_location = move |location: Location| {
        editing_id.set(Some(location.id));
        form_name.set(location.name);
        form_code.set(location.code);
        form_type.set(location.location_type.as_str().to_string());
        form_address.set(location.address);
        form_active.set(location.is_active);
        form_open.set(true);
    };

    let deactivate_location = move |id: Uuid| {
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            set_error.set(None);
            match api_call("DELETE", &format!("/api/locations/{id}"), None).await {
                Ok(_) => {
                    set_message.set(Some("Location deactivated.".to_string()));
                    load_locations();
                }
                Err(err) => set_error.set(Some(err)),
            }
        });
    };

    let next_line_id = create_rw_signal(1usize);
    let make_line = move || {
        let id = next_line_id.get_untracked();
        next_line_id.set(id + 1);
        LineDraft {
            id,
            product_id: create_rw_signal(String::new()),
            quantity: create_rw_signal("1".to_string()),
        }
    };

    let adjustment_lines = create_rw_signal(vec![make_line()]);
    let adjustment_location = create_rw_signal(String::new());
    let adjustment_direction = create_rw_signal("increase".to_string());
    let adjustment_reason = create_rw_signal(String::new());

    let add_adjustment_line = move |_| {
        let line = make_line();
        adjustment_lines.update(|lines| lines.push(line));
    };

    let submit_adjustment = move |_| {
        let location_id = adjustment_location.get();
        let reason = adjustment_reason.get();
        if location_id.is_empty() || reason.trim().is_empty() {
            set_error.set(Some("Select a location and enter a reason.".to_string()));
            return;
        }
        let mut items = Vec::new();
        for line in adjustment_lines.get() {
            let product_id = line.product_id.get();
            let quantity = line.quantity.get().parse::<i64>().unwrap_or(0);
            if product_id.is_empty() {
                continue;
            }
            let Ok(product_id) = Uuid::parse_str(&product_id) else {
                set_error.set(Some("Invalid product selection.".to_string()));
                return;
            };
            if quantity <= 0 {
                set_error.set(Some("Quantities must be greater than zero.".to_string()));
                return;
            }
            items.push(serde_json::json!({ "product_id": product_id, "quantity": quantity }));
        }
        if items.is_empty() {
            set_error.set(Some("Add at least one product line.".to_string()));
            return;
        }
        let payload = serde_json::json!({
            "location_id": location_id,
            "direction": adjustment_direction.get(),
            "reason": reason,
            "items": items,
        });
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            set_error.set(None);
            match api_call("POST", "/api/stock/adjustments", Some(payload)).await {
                Ok(_) => {
                    set_message.set(Some("Stock adjustment recorded.".to_string()));
                    adjustment_reason.set(String::new());
                    let line = make_line();
                    adjustment_lines.set(vec![line]);
                    load_levels();
                }
                Err(err) => set_error.set(Some(err)),
            }
        });
    };

    let transfer_lines = create_rw_signal(vec![make_line()]);
    let transfer_from = create_rw_signal(String::new());
    let transfer_to = create_rw_signal(String::new());
    let transfer_reason = create_rw_signal(String::new());

    let add_transfer_line = move |_| {
        let line = make_line();
        transfer_lines.update(|lines| lines.push(line));
    };

    let submit_transfer = move |_| {
        let from = transfer_from.get();
        let to = transfer_to.get();
        let reason = transfer_reason.get();
        if from.is_empty() || to.is_empty() || from == to || reason.trim().is_empty() {
            set_error.set(Some(
                "Choose two different locations and enter a reason.".to_string(),
            ));
            return;
        }
        let mut items = Vec::new();
        for line in transfer_lines.get() {
            let product_id = line.product_id.get();
            let quantity = line.quantity.get().parse::<i64>().unwrap_or(0);
            if product_id.is_empty() {
                continue;
            }
            let Ok(product_id) = Uuid::parse_str(&product_id) else {
                set_error.set(Some("Invalid product selection.".to_string()));
                return;
            };
            if quantity <= 0 {
                set_error.set(Some("Quantities must be greater than zero.".to_string()));
                return;
            }
            items.push(serde_json::json!({ "product_id": product_id, "quantity": quantity }));
        }
        if items.is_empty() {
            set_error.set(Some("Add at least one product line.".to_string()));
            return;
        }
        let payload = serde_json::json!({
            "from_location_id": from,
            "to_location_id": to,
            "reason": reason,
            "items": items,
        });
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            set_error.set(None);
            match api_call("POST", "/api/stock/transfers", Some(payload)).await {
                Ok(_) => {
                    set_message.set(Some("Transfer completed.".to_string()));
                    transfer_reason.set(String::new());
                    let line = make_line();
                    transfer_lines.set(vec![line]);
                    load_levels();
                }
                Err(err) => set_error.set(Some(err)),
            }
        });
    };

    let tab_style = "padding: 0.65rem 1.1rem; border-radius: var(--radius-md); text-decoration: none; font-weight: 600; border: 1px solid var(--border-subtle);";
    let field_style = "display: flex; flex-direction: column; gap: 0.45rem;";
    let card_style = "background: var(--bg-surface); padding: 1.25rem; border-radius: var(--radius-lg); border: 1px solid var(--border-subtle); margin-bottom: 1.5rem;";
    let button_style = "padding: 0.6rem 1rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-surface); font-weight: 600; cursor: pointer;";
    let primary_style = "padding: 0.75rem 1.5rem; background-color: var(--brand-primary); color: white; border-radius: var(--radius-md); border: none; font-weight: 600; cursor: pointer;";

    view! {
        <div>
            <div style="margin-bottom: 1.5rem;">
                <h1 style="font-size: 2rem; font-weight: 700; color: var(--text-heading); margin: 0;">"Stock Management"</h1>
                <p style="color: var(--text-muted); margin: 0.25rem 0 0;">"Locations, stock levels, transfers and movement history"</p>
            </div>

            <div style="display: flex; gap: 0.75rem; flex-wrap: wrap; margin-bottom: 1.5rem;">
                <A href="/stock/locations" attr:style=move || format!("{tab_style} background: {}; color: {};", if active_tab.get() == "locations" { "var(--brand-primary)" } else { "var(--bg-surface)" }, if active_tab.get() == "locations" { "white" } else { "var(--text-heading)" })>"Locations"</A>
                <A href="/stock/levels" attr:style=move || format!("{tab_style} background: {}; color: {};", if active_tab.get() == "levels" { "var(--brand-primary)" } else { "var(--bg-surface)" }, if active_tab.get() == "levels" { "white" } else { "var(--text-heading)" })>"Stock Levels"</A>
                <A href="/stock/transfers" attr:style=move || format!("{tab_style} background: {}; color: {};", if active_tab.get() == "transfers" { "var(--brand-primary)" } else { "var(--bg-surface)" }, if active_tab.get() == "transfers" { "white" } else { "var(--text-heading)" })>"Transfers"</A>
                <A href="/stock/movements" attr:style=move || format!("{tab_style} background: {}; color: {};", if active_tab.get() == "movements" { "var(--brand-primary)" } else { "var(--bg-surface)" }, if active_tab.get() == "movements" { "white" } else { "var(--text-heading)" })>"Stock Movements"</A>
            </div>

            <Show when=move || error.get().is_some()>
                <div style="padding: 0.875rem 1rem; margin-bottom: 1rem; background: #fef2f2; border: 1px solid #ef4444; color: #991b1b; border-radius: var(--radius-md);">
                    {move || error.get().unwrap_or_default()}
                </div>
            </Show>
            <Show when=move || message.get().is_some()>
                <div style="padding: 0.875rem 1rem; margin-bottom: 1rem; background: #ecfdf5; border: 1px solid #10b981; color: #065f46; border-radius: var(--radius-md);">
                    {move || message.get().unwrap_or_default()}
                </div>
            </Show>

            <Show when=move || active_tab.get() == "locations">
                <div>
                    <div style="display: flex; justify-content: flex-end; margin-bottom: 1rem;">
                        <button on:click=start_new_location style=primary_style>"New Location"</button>
                    </div>

                    <Show when=move || form_open.get()>
                        <div style=card_style>
                            <h2 style="margin-top: 0; font-size: 1.2rem;">{move || if editing_id.get().is_some() { "Edit Location" } else { "New Location" }}</h2>
                            <div style="display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 1rem;">
                                <div style=field_style>
                                    <label>"Name"</label>
                                    <input type="text" prop:value=move || form_name.get() on:input=move |ev| form_name.set(event_target_value(&ev)) />
                                </div>
                                <div style=field_style>
                                    <label>"Code"</label>
                                    <input type="text" prop:value=move || form_code.get() on:input=move |ev| form_code.set(event_target_value(&ev)) />
                                </div>
                                <div style=field_style>
                                    <label>"Type"</label>
                                    <select prop:value=move || form_type.get() on:change=move |ev| form_type.set(event_target_value(&ev))>
                                        <option value="shop">"Shop"</option>
                                        <option value="warehouse">"Warehouse"</option>
                                    </select>
                                </div>
                                <div style=field_style>
                                    <label>"Address"</label>
                                    <input type="text" prop:value=move || form_address.get() on:input=move |ev| form_address.set(event_target_value(&ev)) />
                                </div>
                                <div style=field_style>
                                    <label>"Active"</label>
                                    <input type="checkbox" prop:checked=move || form_active.get() on:change=move |ev| form_active.set(event_target_checked(&ev)) />
                                </div>
                            </div>
                            <div style="display: flex; gap: 0.75rem; margin-top: 1rem;">
                                <button on:click=save_location style=primary_style>"Save"</button>
                                <button on:click=move |_| reset_location_form() style=button_style>"Cancel"</button>
                            </div>
                        </div>
                    </Show>

                    <div style="overflow-x: auto; background: var(--bg-surface); border-radius: var(--radius-lg); border: 1px solid var(--border-subtle);">
                        <table style="width: 100%; border-collapse: collapse;">
                            <thead>
                                <tr style="background-color: var(--bg-subtle); text-align: left;">
                                    <th style="padding: 0.85rem 1rem;">"Name"</th>
                                    <th style="padding: 0.85rem 1rem;">"Code"</th>
                                    <th style="padding: 0.85rem 1rem;">"Type"</th>
                                    <th style="padding: 0.85rem 1rem;">"Address"</th>
                                    <th style="padding: 0.85rem 1rem;">"Status"</th>
                                    <th style="padding: 0.85rem 1rem;">"Actions"</th>
                                </tr>
                            </thead>
                            <tbody>
                                <Show when=move || locations.get().is_empty()>
                                    <tr><td colspan="6" style="padding: 1.25rem; color: var(--text-muted);">"No locations yet."</td></tr>
                                </Show>
                                <For
                                    each=move || locations.get()
                                    key=|location| (location.id, location.name.clone(), location.code.clone(), location.address.clone(), location.is_active, location.location_type.as_str())
                                    children=move |location| {
                                        let id = location.id;
                                        let is_active = location.is_active;
                                        let edit_value = location.clone();
                                        view! {
                                            <tr style="border-bottom: 1px solid var(--border-subtle);">
                                                <td style="padding: 0.85rem 1rem; font-weight: 600;">{location.name.clone()}</td>
                                                <td style="padding: 0.85rem 1rem;">{location.code.clone()}</td>
                                                <td style="padding: 0.85rem 1rem;">{location.location_type.to_string()}</td>
                                                <td style="padding: 0.85rem 1rem;">{location.address.clone()}</td>
                                                <td style="padding: 0.85rem 1rem;">{if is_active { "Active" } else { "Inactive" }}</td>
                                                <td style="padding: 0.85rem 1rem; display: flex; gap: 0.5rem;">
                                                    <button style=button_style on:click=move |_| edit_location(edit_value.clone())>"Edit"</button>
                                                    <Show when=move || is_active>
                                                        <button style=button_style on:click=move |_| deactivate_location(id)>"Deactivate"</button>
                                                    </Show>
                                                </td>
                                            </tr>
                                        }
                                    }
                                />
                            </tbody>
                        </table>
                    </div>
                </div>
            </Show>

            <Show when=move || active_tab.get() == "levels">
                <div>
                    <div style=card_style>
                        <div style="display: flex; gap: 1rem; align-items: flex-end; flex-wrap: wrap;">
                            <div style=field_style>
                                <label>"Location"</label>
                                <select prop:value=move || selected_location.get() on:change=move |ev| { selected_location.set(event_target_value(&ev)); load_levels(); }>
                                    <option value="">"All locations"</option>
                                    <For each=move || locations.get() key=|location| (location.id, location.name.clone(), location.is_active) children=move |location| {
                                        let id = location.id.to_string();
                                        view! { <option value=id>{location.name.clone()}</option> }
                                    }/>
                                </select>
                            </div>
                            <div style=field_style>
                                <label>"Search product"</label>
                                <input type="text" prop:value=move || level_search.get() on:input=move |ev| level_search.set(event_target_value(&ev)) />
                            </div>
                            <button style=primary_style on:click=move |_| load_levels()>"Refresh"</button>
                        </div>
                    </div>

                    <div style=card_style>
                        <h2 style="margin-top: 0; font-size: 1.2rem;">"Adjust Stock"</h2>
                        <div style="display: flex; gap: 1rem; flex-wrap: wrap; margin-bottom: 1rem;">
                            <div style=field_style>
                                <label>"Location"</label>
                                <select prop:value=move || adjustment_location.get() on:change=move |ev| adjustment_location.set(event_target_value(&ev))>
                                    <option value="">"Select location"</option>
                                    <For each=active_locations key=|location| (location.id, location.name.clone(), location.is_active) children=move |location| {
                                        let id = location.id.to_string();
                                        view! { <option value=id>{location.name.clone()}</option> }
                                    }/>
                                </select>
                            </div>
                            <div style=field_style>
                                <label>"Direction"</label>
                                <select prop:value=move || adjustment_direction.get() on:change=move |ev| adjustment_direction.set(event_target_value(&ev))>
                                    <option value="increase">"Increase"</option>
                                    <option value="decrease">"Decrease"</option>
                                </select>
                            </div>
                            <div style=field_style attr:style="flex: 1; min-width: 220px;">
                                <label>"Reason"</label>
                                <input type="text" prop:value=move || adjustment_reason.get() on:input=move |ev| adjustment_reason.set(event_target_value(&ev)) />
                            </div>
                        </div>
                        <For
                            each=move || adjustment_lines.get()
                            key=|line| line.id
                            children=move |line| {
                                let remove = move |_| adjustment_lines.update(|lines| lines.retain(|item| item.id != line.id));
                                view! {
                                    <div style="display: flex; gap: 0.75rem; margin-bottom: 0.75rem; align-items: center; flex-wrap: wrap;">
                                        <select style="min-width: 240px;" prop:value=move || line.product_id.get() on:change=move |ev| line.product_id.set(event_target_value(&ev))>
                                            <option value="">"Select product"</option>
                                            <For each=physical_products key=|product| (product.id, product.name.clone()) children=move |product| {
                                                let id = product.id.to_string();
                                                view! { <option value=id>{product.name.clone()}</option> }
                                            }/>
                                        </select>
                                        <input type="number" min="1" style="width: 110px;" prop:value=move || line.quantity.get() on:input=move |ev| line.quantity.set(event_target_value(&ev)) />
                                        <button style=button_style on:click=remove>"Remove"</button>
                                    </div>
                                }
                            }
                        />
                        <div style="display: flex; gap: 0.75rem; margin-top: 1rem;">
                            <button style=button_style on:click=add_adjustment_line>"Add line"</button>
                            <button style=primary_style on:click=submit_adjustment>"Record Adjustment"</button>
                        </div>
                    </div>

                    <div style="overflow-x: auto; background: var(--bg-surface); border-radius: var(--radius-lg); border: 1px solid var(--border-subtle);">
                        <table style="width: 100%; border-collapse: collapse;">
                            <thead>
                                <tr style="background-color: var(--bg-subtle); text-align: left;">
                                    <th style="padding: 0.85rem 1rem;">"Location"</th>
                                    <th style="padding: 0.85rem 1rem;">"Product"</th>
                                    <th style="padding: 0.85rem 1rem;">"Type"</th>
                                    <th style="padding: 0.85rem 1rem;">"At Location"</th>
                                    <th style="padding: 0.85rem 1rem;">"Total"</th>
                                </tr>
                            </thead>
                            <tbody>
                                <Show when=move || loading.get() && levels.get().is_empty()>
                                    <tr><td colspan="5" style="padding: 1.25rem; color: var(--text-muted);">"Loading stock..."</td></tr>
                                </Show>
                                <Show when=move || !loading.get() && levels.get().is_empty()>
                                    <tr><td colspan="5" style="padding: 1.25rem; color: var(--text-muted);">"No stock levels found."</td></tr>
                                </Show>
                                <For each=move || levels.get() key=|level| (level.location_id, level.product_id, level.quantity, level.total_stock) children=move |level| {
                                    view! {
                                        <tr style="border-bottom: 1px solid var(--border-subtle);">
                                            <td style="padding: 0.85rem 1rem;">{level.location_name}</td>
                                            <td style="padding: 0.85rem 1rem; font-weight: 600;">{level.product_name}</td>
                                            <td style="padding: 0.85rem 1rem;">{level.product_type.to_string()}</td>
                                            <td style="padding: 0.85rem 1rem;">{level.quantity}</td>
                                            <td style="padding: 0.85rem 1rem;">{level.total_stock}</td>
                                        </tr>
                                    }
                                }/>
                            </tbody>
                        </table>
                    </div>
                </div>
            </Show>

            <Show when=move || active_tab.get() == "transfers">
                <div style=card_style>
                    <h2 style="margin-top: 0; font-size: 1.2rem;">"Move Stock"</h2>
                    <div style="display: flex; gap: 1rem; flex-wrap: wrap; margin-bottom: 1rem;">
                        <div style=field_style>
                            <label>"From"</label>
                            <select prop:value=move || transfer_from.get() on:change=move |ev| transfer_from.set(event_target_value(&ev))>
                                <option value="">"Select source"</option>
                                <For each=active_locations key=|location| (location.id, location.name.clone(), location.is_active) children=move |location| {
                                    let id = location.id.to_string();
                                    view! { <option value=id>{location.name.clone()}</option> }
                                }/>
                            </select>
                        </div>
                        <div style=field_style>
                            <label>"To"</label>
                            <select prop:value=move || transfer_to.get() on:change=move |ev| transfer_to.set(event_target_value(&ev))>
                                <option value="">"Select destination"</option>
                                <For each=active_locations key=|location| (location.id, location.name.clone(), location.is_active) children=move |location| {
                                    let id = location.id.to_string();
                                    view! { <option value=id>{location.name.clone()}</option> }
                                }/>
                            </select>
                        </div>
                        <div style=field_style attr:style="flex: 1; min-width: 220px;">
                            <label>"Reason"</label>
                            <input type="text" prop:value=move || transfer_reason.get() on:input=move |ev| transfer_reason.set(event_target_value(&ev)) />
                        </div>
                    </div>
                    <For
                        each=move || transfer_lines.get()
                        key=|line| line.id
                        children=move |line| {
                            let remove = move |_| transfer_lines.update(|lines| lines.retain(|item| item.id != line.id));
                            view! {
                                <div style="display: flex; gap: 0.75rem; margin-bottom: 0.75rem; align-items: center; flex-wrap: wrap;">
                                    <select style="min-width: 240px;" prop:value=move || line.product_id.get() on:change=move |ev| line.product_id.set(event_target_value(&ev))>
                                        <option value="">"Select product"</option>
                                        <For each=physical_products key=|product| (product.id, product.name.clone()) children=move |product| {
                                            let id = product.id.to_string();
                                            view! { <option value=id>{product.name.clone()}</option> }
                                        }/>
                                    </select>
                                    <input type="number" min="1" style="width: 110px;" prop:value=move || line.quantity.get() on:input=move |ev| line.quantity.set(event_target_value(&ev)) />
                                    <button style=button_style on:click=remove>"Remove"</button>
                                </div>
                            }
                        }
                    />
                    <div style="display: flex; gap: 0.75rem; margin-top: 1rem;">
                        <button style=button_style on:click=add_transfer_line>"Add line"</button>
                        <button style=primary_style on:click=submit_transfer>"Transfer Stock"</button>
                    </div>
                </div>
            </Show>

            <Show when=move || active_tab.get() == "movements">
                <div>
                    <div style=card_style>
                        <div style="display: flex; gap: 1rem; align-items: flex-end; flex-wrap: wrap;">
                            <div style=field_style>
                                <label>"Type"</label>
                                <select prop:value=move || movement_type.get() on:change=move |ev| movement_type.set(event_target_value(&ev))>
                                    <option value="">"All types"</option>
                                    <option value="initial">"Initial"</option>
                                    <option value="adjust_increase">"Adjust increase"</option>
                                    <option value="adjust_decrease">"Adjust decrease"</option>
                                    <option value="transfer">"Transfer"</option>
                                    <option value="sale">"Sale"</option>
                                    <option value="sale_void">"Sale void"</option>
                                </select>
                            </div>
                            <div style=field_style>
                                <label>"Location"</label>
                                <select prop:value=move || movement_location.get() on:change=move |ev| movement_location.set(event_target_value(&ev))>
                                    <option value="">"All locations"</option>
                                    <For each=move || locations.get() key=|location| (location.id, location.name.clone(), location.is_active) children=move |location| {
                                        let id = location.id.to_string();
                                        view! { <option value=id>{location.name.clone()}</option> }
                                    }/>
                                </select>
                            </div>
                            <div style=field_style>
                                <label>"Start Date"</label>
                                <input type="date" prop:value=move || movement_start.get() on:input=move |ev| movement_start.set(event_target_value(&ev)) />
                            </div>
                            <div style=field_style>
                                <label>"End Date"</label>
                                <input type="date" prop:value=move || movement_end.get() on:input=move |ev| movement_end.set(event_target_value(&ev)) />
                            </div>
                            <button style=primary_style on:click=move |_| { movement_page.set(1); load_movements(); }>"Filter"</button>
                        </div>
                    </div>

                    <div style="overflow-x: auto; background: var(--bg-surface); border-radius: var(--radius-lg); border: 1px solid var(--border-subtle);">
                        <table style="width: 100%; border-collapse: collapse;">
                            <thead>
                                <tr style="background-color: var(--bg-subtle); text-align: left;">
                                    <th style="padding: 0.85rem 1rem;">"Date"</th>
                                    <th style="padding: 0.85rem 1rem;">"Type"</th>
                                    <th style="padding: 0.85rem 1rem;">"From → To"</th>
                                    <th style="padding: 0.85rem 1rem;">"Reason"</th>
                                    <th style="padding: 0.85rem 1rem;">"Actor"</th>
                                    <th style="padding: 0.85rem 1rem;">"Items"</th>
                                </tr>
                            </thead>
                            <tbody>
                                <Show when=move || loading.get() && movements.get().is_empty()>
                                    <tr><td colspan="6" style="padding: 1.25rem; color: var(--text-muted);">"Loading movements..."</td></tr>
                                </Show>
                                <Show when=move || !loading.get() && movements.get().is_empty()>
                                    <tr><td colspan="6" style="padding: 1.25rem; color: var(--text-muted);">"No movements match these filters."</td></tr>
                                </Show>
                                <For each=move || movements.get() key=|movement| movement.id children=move |movement| {
                                    let route = match (movement.from_location_name.clone(), movement.to_location_name.clone()) {
                                        (Some(from), Some(to)) => format!("{from} → {to}"),
                                        (Some(from), None) => from,
                                        (None, Some(to)) => format!("→ {to}"),
                                        (None, None) => "—".to_string(),
                                    };
                                    let items = movement.items.iter().map(|item| format!("{} × {}", item.product_name, item.quantity)).collect::<Vec<_>>().join(", ");
                                    view! {
                                        <tr style="border-bottom: 1px solid var(--border-subtle);">
                                            <td style="padding: 0.85rem 1rem;">{movement.created_at.format("%Y-%m-%d %H:%M").to_string()}</td>
                                            <td style="padding: 0.85rem 1rem; font-weight: 600;">{movement.movement_type.clone()}</td>
                                            <td style="padding: 0.85rem 1rem;">{route}</td>
                                            <td style="padding: 0.85rem 1rem;">{movement.reason.clone()}</td>
                                            <td style="padding: 0.85rem 1rem;">{movement.performed_by_name.clone()}</td>
                                            <td style="padding: 0.85rem 1rem;">{items}</td>
                                        </tr>
                                    }
                                }/>
                            </tbody>
                        </table>
                    </div>

                    <div style="display: flex; align-items: center; justify-content: flex-end; gap: 1rem; margin-top: 1rem;">
                        <span style="color: var(--text-muted);">{move || format!("Page {}", movement_page.get())}</span>
                        <button style=button_style disabled=move || movement_page.get() <= 1 on:click=move |_| { let next = (movement_page.get() - 1).max(1); movement_page.set(next); load_movements(); }>"Previous"</button>
                        <button style=button_style disabled=move || movements.get().len() < 10 on:click=move |_| { movement_page.update(|page| *page += 1); load_movements(); }>"Next"</button>
                    </div>
                </div>
            </Show>
        </div>
    }
}

fn encode(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char)
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}
