use axum::{
    Router,
    middleware::from_fn_with_state,
    routing::{get, post, put},
};
use axum::extract::FromRef;
use leptos_config::{get_configuration, LeptosOptions};
use leptos_axum::{generate_route_list, LeptosRoutes};
use sqlx::postgres::PgPoolOptions;
use std::env;
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;
use utoipa::{Modify, OpenApi};
use utoipa::openapi::security::{Http, HttpAuthScheme, SecurityScheme};
use utoipa_swagger_ui::SwaggerUi;

mod handlers;
mod auth;
mod stock;
mod accounting;
mod reports;

use handlers::{
    create_customer, create_product, create_sale, create_staff, delete_customer, delete_product,
    delete_sale, delete_staff, get_customer, get_product, get_sale, get_staff, list_customers,
    list_products, list_sales, list_staff, update_customer, update_product, update_sale,
    update_staff, login, upload_file, get_profile, get_today_sales, get_weekly_sales_stats,
    get_top_products, create_sales_transaction, list_sales_transactions, get_sales_transaction,
    get_sales_by_product, get_sales_by_location, get_staff_transactions, get_sales_by_staff, get_currency,
    void_sales_transaction, get_business_settings, update_business_settings,
};
use auth::{admin_middleware, auth_middleware};
use stock::{
    create_adjustment, create_location, create_transfer, deactivate_location,
    list_available_locations, list_locations, list_movements, list_stock, my_stock,
    update_location,
};
use sqlx::PgPool;

