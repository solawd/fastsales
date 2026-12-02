use leptos::*;
use leptos_router::*;
use shared::models::{Location, Staff, StaffInput, StaffRole};
use std::str::FromStr;
#[cfg(target_arch = "wasm32")]
use shared::models::UploadResponse;
use uuid::Uuid;

#[cfg(target_arch = "wasm32")]
use gloo_net::http::Request;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::JsFuture;
#[cfg(target_arch = "wasm32")]
use web_sys::{FormData, RequestInit, Response};
use web_sys::Event;

#[component]
pub fn StaffListPage() -> impl IntoView {
    #[allow(unused_variables)]
    let (staff_list, set_staff_list) = create_signal(Vec::<Staff>::new());
    let (locations, set_locations) = create_signal(Vec::<Location>::new());

    let navigate = use_navigate();

    create_effect(move |_| {
        #[allow(unused_variables)]
        let navigate = navigate.clone();
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let token = window().local_storage().ok().flatten().and_then(|s| s.get_item("jwt_token").ok().flatten()).unwrap_or_default();
            if token.is_empty() {
                navigate("/", Default::default());
                return;
            }
            if let Ok(res) = Request::get("/api/staff").header("Authorization", &format!("Bearer {}", token)).send().await {
                 if res.status() == 401 {
                     navigate("/", Default::default());
                     return;
                 }
                 if let Ok(list) = res.json::<Vec<Staff>>().await {
                     set_staff_list.set(list);
                 }
            }
            if let Ok(res) = Request::get("/api/locations").header("Authorization", &format!("Bearer {}", token)).send().await {
                if let Ok(list) = res.json::<Vec<Location>>().await {
                    set_locations.set(list);
                }
            }
        });
    });

    let delete_staff = move |id: String| {
        #[allow(unused_variables)]
        let id = id;
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let token = window().local_storage().ok().flatten().and_then(|s| s.get_item("jwt_token").ok().flatten()).unwrap_or_default();
            if Request::delete(&format!("/api/staff/{}", id)).header("Authorization", &format!("Bearer {}", token)).send().await.is_ok() {
                set_staff_list.update(|list| list.retain(|s| s.id.to_string() != id));
            }
        });
    };

    view! {
        <div>
            <div style="width: 100%; display: flex; align-items: center; margin-bottom: 2rem;">
                <h1 style="font-size: 2rem; font-weight: 700; color: var(--text-heading);">"Staff"</h1>
                <A href="/staff/create" class="btn-primary" attr:style="margin-left: auto; text-decoration: none; display: inline-block; padding: 0.75rem 1.5rem; background-color: var(--brand-primary); color: white; border-radius: var(--radius-md); font-weight: 600;">
                    "Add Staff"
                </A>
            </div>

            <div style="overflow-x: auto; background: var(--bg-surface); border-radius: var(--radius-lg); border: 1px solid var(--border-subtle);">
                <table style="width: 100%; border-collapse: collapse;">
                    <thead>
                        <tr style="background-color: var(--bg-subtle); text-align: left;">
                            <th style="padding: 1rem; border-bottom: 1px solid var(--border-subtle);">"Name"</th>
                            <th style="padding: 1rem; border-bottom: 1px solid var(--border-subtle);">"Staff ID"</th>
                            <th style="padding: 1rem; border-bottom: 1px solid var(--border-subtle);">"Username"</th>
                            <th style="padding: 1rem; border-bottom: 1px solid var(--border-subtle);">"Role"</th>
                            <th style="padding: 1rem; border-bottom: 1px solid var(--border-subtle);">"Location"</th>
                            <th style="padding: 1rem; border-bottom: 1px solid var(--border-subtle);">"Actions"</th>
                        </tr>
                    </thead>
                    <tbody>
                        <For
                            each=move || staff_list.get()
                            key=|staff| staff.id
                            children=move |staff| {
                                let delete_action = delete_staff.clone();
                                view! {
                                    <tr style="border-bottom: 1px solid var(--border-subtle);">
                                        <td style="padding: 1rem;">
                                            <div style="display: flex; align-items: center; gap: 0.75rem;">
                                                <img 
                                                    src=if staff.photo_link.is_empty() { "https://ui-avatars.com/api/?name=".to_string() + &staff.first_name + "+" + &staff.last_name } else { staff.photo_link.clone() }
                                                    alt="Avatar" 
                                                    style="width: 32px; height: 32px; border-radius: 50%; object-fit: cover;"
                                                />
                                                <span>{format!("{} {}", staff.first_name, staff.last_name)}</span>
                                            </div>
                                        </td>
                                        <td style="padding: 1rem;">{staff.staff_id}</td>
                                        <td style="padding: 1rem;">{staff.username}</td>
                                        <td style="padding: 1rem;">{staff.role.to_string()}</td>
                                        <td style="padding: 1rem;">{staff.location_name.clone().unwrap_or_else(|| "—".to_string())}</td>
                                        <td style="padding: 1rem; display: flex; gap: 0.5rem;">
                                            <A href=format!("/staff/{}", staff.id) attr:style="text-decoration: none; color: var(--brand-primary); font-weight: 600;">"Edit"</A>
                                            <button 
                                                on:click=move |_| delete_action(staff.id.to_string())
                                                style="background: none; border: none; color: var(--state-error); cursor: pointer; font-weight: 500;"
                                            >
                                                "Delete"
                                            </button>
                                        </td>
                                    </tr>
                                }
                            }
                        />
                    </tbody>
                </table>
            </div>
        </div>
    }
}

