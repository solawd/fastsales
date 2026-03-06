use leptos::*;
use leptos_router::*;
use shared::models::{SaleInput, SaleItemInput, SalesChannel, Product, Customer, Sale, ShopSettings, Staff};  
use uuid::Uuid;
use chrono::Utc;
use crate::utils::CURRENCY;

#[cfg(target_arch = "wasm32")]
use gloo_net::http::Request;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn PosPage() -> impl IntoView {
    // State
    let (customer_id, set_customer_id) = create_signal(String::new());
    let (branch, _set_branch) = create_signal("Main Branch".to_string());
    
    // Receipt State
    let (completed_sale, set_completed_sale) = create_signal(None::<Sale>);
    #[allow(unused_variables)]
    let (shop_settings, set_shop_settings) = create_signal(None::<ShopSettings>);
    #[allow(unused_variables)]
    let (staff_profile, set_staff_profile) = create_signal(None::<Staff>);  

    
    // Current Item Entry State
    let (current_product_id, set_current_product_id) = create_signal(String::new());
    let (current_quantity, set_current_quantity) = create_signal(1i64);

    // Items List
    #[derive(Clone, Debug, PartialEq)]
    struct TempItem {
        id: Uuid,
        product_id: String,
        product_name: String,
        quantity: RwSignal<i64>,
        unit_price: f64,
        discount: f64,
    }

    let (items, set_items) = create_signal(Vec::<TempItem>::new());

    // Data lists
    #[allow(unused_variables)]
    let (products, set_products) = create_signal(Vec::<Product>::new());
    #[allow(unused_variables)]
    let (customers, set_customers) = create_signal(Vec::<Customer>::new());
    
    create_effect(move |_| {
         #[cfg(target_arch = "wasm32")]
         spawn_local(async move {
            let token = web_sys::window().unwrap().local_storage().unwrap().unwrap().get_item("jwt_token").unwrap().unwrap_or_default();
            // Fetch Products
            if let Ok(res) = Request::get("/api/products").header("Authorization", &format!("Bearer {}", token)).send().await {
                if let Ok(data) = res.json::<Vec<Product>>().await {
                    set_products.set(data);
                }
            }
            // Fetch Customers
            if let Ok(res) = Request::get("/api/customers").header("Authorization", &format!("Bearer {}", token)).send().await {
                if let Ok(data) = res.json::<Vec<Customer>>().await {
                    set_customers.set(data);
                }
            }
            // Fetch Settings
            if let Ok(res) = Request::get("/api/settings").header("Authorization", &format!("Bearer {}", token)).send().await {
                if let Ok(data) = res.json::<ShopSettings>().await {
                    set_shop_settings.set(Some(data));
                }
            }
            // Fetch Staff Profile
            if let Ok(res) = Request::get("/api/auth/profile").header("Authorization", &format!("Bearer {}", token)).send().await {
                if let Ok(data) = res.json::<Staff>().await {
                    set_staff_profile.set(Some(data));
                }
            }
         });
    });

    let current_product = move || {
        let p_id = current_product_id.get();
        products.get().into_iter().find(|p| p.id.to_string() == p_id)
    };

    let current_price = move || {
        current_product().map(|p| p.price_cents as f64 / 100.0).unwrap_or(0.0)
    };

    let current_subtotal = move || {
        current_price() * (current_quantity.get() as f64)
    };

    let add_to_cart = move |_| {
        let p_id = current_product_id.get();
        if p_id.is_empty() { return; }
        
        let p_name = current_product().map(|p| p.name.clone()).unwrap_or_else(|| "Unknown".to_string());
        let qty = current_quantity.get();
        let price = current_price();
        
        let existing_sig = items.with(|list| {
            list.iter().find(|item| item.product_id == p_id).map(|item| item.quantity)
        });

        if let Some(q_sig) = existing_sig {
            q_sig.update(|q| *q += qty);
        } else {
            set_items.update(|list| {
                list.push(TempItem {
                    id: Uuid::new_v4(),
                    product_id: p_id,
                    product_name: p_name,
                    quantity: create_rw_signal(qty),
                    unit_price: price,
                    discount: 0.0,
                });
            });
        }
        
        // Reset form
        set_current_product_id.set(String::new());
        set_current_quantity.set(1);
    };

    let remove_item = move |id: Uuid| {
        set_items.update(|list| list.retain(|item| item.id != id));
    };

    let calculate_total = move || {
        items.get().iter().fold(0.0, |acc, item| {
            acc + (item.quantity.get() as f64 * item.unit_price) - item.discount
        })
    };

    let navigate = use_navigate();
    let save_transaction = move |_| {
        let current_items = items.get();
        if current_items.is_empty() { return; }
        
        let total_val = calculate_total();
        
        let sale_items: Vec<SaleItemInput> = current_items.iter().map(|item| {
            let item_qty = item.quantity.get();
            let total_cents = (item_qty as f64 * item.unit_price * 100.0) as i64;
            SaleItemInput {
                sale_id: None,
                product_id: Uuid::parse_str(&item.product_id).unwrap_or_default(),
                customer_id: if customer_id.get().is_empty() { None } else { Uuid::parse_str(&customer_id.get()).ok() },
                date_of_sale: Utc::now(),
                quantity: item_qty,
                discount: (item.discount * 100.0) as i64,
                total_cents,
                total_resolved: total_cents - (item.discount * 100.0) as i64, 
                note: None,
            }
        }).collect();

        #[allow(unused_variables)]
        let input = SaleInput {
            customer_id: if customer_id.get().is_empty() { None } else { Uuid::parse_str(&customer_id.get()).ok() },
            date_and_time: Utc::now(),
            sale_items,
            total_cents: (total_val * 100.0) as i64,
            discount: 0,
            total_resolved: (total_val * 100.0) as i64,
            sales_channel: SalesChannel::Web, // Hardcoded to Web
            staff_responsible: Uuid::nil(), // Backend overrides this using claims
            company_branch: branch.get(),
            car_number: "".to_string(),
            receipt_number: Uuid::new_v4().to_string().chars().take(8).collect(),
        };

        let _navigate = navigate.clone();
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let token = web_sys::window().unwrap().local_storage().unwrap().unwrap().get_item("jwt_token").unwrap().unwrap_or_default();
            let res = Request::post("/api/sales_transactions")
                .header("Authorization", &format!("Bearer {}", token))
                .json(&input).unwrap()
                .send().await;
            
            if let Ok(r) = res {
                if r.ok() {
                    if let Ok(sale_data) = r.json::<Sale>().await {
                        set_completed_sale.set(Some(sale_data));
                    } else {
                        _navigate("/sales", Default::default());
                    }
                } else {
                    // Show error?
                }
            }
        });
    };

    let start_new_sale = move |_| {
        set_completed_sale.set(None);
        set_items.update(|list| list.clear());
        set_customer_id.set(String::new());
        set_current_product_id.set(String::new());
        set_current_quantity.set(1);
    };

    let print_receipt = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = web_sys::window().unwrap().print();
        }
    };

    view! {
        <div>
            {move || {
                if let Some(sale) = completed_sale.get() {
                    let s_shop = shop_settings.get();
                    let s_staff = staff_profile.get();
                    
                    let shop_name = s_shop.as_ref().map(|s| s.shop_name.clone()).unwrap_or_else(|| "My Shop".to_string());
                    let tagline = s_shop.as_ref().map(|s| s.receipt_tagline.clone()).unwrap_or_else(|| "Thank you for your business!".to_string());
                    let staff_name = s_staff.as_ref().map(|s| format!("{} {}", s.first_name, s.last_name)).unwrap_or_else(|| "Cashier".to_string());
                    
                    view! {
                         <div style="margin-bottom: 2rem; display: flex; justify_content: space-between; align-items: center;" class="no-print">
                            <h1 style="font-size: 2rem; font-weight: 700; color: var(--text-heading); margin-top: 0.5rem;">"Sale Completed"</h1>
                            <div style="display: flex; gap: 1rem;">
                                 <button 
                                    on:click=print_receipt
                                    style="padding: 0.75rem 1.5rem; background-color: var(--brand-secondary, #3b82f6); color: white; border-radius: var(--radius-md); border: none; font-weight: 600; cursor: pointer;"
                                >
                                    "Print Receipt"
                                </button>
                                <button 
                                    on:click=start_new_sale
                                    style="padding: 0.75rem 1.5rem; background-color: var(--bg-surface); color: var(--text-heading); border-radius: var(--radius-md); border: 1px solid var(--border-subtle); font-weight: 600; cursor: pointer;"
                                >
                                    "New Sale"
                                </button>
                            </div>
                        </div>

                        // Receipt Print Area
                        <div class="receipt-container" style="background: white; color: black; padding: 2rem; max-width: 350px; margin: 0 auto; font-family: monospace; border: 1px solid #ccc;">
                            // Header
                            <div style="text-align: center; margin-bottom: 1.5rem;">
                                <h2 style="font-size: 1.5rem; font-weight: bold; margin: 0 0 0.5rem 0;">{shop_name}</h2>
                                <div style="font-size: 0.9rem; color: #555;">
                                    <div>{format!("Receipt #: {}", sale.receipt_number)}</div>
                                    <div>{format!("Date: {}", sale.date_and_time.format("%Y-%m-%d %H:%M:%S"))}</div>
                                    <div>{format!("Staff: {}", staff_name)}</div>
                                </div>
                            </div>

                            <div style="border-top: 1px dashed #000; margin: 1rem 0;"></div>

                            // Items
                            <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                                <div style="display: flex; justify-content: space-between; font-weight: bold; font-size: 0.9rem;">
                                    <span>"Item"</span>
                                    <span>"Total"</span>
                                </div>
                                <div style="border-top: 1px dashed #ccc; margin: 0.25rem 0;"></div>
                                <For
                                    each=move || sale.sale_items.clone()
                                    key=|i| i.id
                                    children=move |i| {
                                        let item_name = i.product_name.clone().unwrap_or_else(|| "Unknown Item".to_string());
                                        let price_fmt = if let Some(p) = i.price_per_item {
                                            format!("{:.2}", (p as f64) / 100.0)
                                        } else {
                                            "0.00".to_string()
                                        };
                                        let total_fmt = format!("{:.2}", (i.total_resolved as f64) / 100.0);
                                        
                                        view! {
                                            <div style="display: flex; justify-content: space-between; font-size: 0.9rem; align-items: flex-start;">
                                                <div style="flex: 1; padding-right: 1rem;">
                                                    <div>{item_name}</div>
                                                    <div style="font-size: 0.8rem; color: #555;">{format!("{} x {}", i.quantity, price_fmt)}</div>
                                                </div>
                                                <div style="font-weight: 500;">{total_fmt}</div>
                                            </div>
                                        }
                                    }
                                />
                            </div>

                            <div style="border-top: 1px dashed #000; margin: 1rem 0;"></div>

                            // Totals
                            <div style="display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.9rem;">
                                <div style="display: flex; justify-content: space-between;">
                                    <span>"Subtotal:"</span>
                                    <span>{format!("{} {:.2}", CURRENCY, (sale.total_cents as f64) / 100.0)}</span>
                                </div>
                                <div style="display: flex; justify-content: space-between;">
                                    <span>"Discount:"</span>
                                    <span>{format!("{} {:.2}", CURRENCY, (sale.discount as f64) / 100.0)}</span>
                                </div>
                                <div style="display: flex; justify-content: space-between; font-weight: bold; font-size: 1.1rem; margin-top: 0.5rem;">
                                    <span>"Total:"</span>
                                    <span>{format!("{} {:.2}", CURRENCY, (sale.total_resolved as f64) / 100.0)}</span>
                                </div>
                            </div>

                            <div style="border-top: 1px dashed #000; margin: 1rem 0;"></div>
                            
                            // Footer
                            <div style="text-align: center; font-size: 0.9rem; margin-top: 1.5rem; color: #555;">
                                <div>{tagline.clone()}</div>
                            </div>
                        </div>

                        // Inline CSS for Printing
                        <style>
                            "
                            @media print {
                                body * {
                                    visibility: hidden;
                                }
                                .receipt-container, .receipt-container * {
                                    visibility: visible;
                                }
                                .receipt-container {
                                    position: absolute;
                                    left: 0;
                                    top: 0;
                                    margin: 0 !important;
                                    padding: 0 !important;
                                    border: none !important;
                                    width: 80mm !important;
                                    max-width: 80mm !important;
                                }
                                .no-print {
                                    display: none !important;
                                }
                                @page {
                                    margin: 0;
                                    size: 80mm 297mm; /* Thermal receipt width, fallback height to trigger slim preview */
                                }
                            }
                            "
                        </style>
                    }.into_view()
                } else {
                    view! {
                         <div class="no-print">
                             <div style="margin-bottom: 2rem;">
                                <h1 style="font-size: 2rem; font-weight: 700; color: var(--text-heading); margin-top: 0.5rem;">"Point of Sale"</h1>
                            </div>

                            <div style="display: flex; gap: 2rem; align-items: flex-start; flex-wrap: wrap;">
                                // Left Pane: Add Item & Customer
                                <div style="flex: 1; min-width: 300px; max-width: 450px; background: var(--bg-surface); padding: 2rem; border-radius: var(--radius-lg); border: 1px solid var(--border-subtle);">

                    <h3 style="font-size: 1.25rem; font-weight: 600; margin-bottom: 1.5rem;">"Transaction Details"</h3>
                    
                    <div style="display: flex; flex-direction: column; gap: 1.5rem;">
                        <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                            <label style="font-weight: 500;">"Select Customer"</label>
                            <select 
                                on:change=move |ev| set_customer_id.set(event_target_value(&ev))
                                prop:value=customer_id
                                style="padding: 0.75rem; border-radius: var(--radius-md); border: 1px solid var(--border-subtle); background: var(--bg-base);"
                            >
                                <option value="">"Walk-in Customer"</option>
                                <For
                                    each=move || customers.get()
                                    key=|c| c.id
                                    children=move |c| view! { <option value=c.id.to_string()>{format!("{} {}", c.first_name, c.last_name)}</option> }
                                />
                            </select>
                        </div>

                        <div style="border-top: 1px solid var(--border-subtle); margin: 0.5rem 0;"></div>

                        <h4 style="font-size: 1.1rem; font-weight: 600; margin-bottom: 0.5rem;">"Add to Cart"</h4>
                        
                        <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                            <label style="font-weight: 500;">"Product"</label>
                            <select
                                on:change=move |ev| set_current_product_id.set(event_target_value(&ev))
                                prop:value=current_product_id
                                style="padding: 0.75rem; border-radius: var(--radius-md); border: 1px solid var(--border-subtle); background: var(--bg-base);"
                            >
                                <option value="">"Select Product..."</option>
                                <For
                                    each=move || products.get()
                                    key=|p| p.id
                                    children=move |p| view! { <option value=p.id.to_string()>{p.name}</option> }
                                />
                            </select>
                        </div>
                        
                        <div style="display: flex; gap: 1rem;">
                            <div style="flex: 1; display: flex; flex-direction: column; gap: 0.5rem;">
                                <label style="font-weight: 500;">"Quantity"</label>
                                <input 
                                    type="number" min="1"
                                    prop:value=current_quantity
                                    on:input=move |ev| {
                                        let v = event_target_value(&ev).parse::<i64>().unwrap_or(1);
                                        set_current_quantity.set(v);
                                    }
                                    style="padding: 0.75rem; border-radius: var(--radius-md); border: 1px solid var(--border-subtle); background: var(--bg-base);"
                                />
                            </div>
                            <div style="flex: 1; display: flex; flex-direction: column; gap: 0.5rem;">
                                <label style="font-weight: 500;">"Unit Price"</label>
                                <div style="padding: 0.75rem; background: var(--bg-subtle); border-radius: var(--radius-md); border: 1px solid var(--border-subtle); font-family: monospace;">
                                    {move || format!("{:.2}", current_price())}
                                </div>
                            </div>
                        </div>

                        <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                            <label style="font-weight: 500;">"Subtotal"</label>
                            <div style="padding: 0.75rem; background: var(--bg-subtle); border-radius: var(--radius-md); border: 1px solid var(--border-subtle); font-size: 1.25rem; font-weight: 700; color: var(--text-heading);">
                                {move || format!("{} {:.2}", CURRENCY, current_subtotal())}
                            </div>
                        </div>

                         <button 
                            on:click=add_to_cart
                            disabled=move || current_product_id.get().is_empty()
                            style="margin-top: 1rem; font-size: 1rem; padding: 0.75rem 1.5rem; background-color: var(--brand-secondary, #3b82f6); color: white; border-radius: var(--radius-md); border: none; font-weight: 600; cursor: pointer;"
                            style:opacity=move || if current_product_id.get().is_empty() { "0.5" } else { "1.0" }
                        >
                            "+ Add to Cart"
                        </button>
                    </div>
                </div>

                // Right Pane: Cart & Totals
                <div style="flex: 2; min-width: 400px; display: flex; flex-direction: column; gap: 1.5rem;">
                    <div style="background: var(--bg-surface); padding: 2rem; border-radius: var(--radius-lg); border: 1px solid var(--border-subtle); flex-grow: 1;">
                        <h3 style="font-size: 1.25rem; font-weight: 600; margin-bottom: 1.5rem;">"Current Cart"</h3>
                        
                        <div style="min-height: 200px; max-height: 400px; overflow-y: auto; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-base);">
                            <Show 
                                when=move || !items.get().is_empty() 
                                fallback=|| view! { <div style="padding: 2rem; text-align: center; color: var(--text-muted); font-style: italic;">"Cart is empty. Add items from the left pane."</div> }
                            >
                                <table style="width: 100%; border-collapse: collapse;">
                                    <thead>
                                        <tr style="background-color: var(--bg-subtle); text-align: left;">
                                            <th style="padding: 1rem; border-bottom: 1px solid var(--border-subtle);">"Product"</th>
                                            <th style="padding: 1rem; border-bottom: 1px solid var(--border-subtle);">"Qty"</th>
                                            <th style="padding: 1rem; border-bottom: 1px solid var(--border-subtle);">"Price"</th>
                                            <th style="padding: 1rem; border-bottom: 1px solid var(--border-subtle);">"Total"</th>
                                            <th style="padding: 1rem; border-bottom: 1px solid var(--border-subtle);"></th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        <For
                                            each=move || items.get()
                                            key=|item| item.id
                                            children=move |item| {
                                                let i_id = item.id;
                                                let _remove = remove_item.clone();
                                                view! {
                                                    <tr style="border-bottom: 1px solid var(--border-subtle);">
                                                        <td style="padding: 1rem; font-weight: 500;">{item.product_name.clone()}</td>
                                                        <td style="padding: 1rem;">{move || item.quantity.get()}</td>
                                                        <td style="padding: 1rem;">{format!("{:.2}", item.unit_price)}</td>
                                                        <td style="padding: 1rem; font-weight: 600;">{move || format!("{:.2}", item.quantity.get() as f64 * item.unit_price)}</td>
                                                        <td style="padding: 1rem; text-align: right;">
                                                            <button 
                                                                on:click=move |_| _remove(i_id)
                                                                style="color: var(--state-error); background: none; border: none; cursor: pointer; padding: 0.5rem; font-weight: bold;"
                                                                title="Remove item"
                                                            >
                                                                "✕"
                                                            </button>
                                                        </td>
                                                    </tr>
                                                }
                                            }
                                        />
                                    </tbody>
                                </table>
                            </Show>
                        </div>

                        <div style="margin-top: 2rem; border-top: 2px solid var(--border-subtle); padding-top: 1.5rem; text-align: right;">
                            <div style="font-size: 2rem; font-weight: 800; color: var(--text-heading); margin-bottom: 1.5rem;">
                                "Total: " {move || format!("{} {:.2}", CURRENCY, calculate_total())}
                            </div>
                            
                            <button 
                                on:click={
                                    let save_tx = save_transaction.clone();
                                    move |ev| save_tx(ev)
                                }
                                class="btn-primary" 
                                disabled=move || items.get().is_empty()
                                style="padding: 1rem 3rem; background-color: var(--brand-primary); color: white; border-radius: var(--radius-md); font-size: 1.1rem; font-weight: 700; border: none; cursor: pointer; box-shadow: 0 4px 6px -1px rgb(0 0 0 / 0.1);"
                                style:opacity=move || if items.get().is_empty() { "0.5" } else { "1.0" }
                            >
                                "Complete Transaction"
                            </button>
                        </div>
                    </div>
                </div>
            </div>
          </div>
         }.into_view()
       }
     }}
    </div>
  }
}