#[derive(OpenApi)]
#[openapi(
    paths(
        handlers::list_products,
        handlers::create_product,
        handlers::get_product,
        handlers::update_product,
        handlers::delete_product,
        stock::list_locations,
        stock::list_available_locations,
        stock::create_location,
        stock::update_location,
        stock::deactivate_location,
        stock::list_stock,
        stock::my_stock,
        stock::create_adjustment,
        stock::create_transfer,
        stock::list_movements,
        handlers::list_customers,
        handlers::create_customer,
        handlers::get_customer,
        handlers::update_customer,
        handlers::delete_customer,
        handlers::list_sales,
        handlers::create_sale,
        handlers::create_sales_transaction,
        handlers::list_sales_transactions,
        handlers::get_sales_transaction,
        handlers::void_sales_transaction,
        handlers::get_sale,
        handlers::update_sale,
        handlers::delete_sale,
        handlers::list_staff,
        handlers::create_staff,
        handlers::get_staff,
        handlers::update_staff,
        handlers::delete_staff,
        handlers::login,
        handlers::get_today_sales,
        handlers::get_weekly_sales_stats,
        handlers::get_top_products,
        handlers::get_sales_by_product,
        handlers::get_sales_by_location,
        handlers::get_staff_transactions,
        handlers::get_sales_by_staff,
        handlers::get_currency,
        handlers::get_business_settings,
        handlers::update_business_settings,
        accounting::get_accounts,
        accounting::get_summary,
        accounting::get_trial_balance,
        accounting::get_profit_and_loss,
        accounting::get_balance_sheet,
        accounting::list_journal,
        accounting::get_periods,
        accounting::get_payment_methods,
        accounting::get_tax_codes,
        accounting::update_settings,
        accounting::post_manual_journal,
        accounting::post_opening_balances,
        accounting::post_pending,
        accounting::get_close_checklist,
        accounting::close_period,
        accounting::reopen_period,
        accounting::get_reconciliation,
        reports::sales_report_pdf
    ),
    components(schemas(
        shared::models::Product,
        shared::models::ProductInput,
        shared::models::ProductType,
        shared::models::ProductDetails,
        shared::models::ProductDetailsInput,
        shared::models::Customer,
        shared::models::CustomerInput,
        shared::models::SaleItem,
        shared::models::SaleItemInput,
        shared::models::Sale,
        shared::models::SaleInput,
        shared::models::Staff,
        shared::models::StaffInput,
        shared::models::SalesItemsListResponse,
        shared::models::SalesStats,
        shared::models::DailySales,
        shared::models::LocationSalesSummary,
        shared::models::TopProduct,
        shared::models::ProductSalesSummary,
        shared::models::StaffSalesSummary,
        shared::models::Location,
        shared::models::LocationInput,
        shared::models::StockLevel,
        shared::models::StockMovement,
        shared::models::StockMovementItem,
        shared::models::StockAdjustmentInput,
        shared::models::StockTransferInput,
        shared::models::StockItemInput,
        shared::models::VoidTransactionInput,
        shared::models::BusinessSettings,
        shared::models::Account,
        shared::models::AccountType,
        shared::models::AccountingSummary,
        shared::models::AccountingSettingsInput,
        shared::models::BalanceSheet,
        shared::models::FiscalPeriod,
        shared::models::FiscalPeriodStatus,
        shared::models::JournalEntry,
        shared::models::JournalLine,
        shared::models::ManualJournalInput,
        shared::models::ManualJournalLineInput,
        shared::models::OpeningBalanceInput,
        shared::models::OpeningBalanceLineInput,
        shared::models::PaymentMethod,
        shared::models::Payment,
        shared::models::PaymentInput,
        shared::models::PeriodCloseChecklist,
        shared::models::PostPendingResult,
        shared::models::ProfitAndLoss,
        shared::models::ReconciliationReport,
        shared::models::ReconciliationRow,
        shared::models::SaleStatus,
        shared::models::StatementLine,
        shared::models::TaxCode,
        shared::models::TaxComponent,
        shared::models::TrialBalance,
        shared::models::TrialBalanceRow,
        handlers::AuthRequest,
        handlers::AuthResponse
    )),
    tags(
        (name = "Products", description = "Product CRUD"),
        (name = "Customers", description = "Customer CRUD"),
        (name = "Sales", description = "Sales CRUD"),
        (name = "Reports", description = "Sales Reports & Statistics"),
        (name = "Staff Transactions", description = "Transactions by Staff"),
        (name = "Staff", description = "Staff CRUD"),
        (name = "Auth", description = "Authentication"),
        (name = "Accounting", description = "Ledger, statements, and fiscal control")
    ),
    modifiers(&SecurityAddon)
)]
struct ApiDoc;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let scheme = SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer));
        openapi
            .components
            .get_or_insert_with(Default::default)
            .add_security_scheme("bearer_auth", scheme);
    }
}

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwt_secret: String,
    pub password_pepper: String,
    pub leptos_options: LeptosOptions,
    pub uploads_dir: String,
}

impl FromRef<AppState> for LeptosOptions {
    fn from_ref(state: &AppState) -> Self {
        state.leptos_options.clone()
    }
}