#[component]
pub fn StaffEditPage() -> impl IntoView {
    let params = use_params_map();
    let id = move || params.get().get("id").cloned().unwrap_or_default();
    let is_create = move || id() == "create" || id().is_empty();

    let (staff_id_field, set_staff_id_field) = create_signal(String::new());
    let (first_name, set_first_name) = create_signal(String::new());
    let (last_name, set_last_name) = create_signal(String::new());
    let (mobile_number, set_mobile_number) = create_signal(String::new());
    let (photo_link, _set_photo_link) = create_signal(String::new());
    let (username, set_username) = create_signal(String::new());
    let (password, set_password) = create_signal(String::new());
    let (role, set_role) = create_signal(StaffRole::Pos.as_str().to_string());
    let (locations, set_locations) = create_signal(Vec::<Location>::new());
    let active_locations = move || {
        locations
            .get()
            .into_iter()
            .filter(|location| location.is_active)
            .collect::<Vec<_>>()
    };
    let (location_id, set_location_id) = create_signal(String::new());
    let (save_error, set_save_error) = create_signal(Option::<String>::None);
    let navigate = use_navigate();
    
    let navigate_effect = navigate.clone();
    create_effect(move |_| {
        #[allow(unused_variables)]
        let navigate = navigate_effect.clone();
        #[allow(unused_variables)]
        let current_id = id();
        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
             let token = window().local_storage().ok().flatten().and_then(|s| s.get_item("jwt_token").ok().flatten()).unwrap_or_default();
             if token.is_empty() {
                 navigate("/", Default::default());
                 return;
             }
            if current_id != "create" && !current_id.is_empty() {
                if let Ok(res) = Request::get(&format!("/api/staff/{}", current_id)).header("Authorization", &format!("Bearer {}", token)).send().await {
                    if res.status() == 401 {
                        navigate("/", Default::default());
                        return;
                    }
                    if let Ok(staff) = res.json::<Staff>().await {
                        set_staff_id_field.set(staff.staff_id);
                        set_first_name.set(staff.first_name);
                        set_last_name.set(staff.last_name);
                        set_mobile_number.set(staff.mobile_number);
                        _set_photo_link.set(staff.photo_link);
                        set_username.set(staff.username);
                        set_role.set(staff.role.as_str().to_string());
                        set_location_id.set(staff.location_id.map(|id| id.to_string()).unwrap_or_default());
                    }
                }
            }
            if let Ok(res) = Request::get("/api/locations").header("Authorization", &format!("Bearer {}", token)).send().await {
                if let Ok(list) = res.json::<Vec<Location>>().await {
                    set_locations.set(list);
                }
            }
        });
    });

    let save_staff = move |_| {
        #[allow(unused_variables)]
        let navigate = navigate.clone();
        #[allow(unused_variables)]
        let current_id = id();
        #[allow(unused_variables)]
        let input = StaffInput {
            id: if current_id == "create" || current_id.is_empty() { None } else { Uuid::parse_str(&current_id).ok() },
            staff_id: staff_id_field.get(),
            first_name: first_name.get(),
            last_name: last_name.get(),
            mobile_number: mobile_number.get(),
            photo_link: photo_link.get(),
            username: username.get(),
            password: if password.get().is_empty() { None } else { Some(password.get()) },
            role: StaffRole::from_str(&role.get()).ok(),
            location_id: Uuid::parse_str(&location_id.get()).ok(),
        };

        #[cfg(target_arch = "wasm32")]
        spawn_local(async move {
            let token = window().local_storage().ok().flatten().and_then(|s| s.get_item("jwt_token").ok().flatten()).unwrap_or_default();
            
            if token.is_empty() {
                navigate("/", Default::default());
                return;
            }

            let req = if current_id == "create" || current_id.is_empty() {
                Request::post("/api/staff")
            } else {
                Request::put(&format!("/api/staff/{}", current_id))
            };

            if let Ok(res) = req.header("Authorization", &format!("Bearer {}", token))
                .header("Content-Type", "application/json")
                .body(serde_json::to_string(&input).unwrap())
                .unwrap()
                .send()
                .await 
            {
                if res.status() == 401 {
                    navigate("/", Default::default());
                    return;
                }
                if res.ok() {
                    navigate("/staff", Default::default());
                } else if res.status() == 400 {
                    set_save_error.set(Some(
                        "Could not save staff. POS staff need a valid active location and all required fields must be filled."
                            .to_string(),
                    ));
                } else if res.status() == 409 {
                    set_save_error.set(Some(
                        "Could not save staff because the username or staff ID is already in use."
                            .to_string(),
                    ));
                } else {
                    set_save_error.set(Some(format!(
                        "Could not save staff (HTTP {}).",
                        res.status()
                    )));
                }
            }
        });
    };

    #[cfg(target_arch = "wasm32")]
    let upload_photo = move |ev: Event| {
        let target = ev.target().unwrap().dyn_into::<web_sys::HtmlInputElement>().unwrap();
        if let Some(files) = target.files() {
            if let Some(file) = files.get(0) {
                spawn_local(async move {
                     let form_data = FormData::new().unwrap();
                     form_data.append_with_blob("file", &file).unwrap();

                     let token = window().local_storage().ok().flatten().and_then(|s| s.get_item("jwt_token").ok().flatten()).unwrap_or_default();
                     
                     let mut opts = RequestInit::new();
                     opts.set_method("POST");
                     opts.set_body(&form_data);
                     
                     let request = web_sys::Request::new_with_str_and_init("/api/upload", &opts).unwrap();
                     request.headers().set("Authorization", &format!("Bearer {}", token)).unwrap();
                     
                     let window = web_sys::window().unwrap();
                     if let Ok(resp_val) = JsFuture::from(window.fetch_with_request(&request)).await {
                         let resp: Response = resp_val.dyn_into().unwrap();
                         if resp.ok() {
                             if let Ok(json) = JsFuture::from(resp.json().unwrap()).await {
                                 if let Ok(data) = serde_wasm_bindgen::from_value::<UploadResponse>(json) {
                                     _set_photo_link.set(data.url);
                                 }
                             }
                         }
                     }
                });
            }
        }
    };

    #[cfg(not(target_arch = "wasm32"))]
    let upload_photo = move |_: Event| {};

    #[cfg(target_arch = "wasm32")]
    fn event_target_value(e: &Event) -> String {
        e.target().expect("target").dyn_into::<web_sys::HtmlInputElement>().expect("input element").value()
    }

    view! {
        <div style="max-width: 800px; margin: 0 auto;">
            <div style="display: flex; justify_content: space-between; align-items: center; margin-bottom: 2rem;">
                <h1 style="font-size: 2rem; font-weight: 700; color: var(--text-heading);">
                    {move || if is_create() { "Add Staff" } else { "Edit Staff" }}
                </h1>
            </div>

            <Show when=move || save_error.get().is_some()>
                <div style="padding: 0.875rem 1rem; margin-bottom: 1rem; background: #fef2f2; border: 1px solid #ef4444; color: #991b1b; border-radius: var(--radius-md);">
                    {move || save_error.get().unwrap_or_default()}
                </div>
            </Show>
            <div style="background: var(--bg-surface); padding: 2rem; border-radius: var(--radius-lg); border: 1px solid var(--border-subtle); display: flex; flex-direction: column; gap: 1.5rem;">
                <div style="display: flex; gap: 1rem;">
                    <div style="display: flex; flex-direction: column; gap: 0.5rem; flex: 1;">
                        <label style="font-weight: 500;">"First Name"</label>
                        <input 
                            type="text" 
                            prop:value=first_name
                            on:input=move |ev| set_first_name.set(event_target_value(&ev))
                        />
                    </div>
                    <div style="display: flex; flex-direction: column; gap: 0.5rem; flex: 1;">
                        <label style="font-weight: 500;">"Last Name"</label>
                        <input 
                            type="text" 
                            prop:value=last_name
                            on:input=move |ev| set_last_name.set(event_target_value(&ev))
                        />
                    </div>
                </div>

                <div style="display: flex; gap: 1rem;">
                    <div style="display: flex; flex-direction: column; gap: 0.5rem; flex: 1;">
                        <label style="font-weight: 500;">"Staff ID (Unique)"</label>
                        <input 
                            type="text" 
                            prop:value=staff_id_field
                            on:input=move |ev| set_staff_id_field.set(event_target_value(&ev))
                        />
                    </div>
                    <div style="display: flex; flex-direction: column; gap: 0.5rem; flex: 1;">
                        <label style="font-weight: 500;">"Mobile Number"</label>
                        <input 
                            type="text" 
                            prop:value=mobile_number
                            on:input=move |ev| set_mobile_number.set(event_target_value(&ev))
                        />
                    </div>
                </div>

                <div style="display: flex; gap: 1rem;">
                     <div style="display: flex; flex-direction: column; gap: 0.5rem; flex: 1;">
                        <label style="font-weight: 500;">"Username"</label>
                        <input 
                            type="text" 
                            prop:value=username
                            on:input=move |ev| set_username.set(event_target_value(&ev))
                        />
                    </div>
                    <div style="display: flex; flex-direction: column; gap: 0.5rem; flex: 1;">
                        <label style="font-weight: 500;">"Password"</label>
                        <input 
                            type="password" 
                            placeholder=move || if is_create() { "Required" } else { "Leave blank to keep current" }
                            prop:value=password
                            on:input=move |ev| set_password.set(event_target_value(&ev))
                        />
                    </div>
                </div>

                <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                    <label style="font-weight: 500;">"Role"</label>
                    <select
                        prop:value=role
                        on:change=move |ev| set_role.set(event_target_value(&ev))
                    >
                        <option value="pos">"POS"</option>
                        <option value="admin">"Admin"</option>
                    </select>
                    <span style="font-size: 0.85rem; color: var(--text-muted);">
                        "Admins manage the whole system. POS staff can register sales in the POS portal."
                    </span>
                </div>
                
                <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                    <label style="font-weight: 500;">"Photo"</label>
                    <div style="display: flex; align-items: center; gap: 1rem;">
                        <img 
                             src=move || if photo_link.get().is_empty() { "https://ui-avatars.com/api/?name=User".to_string() } else { photo_link.get() }
                             alt="Preview"
                             style="width: 120px; height: 120px; border-radius: 50%; object-fit: cover; border: 4px solid var(--bg-surface); box-shadow: 0 4px 6px -1px rgba(0, 0, 0, 0.1), 0 2px 4px -1px rgba(0, 0, 0, 0.06);"
                        />
                         <input 
                            type="file" 
                            accept="image/*"
                            on:change=upload_photo
                        />
                    </div>
                </div>

                                <div style="display: flex; flex-direction: column; gap: 0.5rem;">
                    <label style="font-weight: 500;">"Assigned Location"</label>
                    <select
                        on:change=move |ev| set_location_id.set(event_target_value(&ev))
                    >
                        <option value="" prop:selected=move || location_id.get().is_empty()>"No location (admins only)"</option>
                        <For each=active_locations key=|location| (location.id, location.name.clone(), location.is_active) children=move |location| {
                            let id = location.id.to_string();
                            let selected_id = id.clone();
                            view! {
                                <option value=id prop:selected=move || location_id.get() == selected_id>
                                    {location.name.clone()}
                                </option>
                            }
                        }/>
                    </select>
                    <span style="font-size: 0.85rem; color: var(--text-muted);">
                        "POS staff must be assigned to a location. Sales reduce that location's stock."
                    </span>
                </div>

<div style="display: flex; justify-content: flex-end; gap: 1rem; margin-top: 1rem;">
                    <A href="/staff" class="btn-secondary" attr:style="text-decoration: none; display: inline-block; padding: 0.75rem 1.5rem; background-color: var(--bg-subtle); color: var(--text-body); border-radius: var(--radius-md); font-weight: 600;">
                        "Cancel"
                    </A>
                    <button 
                        on:click=save_staff
                        style="padding: 0.75rem 1.5rem; background-color: var(--brand-primary); color: white; border: none; border-radius: var(--radius-md); font-weight: 600; cursor: pointer;"
                    >
                        "Save Staff"
                    </button>
                </div>
            </div>
        </div>
    }
}
