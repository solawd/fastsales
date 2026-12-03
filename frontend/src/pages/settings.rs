use chrono::NaiveDate;
use leptos::*;
use shared::models::BusinessSettings;

use crate::utils::{DEFAULT_BUSINESS_NAME, DEFAULT_RECEIPT_FAREWELL_MESSAGE};

#[cfg(target_arch = "wasm32")]
use gloo_net::http::Request;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn SettingsPage() -> impl IntoView {
    let (business_name, set_business_name) = create_signal(DEFAULT_BUSINESS_NAME.to_string());
    let (farewell, set_farewell) = create_signal(DEFAULT_RECEIPT_FAREWELL_MESSAGE.to_string());
    let (loading, set_loading) = create_signal(true);
    let (saving, set_saving) = create_signal(false);
    let (message, set_message) = create_signal(Option::<String>::None);
    let (error, set_error) = create_signal(Option::<String>::None);
    let (tin, set_tin) = create_signal(String::new());
    let (vat_number, set_vat_number) = create_signal(String::new());
    let (address, set_address) = create_signal(String::new());
    let (phone, set_phone) = create_signal(String::new());
    let (email, set_email) = create_signal(String::new());
    let (timezone, set_timezone) = create_signal("Africa/Accra".to_string());
    let (tax_enabled, set_tax_enabled) = create_signal(false);
    let (tax_enabled_from, set_tax_enabled_from) = create_signal(Option::<NaiveDate>::None);

    create_effect(move |_| {
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let token = window()
                .local_storage()
                .ok()
                .flatten()
                .and_then(|storage| storage.get_item("jwt_token").ok().flatten())
                .unwrap_or_default();
            if let Ok(res) = Request::get("/api/settings")
                .header("Authorization", &format!("Bearer {}", token))
                .send()
                .await
            {
                if let Ok(settings) = res.json::<BusinessSettings>().await {
                    set_business_name.set(settings.business_name);
                    set_farewell.set(settings.receipt_farewell_message);
                    set_tin.set(settings.tin);
                    set_vat_number.set(settings.vat_number);
                    set_address.set(settings.address);
                    set_phone.set(settings.phone);
                    set_email.set(settings.email);
                    set_timezone.set(settings.timezone);
                    set_tax_enabled.set(settings.tax_enabled);
                    set_tax_enabled_from.set(settings.tax_enabled_from);
                }
            }
            set_loading.set(false);
        });
    });

    let save = move |_| {
        let input = BusinessSettings {
            business_name: business_name.get(),
            receipt_farewell_message: farewell.get(),
            tin: tin.get(),
            vat_number: vat_number.get(),
            address: address.get(),
            phone: phone.get(),
            email: email.get(),
            timezone: timezone.get(),
            tax_enabled: tax_enabled.get(),
            tax_enabled_from: tax_enabled_from.get(),
        };
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let token = window()
                .local_storage()
                .ok()
                .flatten()
                .and_then(|storage| storage.get_item("jwt_token").ok().flatten())
                .unwrap_or_default();
            set_saving.set(true);
            set_error.set(None);
            set_message.set(None);
            let result = Request::put("/api/settings")
                .header("Authorization", &format!("Bearer {}", token))
                .header("Content-Type", "application/json")
                .body(serde_json::to_string(&input).unwrap_or_default())
                .unwrap()
                .send()
                .await;
            match result {
                Ok(res) if res.ok() => {
                    if let Ok(settings) = res.json::<BusinessSettings>().await {
                        set_business_name.set(settings.business_name);
                        set_farewell.set(settings.receipt_farewell_message);
                        set_tin.set(settings.tin);
                        set_vat_number.set(settings.vat_number);
                        set_address.set(settings.address);
                        set_phone.set(settings.phone);
                        set_email.set(settings.email);
                        set_timezone.set(settings.timezone);
                        set_tax_enabled.set(settings.tax_enabled);
                        set_tax_enabled_from.set(settings.tax_enabled_from);
                    }
                    set_message.set(Some("Settings saved. New receipts will use these values.".to_string()));
                }
                Ok(res) => set_error.set(Some(format!("Could not save settings (HTTP {}).", res.status()))),
                Err(_) => set_error.set(Some("Network error while saving settings.".to_string())),
            }
            set_saving.set(false);
        });
    };

    let restore_defaults = move |_| {
        set_business_name.set(DEFAULT_BUSINESS_NAME.to_string());
        set_farewell.set(DEFAULT_RECEIPT_FAREWELL_MESSAGE.to_string());
        set_message.set(None);
        set_error.set(None);
    };

    let field_style = "display: flex; flex-direction: column; gap: 0.5rem;";
    let input_style = "padding: 0.75rem; border: 1px solid var(--border-subtle); border-radius: var(--radius-md);";

    view! {
        <div style="max-width: 720px;">
            <div style="margin-bottom: 2rem;">
                <h1 style="font-size: 2rem; font-weight: 700; color: var(--text-heading); margin: 0;">"Settings"</h1>
                <p style="color: var(--text-muted); margin: 0.25rem 0 0;">"Business details printed on customer receipts"</p>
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

            <div style="background: var(--bg-surface); padding: 2rem; border-radius: var(--radius-lg); border: 1px solid var(--border-subtle); display: flex; flex-direction: column; gap: 1.5rem;">
                <Show when=move || loading.get()>
                    <p style="color: var(--text-muted); margin: 0;">"Loading settings..."</p>
                </Show>
                <div style=field_style>
                    <label style="font-weight: 500;">"Name of Business"</label>
                    <input
                        type="text"
                        style=input_style
                        placeholder=DEFAULT_BUSINESS_NAME
                        prop:value=move || business_name.get()
                        on:input=move |ev| set_business_name.set(event_target_value(&ev))
                    />
                    <span style="font-size: 0.85rem; color: var(--text-muted);">
                        {format!("Printed as the receipt heading. Default: {}", DEFAULT_BUSINESS_NAME)}
                    </span>
                </div>

                <div style=field_style>
                    <label style="font-weight: 500;">"Receipt Farewell Message"</label>
                    <textarea
                        rows="3"
                        style=input_style
                        placeholder=DEFAULT_RECEIPT_FAREWELL_MESSAGE
                        prop:value=move || farewell.get()
                        on:input=move |ev| set_farewell.set(event_target_value(&ev))
                    ></textarea>
                    <span style="font-size: 0.85rem; color: var(--text-muted);">
                        {format!("Printed at the bottom of the receipt. Default: {}", DEFAULT_RECEIPT_FAREWELL_MESSAGE)}
                    </span>
                </div>

                <div style=field_style>
                    <label style="font-weight: 500;">"Taxation"</label>
                    <label style="display: flex; align-items: center; gap: 0.5rem; font-size: 0.95rem;">
                        <input
                            type="checkbox"
                            prop:checked=move || tax_enabled.get()
                            on:change=move |ev| set_tax_enabled.set(event_target_checked(&ev))
                        />
                        "Enable Taxation"
                    </label>
                    <span style="font-size: 0.85rem; color: var(--text-muted);">
                        "When enabled, sales are broken down into net revenue and the configured levies. Enabling requires a TIN and VAT number; it cannot be switched off again once enabled, so a VAT-registered period is never restated."
                    </span>
                    <Show when=move || tax_enabled_from.get().is_some()>
                        <span style="font-size: 0.85rem; color: var(--text-muted);">
                            {move || format!("Taxes have been applied since {}.", tax_enabled_from.get().map(|date| date.to_string()).unwrap_or_default())}
                        </span>
                    </Show>
                </div>

                <div style="display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 1rem;">
                    <div style=field_style>
                        <label style="font-weight: 500;">"TIN"</label>
                        <input
                            type="text"
                            style=input_style
                            prop:value=move || tin.get()
                            on:input=move |ev| set_tin.set(event_target_value(&ev))
                        />
                    </div>
                    <div style=field_style>
                        <label style="font-weight: 500;">"VAT Number"</label>
                        <input
                            type="text"
                            style=input_style
                            prop:value=move || vat_number.get()
                            on:input=move |ev| set_vat_number.set(event_target_value(&ev))
                        />
                    </div>
                    <div style=field_style>
                        <label style="font-weight: 500;">"Phone"</label>
                        <input
                            type="text"
                            style=input_style
                            prop:value=move || phone.get()
                            on:input=move |ev| set_phone.set(event_target_value(&ev))
                        />
                    </div>
                    <div style=field_style>
                        <label style="font-weight: 500;">"Email"</label>
                        <input
                            type="text"
                            style=input_style
                            prop:value=move || email.get()
                            on:input=move |ev| set_email.set(event_target_value(&ev))
                        />
                    </div>
                    <div style=field_style>
                        <label style="font-weight: 500;">"Timezone"</label>
                        <input
                            type="text"
                            style=input_style
                            placeholder="Africa/Accra"
                            prop:value=move || timezone.get()
                            on:input=move |ev| set_timezone.set(event_target_value(&ev))
                        />
                        <span style="font-size: 0.85rem; color: var(--text-muted);">
                            "Sales post to the ledger on the local date."
                        </span>
                    </div>
                </div>

                <div style=field_style>
                    <label style="font-weight: 500;">"Address"</label>
                    <textarea
                        rows="2"
                        style=input_style
                        prop:value=move || address.get()
                        on:input=move |ev| set_address.set(event_target_value(&ev))
                    ></textarea>
                </div>

                <div style="display: flex; gap: 0.75rem; flex-wrap: wrap;">
                    <button
                        on:click=save
                        disabled=move || saving.get() || loading.get()
                        style="padding: 0.75rem 1.5rem; background-color: var(--brand-primary); color: white; border-radius: var(--radius-md); border: none; font-weight: 600; cursor: pointer;"
                    >
                        {move || if saving.get() { "Saving..." } else { "Save Settings" }}
                    </button>
                    <button
                        on:click=restore_defaults
                        disabled=move || saving.get() || loading.get()
                        style="padding: 0.75rem 1.5rem; background: var(--bg-subtle); color: var(--text-heading); border: 1px solid var(--border-subtle); border-radius: var(--radius-md); font-weight: 600; cursor: pointer;"
                    >
                        "Restore Defaults"
                    </button>
                </div>
            </div>
        </div>
    }
}
