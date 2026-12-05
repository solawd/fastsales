use leptos::*;

fn pos_can_access(path: &str) -> bool {
    path == "/pos" || path == "/profile" || path == "/transactions-history"
}

#[component]
pub fn Layout(children: Children) -> impl IntoView {
    let layout_style = "
        min-height: 100vh;
        display: flex;
        flex-direction: column;
        align-items: center;
        background-color: var(--bg-page);
    ";

    let header_style = "
        width: 100%;
        padding: 1.5rem 2rem;
        display: flex;
        align-items: center;
        gap: 1rem;
        background-color: var(--bg-surface);
        border-bottom: 1px solid var(--border-subtle);
    ";

    let logo_style = "height: 40px; width: auto;";
    let brand_style = "font-family: var(--font-heading); font-weight: 700; font-size: 1.25rem; color: var(--brand-dark);";

    let content_style = "
        width: 100%;
        max-width: 1200px;
        padding: 2rem;
        flex: 1;
    ";

    view! {
        <div style=layout_style>
            <header style=header_style>
                <img src="/fs_logo.png" alt="FastSales Logo" style=logo_style />
                <span style=brand_style>"FastSales"</span>
            </header>
            <main style=content_style>
                {children()}
            </main>
        </div>
    }
}

#[component]
pub fn DashboardLayout() -> impl IntoView {
    use crate::components::sidebar::Sidebar;
    use leptos_router::{Outlet, use_location, use_navigate};

    let location = use_location();
    let (role, set_role) = create_signal(String::new());
    let (ready, set_ready) = create_signal(false);
    provide_context(role);

    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen_futures::spawn_local;
        let navigate = use_navigate();
        create_effect(move |_| {
            let navigate = navigate.clone();
            spawn_local(async move {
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
                match gloo_net::http::Request::get("/api/auth/profile")
                    .header("Authorization", &format!("Bearer {}", token))
                    .send()
                    .await
                {
                    Ok(res) if res.ok() => {
                        if let Ok(staff) = res.json::<shared::models::Staff>().await {
                            set_role.set(staff.role.as_str().to_string());
                        }
                    }
                    _ => {
                        if let Ok(Some(storage)) = window().local_storage() {
                            let _ = storage.remove_item("jwt_token");
                        }
                        if let Some(storage) = window().session_storage().ok().flatten() {
                            let _ = storage.remove_item("pos_location_id");
                            let _ = storage.remove_item("pos_location_name");
                        }
                        navigate("/", Default::default());
                        return;
                    }
                }
                set_ready.set(true);
            });
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        let navigate = use_navigate();
        create_effect(move |_| {
            if ready.get() && role.get() == "pos" {
                let path = location.pathname.get();
                if !pos_can_access(&path) {
                    navigate("/pos", Default::default());
                }
            }
        });
    }

    let layout_style = "
        min-height: 100vh;
        display: flex;
        background-color: var(--bg-page);
    ";

    let main_style = "
        display: flex;
        flex-direction: column;
        flex: 1;
        width: 100%;
    ";

    let content_style = "
        width: 100%;
        padding: 2rem;
        flex: 1;
    ";

    view! {
        <div style=layout_style>
            <Sidebar />
            <div style=main_style>
                <main style=content_style>
                    <Show
                        when=move || ready.get()
                        fallback=|| view! { <p style="color: var(--text-muted);">"Loading..."</p> }
                    >
                        <Show
                            when=move || {
                                let current_role = role.get();
                                let path = location.pathname.get();
                                current_role != "pos" || pos_can_access(&path)
                            }
                            fallback=|| view! { <p style="color: var(--text-muted);">"Redirecting..."</p> }
                        >
                            <Outlet/>
                        </Show>
                    </Show>
                </main>
            </div>
        </div>
    }
}
