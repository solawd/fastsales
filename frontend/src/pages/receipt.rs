use leptos::*;
use leptos_router::{A, use_params_map};
use shared::models::{BusinessSettings, Sale};

use crate::utils::{CURRENCY, DEFAULT_BUSINESS_NAME, DEFAULT_RECEIPT_FAREWELL_MESSAGE};

#[cfg(target_arch = "wasm32")]
use gloo_net::http::Request;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn ReceiptPage() -> impl IntoView {
    let params = use_params_map();
    let id = move || params.get().get("id").cloned().unwrap_or_default();
    let (sale, set_sale) = create_signal(Option::<Sale>::None);
    let (business_settings, set_business_settings) = create_signal(BusinessSettings {
        business_name: DEFAULT_BUSINESS_NAME.to_string(),
        receipt_farewell_message: DEFAULT_RECEIPT_FAREWELL_MESSAGE.to_string(),
        ..BusinessSettings::default()
    });
    let (error, set_error) = create_signal(Option::<String>::None);

    create_effect(move |_| {
        let sale_id = id();
        if sale_id.is_empty() {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let token = window()
                .local_storage()
                .ok()
                .flatten()
                .and_then(|s| s.get_item("jwt_token").ok().flatten())
                .unwrap_or_default();
            if token.is_empty() {
                set_error.set(Some("Please sign in to view this receipt.".to_string()));
                return;
            }

            if let Ok(res) = Request::get("/api/settings")
                .header("Authorization", &format!("Bearer {}", token))
                .send()
                .await
            {
                if let Ok(settings) = res.json::<BusinessSettings>().await {
                    set_business_settings.set(settings);
                }
            }

            match Request::get(&format!("/api/sales_transactions/{}", sale_id))
                .header("Authorization", &format!("Bearer {}", token))
                .send()
                .await
            {
                Ok(res) if res.ok() => match res.json::<Sale>().await {
                    Ok(data) => {
                        set_sale.set(Some(data));
                        let should_print = window()
                            .location()
                            .search()
                            .ok()
                            .map(|search| search.contains("print=1"))
                            .unwrap_or(false);
                        if should_print {
                            set_timeout(
                                move || {
                                    let _ = window().print();
                                },
                                std::time::Duration::from_millis(500),
                            );
                        }
                    }
                    Err(_) => set_error.set(Some("Could not read the transaction.".to_string())),
                },
                Ok(res) if res.status() == 401 => {
                    set_error.set(Some("Please sign in to view this receipt.".to_string()))
                }
                Ok(res) if res.status() == 403 => {
                    set_error.set(Some("You cannot view this receipt.".to_string()))
                }
                Ok(res) => set_error.set(Some(format!("Could not load receipt (HTTP {}).", res.status()))),
                Err(_) => set_error.set(Some("Network error while loading the receipt.".to_string())),
            }
        });
    });

    let subtotal = move || {
        sale.get()
            .map(|sale| sale.sale_items.iter().map(|item| item.total_cents).sum::<i64>())
            .unwrap_or(0)
    };

    let line_total = |total: i64, quantity: i64| {
        if quantity > 0 {
            total as f64 / 100.0
        } else {
            0.0
        }
    };

    let print_style = "
        @media print {
            .no-print { display: none !important; }
            body { background: #fff !important; margin: 0; }
            .receipt-sheet { box-shadow: none !important; border: none !important; margin: 0 !important; }
        }
        @page { size: 80mm auto; margin: 4mm; }
    ";

    view! {
        <div style="min-height: 100vh; display: flex; flex-direction: column; align-items: center; background: #f3f4f6; padding: 2rem 1rem;">
            <style>{print_style}</style>

            <div class="no-print" style="width: 100%; max-width: 380px; display: flex; justify-content: space-between; align-items: center; margin-bottom: 1rem;">
                <A href="/transactions" attr:style="color: var(--text-muted); text-decoration: none;">"← Back to Transactions"</A>
                <button
                    on:click=move |_| {
                        let _ = window().print();
                    }
                    style="padding: 0.6rem 1.1rem; background: var(--brand-primary); color: white; border: none; border-radius: var(--radius-md); font-weight: 600; cursor: pointer;"
                >
                    "Print Receipt"
                </button>
            </div>

            <Show when=move || error.get().is_some()>
                <div class="no-print" style="max-width: 380px; padding: 1rem; background: #fef2f2; border: 1px solid #ef4444; color: #991b1b; border-radius: var(--radius-md);">
                    {move || error.get().unwrap_or_default()}
                </div>
            </Show>

            <Show when=move || sale.get().is_none() && error.get().is_none()>
                <p style="color: var(--text-muted);">"Loading receipt..."</p>
            </Show>

            {move || match sale.get() {
                Some(s) => {
                    let receipt_number = s.receipt_number.clone();
                    let date = s.date_and_time.format("%Y-%m-%d %H:%M").to_string();
                    let cashier = s.staff_name.clone().unwrap_or_else(|| "—".to_string());
                    let customer = s.customer_name.clone().unwrap_or_else(|| "Walk-in customer".to_string());
                    let branch = s.company_branch.clone();
                    let channel = s.sales_channel.to_string();
                    let discount = s.discount;
                    let total = s.total_cents;
                    let paid = s.total_resolved;
                    let invoice_number = s.invoice_number.clone();
                    let tax_total: i64 = s.sale_items.iter().map(|item| item.tax_cents).sum();
                    let net_total: i64 = s.sale_items.iter().map(|item| item.net_cents).sum();
                    let taxes = s.taxes.clone();
                    let payments = s.payments.clone();
                    let is_voided = s.status == shared::models::SaleStatus::Voided;
                    let items = s.sale_items.clone();

                    view! {
                        <div class="receipt-sheet" style="width: 80mm; max-width: 100%; background: white; padding: 1.25rem; border: 1px solid #e5e7eb; box-shadow: 0 10px 25px rgba(0,0,0,0.08); font-family: 'Courier New', monospace; color: #111;">
                            <div style="text-align: center; margin-bottom: 0.75rem;">
                                <div style="font-size: 1.15rem; font-weight: 700; letter-spacing: 0.04em;">
                                    {move || business_settings.get().business_name}
                                </div>
                                <div style="font-size: 0.75rem; color: #555;">{branch.clone()}</div>
                                {move || {
                                    let settings = business_settings.get();
                                    let mut lines: Vec<String> = Vec::new();
                                    if !settings.address.trim().is_empty() {
                                        lines.push(settings.address.clone());
                                    }
                                    let contact = format!("{} {}", settings.phone, settings.email);
                                    if !contact.trim().is_empty() {
                                        lines.push(contact.trim().to_string());
                                    }
                                    if settings.tax_enabled {
                                        if !settings.tin.trim().is_empty() {
                                            lines.push(format!("TIN: {}", settings.tin));
                                        }
                                        if !settings.vat_number.trim().is_empty() {
                                            lines.push(format!("VAT No: {}", settings.vat_number));
                                        }
                                    }
                                    lines.into_iter().map(|line| view! {
                                        <div style="font-size: 0.7rem; color: #555;">{line}</div>
                                    }).collect_view()
                                }}
                            </div>

                            <div style="border-top: 1px dashed #999; border-bottom: 1px dashed #999; padding: 0.5rem 0; font-size: 0.75rem; display: flex; flex-direction: column; gap: 0.2rem;">
                                <div style="display: flex; justify-content: space-between;"><span>"Receipt #"</span><span style="font-weight: 700;">{receipt_number}</span></div>
                                <div style="display: flex; justify-content: space-between;"><span>"Date"</span><span>{date}</span></div>
                                <div style="display: flex; justify-content: space-between;"><span>"Served by"</span><span>{cashier}</span></div>
                                <div style="display: flex; justify-content: space-between;"><span>"Customer"</span><span>{customer}</span></div>
                                <div style="display: flex; justify-content: space-between;"><span>"Channel"</span><span>{channel}</span></div>
                                {(!invoice_number.is_empty()).then(|| view! {
                                    <div style="display: flex; justify-content: space-between;"><span>"Invoice #"</span><span style="font-weight: 700;">{invoice_number.clone()}</span></div>
                                })}
                                {is_voided.then(|| view! {
                                    <div style="text-align: center; font-weight: 700; color: #b91c1c; padding-top: 0.25rem;">"*** VOIDED ***"</div>
                                })}
                            </div>

                            <table style="width: 100%; border-collapse: collapse; margin: 0.6rem 0; font-size: 0.75rem;">
                                <thead>
                                    <tr style="border-bottom: 1px dashed #999;">
                                        <th style="text-align: left; padding: 0.3rem 0;">"Item"</th>
                                        <th style="text-align: center; padding: 0.3rem 0;">"Qty"</th>
                                        <th style="text-align: right; padding: 0.3rem 0;">"Amount"</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    <For
                                        each=move || items.clone()
                                        key=|item| item.id
                                        children=move |item| {
                                            let name = item.product_name.clone().unwrap_or_else(|| item.product_id.to_string());
                                            let qty = item.quantity;
                                            let amount = line_total(item.total_cents, qty);
                                            view! {
                                                <tr>
                                                    <td style="padding: 0.3rem 0;">{name}</td>
                                                    <td style="padding: 0.3rem 0; text-align: center;">{qty}</td>
                                                    <td style="padding: 0.3rem 0; text-align: right;">{format!("{:.2}", amount)}</td>
                                                </tr>
                                            }
                                        }
                                    />
                                </tbody>
                            </table>

                            <div style="border-top: 1px dashed #999; padding-top: 0.5rem; font-size: 0.8rem; display: flex; flex-direction: column; gap: 0.25rem;">
                                <div style="display: flex; justify-content: space-between;"><span>"Subtotal"</span><span>{move || format!("{} {:.2}", CURRENCY, subtotal() as f64 / 100.0)}</span></div>
                                <div style="display: flex; justify-content: space-between;"><span>"Discount"</span><span>{format!("{} {:.2}", CURRENCY, discount as f64 / 100.0)}</span></div>
                                {(tax_total > 0).then(|| view! {
                                    <>
                                        <div style="display: flex; justify-content: space-between;"><span>"Taxable value"</span><span>{format!("{} {:.2}", CURRENCY, net_total as f64 / 100.0)}</span></div>
                                        {taxes.iter().map(|tax| {
                                            let label = tax.component_name.clone();
                                            let amount = tax.amount_cents as f64 / 100.0;
                                            view! {
                                                <div style="display: flex; justify-content: space-between;">
                                                    <span>{label}</span><span>{format!("{} {:.2}", CURRENCY, amount)}</span>
                                                </div>
                                            }
                                        }).collect_view()}
                                    </>
                                })}
                                <div style="display: flex; justify-content: space-between; font-size: 1rem; font-weight: 700; margin-top: 0.25rem;"><span>"TOTAL"</span><span>{format!("{} {:.2}", CURRENCY, total as f64 / 100.0)}</span></div>
                                {payments.iter().map(|payment| {
                                    let label = payment.method_name.clone();
                                    let amount = payment.amount_cents as f64 / 100.0;
                                    view! {
                                        <div style="display: flex; justify-content: space-between;">
                                            <span>{label}</span><span>{format!("{} {:.2}", CURRENCY, amount)}</span>
                                        </div>
                                    }
                                }).collect_view()}
                                {(paid < total).then(|| view! {
                                    <div style="display: flex; justify-content: space-between; color: #b45309;">
                                        <span>"Balance due"</span><span>{format!("{} {:.2}", CURRENCY, (total - paid) as f64 / 100.0)}</span>
                                    </div>
                                })}
                            </div>

                            <div style="text-align: center; margin-top: 1rem; font-size: 0.75rem; color: #555;">
                                <div>{move || business_settings.get().receipt_farewell_message}</div>
                                <div style="margin-top: 0.35rem;">"Powered by FastSales"</div>
                            </div>
                        </div>
                    }.into_view()
                }
                None => view! { <span></span> }.into_view(),
            }}
        </div>
    }
}