#[tokio::main]
async fn main() {
    let conf = get_configuration(Some("Cargo.toml"))
        .await
        .expect("leptos configuration failed");
    let leptos_options = conf.leptos_options;
    let leptos_routes = generate_route_list(frontend::App);

    // Generate and write OpenAPI file
    #[cfg(debug_assertions)]
    {
        use std::io::Write;
        let doc = ApiDoc::openapi();
        let json = doc.to_pretty_json().expect("Failed to serialize OpenAPI doc");
        let path = std::path::Path::new("openapi.json");
        let mut file = std::fs::File::create(&path).expect("Failed to create openapi.json");
        file.write_all(json.as_bytes()).expect("Failed to write openapi.json");
        println!("OpenAPI JSON written to {:?}", path.canonicalize().unwrap_or(path.to_path_buf()));
    }

    let database_url = env::var("DATABASE_URL").unwrap_or_else(|_| {
        "postgres://fastsales:fastsales@localhost:5432/fastsales".to_string()
    });
    println!("Using postgres db from DATABASE_URL");
    let seed_data = env::var("SEED_DATA")
        .map(|value| !matches!(value.to_ascii_lowercase().as_str(), "false" | "0" | "no" | "off"))
        .unwrap_or(true);
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .after_connect(move |connection, _metadata| {
            Box::pin(async move {
                let value = if seed_data { "true" } else { "false" };
                sqlx::query("SELECT set_config('fastsales.seed_data', $1, false)")
                    .bind(value)
                    .execute(&mut *connection)
                    .await?;
                Ok(())
            })
        })
        .connect(&database_url)
        .await
        .expect("database connection failed");
    sqlx::migrate!()
        .run(&pool)
        .await
        .expect("database migrations failed");

    // A seeded install should come up with its books already open, otherwise Accounting
    // shows a disabled ledger and a subledger it cannot reconcile against.
    if seed_data {
        match accounting::seed_opening_books(&pool).await {
            Ok(true) => println!(
                "Seeded accounting books: opening balances and demo sales posted, posting enabled"
            ),
            Ok(false) => {}
            Err((_, message)) => eprintln!("Accounting seed skipped: {message}"),
        }
    }

    let uploads_dir = env::var("UPLOADS_DIR").unwrap_or_else(|_| "uploads".to_string());
    let state = AppState {
        db: pool,
        jwt_secret: env::var("JWT_SECRET").unwrap_or_else(|_| "dev-secret".to_string()),
        password_pepper: env::var("PASSWORD_PEPPER").unwrap_or_default(),
        leptos_options: leptos_options.clone(),
        uploads_dir: uploads_dir.clone(),
    };

    // Routes available to every authenticated staff member. The POS portal
    // needs to read products/customers and register sales.
    let authenticated = Router::new()
        .route("/auth/profile", get(get_profile))
        .route("/currency", get(get_currency))
        .route("/products", get(list_products))
        .route("/products/:id", get(get_product))
        .route("/customers", get(list_customers))
        .route("/customers/:id", get(get_customer))
        .route("/sales", post(create_sale))
        .route(
            "/sales_transactions",
            post(create_sales_transaction).get(list_sales_transactions),
        )
        .route(
            "/sales_transactions/:id",
            get(get_sales_transaction).delete(void_sales_transaction),
        )
        .route("/sales/stats/by_staff", get(get_sales_by_staff))
        .route("/reports/sales.pdf", get(reports::sales_report_pdf))
        .route("/staff/:id/transactions", get(get_staff_transactions))
        .route("/staff/:id", put(update_staff))
        .route("/stock/me", get(my_stock))
        .route("/locations/available", get(list_available_locations))
        .route("/settings", get(get_business_settings))
        // Reference data the POS needs to take payment and price tax.
        .route(
            "/accounting/payment-methods",
            get(accounting::get_payment_methods),
        )
        .route("/accounting/tax-codes", get(accounting::get_tax_codes))
        .route_layer(from_fn_with_state(state.clone(), auth_middleware));

    // Everything else is restricted to the admin role.
    let admin = Router::new()
        .route("/products", post(create_product))
        .route(
            "/products/:id",
            put(update_product).delete(delete_product),
        )
        .route("/customers", post(create_customer))
        .route(
            "/customers/:id",
            put(update_customer).delete(delete_customer),
        )
        .route("/sales", get(list_sales))
        .route(
            "/sales/:id",
            get(get_sale).put(update_sale).delete(delete_sale),
        )
        .route("/sales/stats/today", get(get_today_sales))
        .route("/sales/stats/week", get(get_weekly_sales_stats))
        .route("/sales_stats/top_products", get(get_top_products))
        .route("/sales/stats/top_products", get(get_top_products))
        .route("/sales/stats/by_product", get(get_sales_by_product))
        .route("/sales/stats/by_location", get(get_sales_by_location))
        .route("/staff", get(list_staff).post(create_staff))
        .route(
            "/staff/:id",
            get(get_staff).delete(delete_staff),
        )
        .route("/upload", post(upload_file))
        .route("/locations", get(list_locations).post(create_location))
        .route(
            "/locations/:id",
            put(update_location).delete(deactivate_location),
        )
        .route("/stock", get(list_stock))
        .route("/stock/adjustments", post(create_adjustment))
        .route("/stock/transfers", post(create_transfer))
        .route("/stock/movements", get(list_movements))
        .route("/settings", put(update_business_settings))
        .route_layer(from_fn_with_state(state.clone(), admin_middleware))
        .route_layer(from_fn_with_state(state.clone(), auth_middleware));

    // Read-only finance surface plus admin-only write operations. The individual
    // handlers enforce the accountant/admin split.
    let finance = Router::new()
        .route("/accounting/accounts", get(accounting::get_accounts))
        .route("/accounting/summary", get(accounting::get_summary))
        .route("/accounting/trial-balance", get(accounting::get_trial_balance))
        .route(
            "/accounting/profit-and-loss",
            get(accounting::get_profit_and_loss),
        )
        .route(
            "/accounting/balance-sheet",
            get(accounting::get_balance_sheet),
        )
        .route("/accounting/journal", get(accounting::list_journal))
        .route("/accounting/periods", get(accounting::get_periods))
        .route(
            "/accounting/periods/:name/checklist",
            get(accounting::get_close_checklist),
        )
        .route("/accounting/reconciliation", get(accounting::get_reconciliation))
        .route("/accounting/settings", put(accounting::update_settings))
        .route(
            "/accounting/manual-journal",
            post(accounting::post_manual_journal),
        )
        .route(
            "/accounting/opening-balances",
            post(accounting::post_opening_balances),
        )
        .route("/accounting/post-pending", post(accounting::post_pending))
        .route(
            "/accounting/periods/:name/close",
            post(accounting::close_period),
        )
        .route(
            "/accounting/periods/:name/reopen",
            post(accounting::reopen_period),
        )
        .route_layer(from_fn_with_state(state.clone(), auth_middleware));

    let api = Router::new()
        .route("/auth/login", post(login))
        .merge(authenticated)
        .merge(admin)
        .merge(finance);

    let app = Router::new()
        .merge(
            SwaggerUi::new("/swagger-ui")
                .url("/api-doc/openapi.json", ApiDoc::openapi()),
        )
        .nest("/api", api)
        .nest_service("/uploads", ServeDir::new(&uploads_dir))
        .leptos_routes(&state, leptos_routes, frontend::App)
        .fallback_service(ServeDir::new(leptos_options.site_root.clone()))
        // Allows the Flutter web build to call the API from its dev-server origin.
        .layer(CorsLayer::permissive());

    let app = app.with_state(state);

    let host = env::var("FASTSALES_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = env::var("FASTSALES_PORT").unwrap_or_else(|_| "3000".to_string());
    let listen_address = format!("{host}:{port}");
    println!("Listening on http://{listen_address}");
    let listener = tokio::net::TcpListener::bind(&listen_address)
        .await
        .expect("listener bind failed");
    axum::serve(listener, app)
        .await
        .expect("server failed");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn write_openapi_json() {
        let doc = ApiDoc::openapi();
        let json = doc.to_pretty_json().expect("Failed to serialize OpenAPI doc");
        let mut path = std::env::current_dir().unwrap();
        path.push(".."); // Go to parent (project root)
        path.push("openapi.json"); // This might be fastsales/backend/../openapi.json -> fastsales/openapi.json
        // actually let's just use ".."
        
        let path = std::path::Path::new("../openapi.json");
        let mut file = std::fs::File::create(&path).expect("Failed to create openapi.json");
        file.write_all(json.as_bytes()).expect("Failed to write openapi.json");
        println!("OpenAPI JSON written to {:?}", path);
    }
}
