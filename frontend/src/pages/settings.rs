use leptos::*;
use shared::models::{ShopSettings, UploadResponse};
use web_sys::{Event, HtmlInputElement, FormData};

#[cfg(target_arch = "wasm32")]
use gloo_net::http::Request;
#[cfg(target_arch = "wasm32")]
use web_sys::wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn SettingsPage() -> impl IntoView {
    let (shop_name, set_shop_name) = create_signal(String::new());
    let (receipt_tagline, set_receipt_tagline) = create_signal(String::new());
    let (shop_logo_url, set_shop_logo_url) = create_signal(None::<String>);
    let (loading, set_loading) = create_signal(false);
    let (message, set_message) = create_signal(String::new());

    // Fetch existing settings on load
    create_effect(move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            spawn_local(async move {
                let token = web_sys::window().unwrap().local_storage().unwrap().unwrap().get_item("jwt_token").unwrap().unwrap_or_default();
                if let Ok(res) = Request::get("/api/settings")
                    .header("Authorization", &format!("Bearer {}", token))
                    .send().await {
                    if let Ok(data) = res.json::<ShopSettings>().await {
                        set_shop_name.set(data.shop_name);
                        set_receipt_tagline.set(data.receipt_tagline);
                        set_shop_logo_url.set(data.shop_logo_url);
                    }
                }
            });
        }
    });

    #[allow(unused_variables)]
    let on_file_change = move |ev: Event| {
        #[cfg(target_arch = "wasm32")]
        {
            let input = ev.target().unwrap().unchecked_into::<HtmlInputElement>();
            if let Some(files) = input.files() {
                if let Some(file) = files.get(0) {
                    set_loading.set(true);
                    set_message.set("Uploading logo...".to_string());
                    
                    spawn_local(async move {
                        let form_data = FormData::new().unwrap();
                        form_data.append_with_blob("file", &file).unwrap();
                        
                        let token = web_sys::window().unwrap().local_storage().unwrap().unwrap().get_item("jwt_token").unwrap().unwrap_or_default();
                        
                        // The macro `reqwest::Request::post` does not natively support FormData bodies in current binding without complex config via `reqwest::Client`.
                        // We'll use the browser's native `fetch` API directly for multipart/form-data.
                        let mut opts = web_sys::RequestInit::new();
                        opts.set_method("POST");
                        opts.set_body(&form_data);
                        
                        let headers = web_sys::Headers::new().unwrap();
                        headers.set("Authorization", &format!("Bearer {}", token)).unwrap();
                        opts.set_headers(&headers);
                        
                        let request = web_sys::Request::new_with_str_and_init("/api/upload", &opts).unwrap();
                        let window = web_sys::window().unwrap();
                        let resp_value = wasm_bindgen_futures::JsFuture::from(window.fetch_with_request(&request)).await.unwrap();
                        let resp: web_sys::Response = resp_value.dyn_into().unwrap();
                        
                        if resp.ok() {
                            let json = wasm_bindgen_futures::JsFuture::from(resp.json().unwrap()).await.unwrap();
                            let upload_res: UploadResponse = serde_wasm_bindgen::from_value(json).unwrap();
                            set_shop_logo_url.set(Some(upload_res.url));
                            set_message.set("Logo uploaded successfully!".to_string());
                        } else {
                            set_message.set("Failed to upload logo.".to_string());
                        }
                        set_loading.set(false);
                    });
                }
            }
        }
    };

    #[allow(unused_variables)]
    let save_settings = move |ev: leptos::ev::SubmitEvent| {
        #[cfg(target_arch = "wasm32")]
        {
            ev.prevent_default();
            set_loading.set(true);
            set_message.set("Saving...".to_string());

            let payload = ShopSettings {
                shop_name: shop_name.get_untracked(),
                receipt_tagline: receipt_tagline.get_untracked(),
                shop_logo_url: shop_logo_url.get_untracked(),
            };

            spawn_local(async move {
                let token = web_sys::window().unwrap().local_storage().unwrap().unwrap().get_item("jwt_token").unwrap().unwrap_or_default();
                
                let payload_str = serde_json::to_string(&payload).unwrap();
                
                if let Ok(res) = Request::put("/api/settings")
                    .header("Authorization", &format!("Bearer {}", token))
                    .header("Content-Type", "application/json")
                    .body(payload_str).unwrap()
                    .send().await {
                    if res.status() == 200 {
                        set_message.set("Settings saved successfully!".to_string());
                    } else {
                        set_message.set("Failed to save settings.".to_string());
                    }
                } else {
                     set_message.set("Network error.".to_string());
                }
                set_loading.set(false);
            });
        }
    };

    view! {
        <div style="max-width: 600px; margin: 0 auto;">
            <div style="margin-bottom: 2rem;">
                <h1 style="font-size: 2rem; font-weight: 700; color: var(--text-heading);">"Shop Settings"</h1>
                <p style="color: var(--text-muted); margin-top: 0.5rem;">"Configure your global shop parameters."</p>
            </div>

            <div style="background: var(--bg-surface); padding: 2rem; border-radius: var(--radius-lg); border: 1px solid var(--border-subtle);">
                <form on:submit=save_settings style="display: flex; flex-direction: column; gap: 1.5rem;">
                    
                    <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                        <label style="font-weight: 500;">"Shop Name"</label>
                        <input 
                            type="text" 
                            prop:value=shop_name
                            on:input=move |ev| set_shop_name.set(event_target_value(&ev))
                            required
                            style="padding: 0.75rem; border-radius: var(--radius-md); border: 1px solid var(--border-subtle); background: var(--bg-base);"
                        />
                    </div>

                    <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                        <label style="font-weight: 500;">"Receipt Tagline"</label>
                        <textarea 
                            prop:value=receipt_tagline
                            on:input=move |ev| set_receipt_tagline.set(event_target_value(&ev))
                            rows="2"
                            style="padding: 0.75rem; border-radius: var(--radius-md); border: 1px solid var(--border-subtle); background: var(--bg-base); resize: vertical;"
                        ></textarea>
                    </div>

                    <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                        <label style="font-weight: 500;">"Shop Logo"</label>
                        <div style="display: flex; align-items: center; gap: 1rem;">
                            {move || shop_logo_url.get().map(|url| view! {
                                <img src=url style="max-width: 100px; max-height: 100px; object-fit: contain; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: white; padding: 0.25rem;" />
                            })}
                            <input 
                                type="file" 
                                accept="image/*"
                                on:change=on_file_change
                            />
                        </div>
                    </div>

                    {move || {
                        let msg = message.get();
                        if !msg.is_empty() {
                            let color = if msg.contains("successfully") { "var(--brand-primary)" } else { "red" };
                            Some(view! { <div style=format!("color: {}; font-weight: 500;", color)>{msg}</div> })
                        } else {
                            None
                        }
                    }}

                    <div style="margin-top: 1rem; border-top: 1px solid var(--border-subtle); padding-top: 1.5rem; display: flex; justify-content: flex-end;">
                        <button 
                            type="submit" 
                            class="btn-primary"
                            disabled=move || loading.get()
                            style="padding: 0.75rem 1.5rem; background-color: var(--brand-primary); color: white; border-radius: var(--radius-md); border: none; font-weight: 600; cursor: pointer;"
                            style:opacity=move || if loading.get() { "0.5" } else { "1.0" }
                        >
                            {move || if loading.get() { "Processing..." } else { "Save Settings" }}
                        </button>
                    </div>
                </form>
            </div>
        </div>
    }
}
