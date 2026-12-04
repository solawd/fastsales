use leptos::*;
use shared::models::Location;

#[cfg(target_arch = "wasm32")]
use gloo_net::http::Request;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

/// Store picker shared by the dashboard, the sales reports page and the
/// transactions list. Renders nothing when the viewer cannot read locations,
/// because `/api/locations` is an admin-only endpoint.
#[component]
pub fn LocationFilter(
    selected: RwSignal<String>,
    /// Optional hook for callers that do not re-fetch reactively.
    #[prop(optional)]
    on_change: Option<Callback<String>>,
) -> impl IntoView {
    let (locations, set_locations) = create_signal(Vec::<Location>::new());
    let (visible, set_visible) = create_signal(false);

    create_effect(move |_| {
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let token = web_sys::window()
                .and_then(|w| w.local_storage().ok().flatten())
                .and_then(|s| s.get_item("jwt_token").ok().flatten())
                .unwrap_or_default();

            let Ok(resp) = Request::get("/api/locations")
                .header("Authorization", &format!("Bearer {}", token))
                .send()
                .await
            else {
                return;
            };
            if !resp.ok() {
                return;
            }
            if let Ok(mut data) = resp.json::<Vec<Location>>().await {
                data.sort_by_key(|l| l.name.to_lowercase());
                set_locations.set(data);
                set_visible.set(true);
            }
        });
    });

    view! {
        <div style=move || {
            if visible.get() { "min-width: 220px;" } else { "display: none;" }
        }>
            <label style="display: block; margin-bottom: 0.5rem; color: var(--text-muted); font-size: 0.9rem;">
                "Store"
            </label>
            <select
                on:change=move |ev| {
                    let value = event_target_value(&ev);
                    selected.set(value.clone());
                    if let Some(handler) = &on_change {
                        handler.call(value);
                    }
                }
                style="width: 100%; padding: 0.5rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-surface); color: var(--text-main);"
            >
                <option value="" selected=move || selected.get().is_empty()>
                    "All stores"
                </option>
                {move || {
                    locations
                        .get()
                        .into_iter()
                        .map(|loc| {
                            let option_value = loc.id.to_string();
                            let label = if loc.is_active {
                                loc.name.clone()
                            } else {
                                format!("{} (inactive)", loc.name)
                            };
                            let matches = option_value.clone();
                            view! {
                                <option
                                    value=option_value
                                    selected=move || selected.get() == matches
                                >
                                    {label}
                                </option>
                            }
                        })
                        .collect::<Vec<_>>()
                }}
            </select>
        </div>
    }
}

/// Appends the store filter to an existing query string. An empty selection
/// (All stores) must not send `location_id=` at all: the backend parses it as a
/// UUID and an empty value fails deserialization.
pub fn push_location_param(query: &mut String, location_id: &str) {
    if location_id.is_empty() {
        return;
    }
    if !query.is_empty() && !query.ends_with('&') {
        query.push('&');
    }
    query.push_str(&format!("location_id={}", location_id));
}
