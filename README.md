# FastSales

FastSales is a sales management system with a Rust API, a Leptos web interface, and a Flutter mobile client. It provides authentication, product and customer records, multi-item sales transactions, staff management, image uploads, and sales reporting backed by PostgreSQL.

## Features

### Web application

- Staff login and profile
- Product management with pricing, product type, description, and custom details
- Stock management with shops/warehouses, per-location stock levels, adjustments, transfers, and an auditable movement history
- Automatic stock reduction for physical products on every sale, using the staff member's assigned location
- Double-entry accounting: chart of accounts, journal, trial balance, profit & loss, balance sheet, fiscal periods, and subledger reconciliation
- Weighted-average inventory costing with automatic cost of goods sold on every sale
- Configurable taxation (Ghana NHIL/GETFund/COVID-19/VAT) with per-line tax snapshots and VAT invoice numbering
- Split tender and multi-method payments, with any unpaid balance recorded as a receivable
- Transaction voiding with a required reason, automatic stock restoration, and a balanced journal reversal
- Customer management with optional middle name and custom customer details
- Sales transaction creation, editing, deletion, and detail views
- Legacy single-item sales support
- Paginated Transactions browser with search, date and store filters, customer/cashier/store columns, and click-through details
- Sales History page (`/transactions-history`) with start/end date pickers for admins and POS staff, and a **Download Report** button that exports the filtered period as a branded PDF sales report
- Staff management with Admin/Accountant/POS roles, location assignment, and staff transaction history
- Business settings for the receipt business name, farewell message, tax identity, and the `Enable Taxation` switch
- Dedicated POS portal with a product cart, payment method selection, tendered amount and change, and paginated recent sales (10 per page)
- POS store selection: staff choose the store they are selling from after login; stock, sales and recent POS transactions stay scoped to that store for the session
- Print-ready 80mm receipt view with business identity, invoice number, tax breakdown, tender lines, and browser printing from POS success and Transaction Details
- Dashboard views with a store picker and a per-store breakdown of today's sales
- Sales reports with date and store filters, top products, and sales summaries
- Swagger UI and generated OpenAPI documentation

### Mobile application

- JWT login and secure token storage
- Dashboard with the current staff member's sales for the day
- Product browsing and management
- Sales entry and sales history, with sales deducted from the staff member's assigned location stock
- Offline sales: the POS keeps working without a connection, caches products/customers/staff, and syncs queued sales automatically when the connection returns
- Session store selection for the POS, with cached locations and per-store stock for offline sales
- Profile and sign-out flows
- Configurable API base URL
- Currency symbol display

## Project structure

```text
backend/    Axum HTTP API, authentication, PostgreSQL access, and SSR integration
frontend/   Leptos web application compiled to WebAssembly
shared/     Shared Rust models used by the web frontend and backend
mobile/     Flutter mobile application
uploads/    Uploaded files served by the backend
Dockerfile  Multi-stage image for the backend and Leptos web UI
compose.yaml  Local development stack
```

The Cargo workspace contains `backend`, `frontend`, and `shared`.

## Technology

- Rust edition 2024
- Axum 0.7
- SQLx with PostgreSQL
- Argon2 password hashing
- JSON Web Tokens
- Utoipa/OpenAPI and Swagger UI
- Leptos 0.6
- Flutter/Dart

## Requirements

- Stable Rust toolchain
- `cargo-leptos` for Leptos development and production builds
- Flutter SDK 3.x with Dart 3.8 or newer for the mobile application
- PostgreSQL 16 or newer, or Docker with Compose v2 (which provides it)

## Run with Docker Compose

The quickest way to run the API and web UI on a development machine:

```bash
cp .env.example .env   # optional; sensible defaults are built in
docker compose up --build
```

Then open:

- Web UI: `http://localhost:3000`
- Swagger UI: `http://localhost:3000/swagger-ui/`
- OpenAPI JSON: `http://localhost:3000/api-doc/openapi.json`

Sign in with the seeded account `admin` / `password123`.

Compose starts two services:

- `db`: PostgreSQL 16 with database `fastsales` and user/password `fastsales`
- `app`: the release backend and Leptos WASM bundle, running as a non-root user

PostgreSQL data and uploaded files persist in named volumes:

- `fastsales-db` mounted at `/var/lib/postgresql/data`
- `fastsales-uploads` mounted at `/app/uploads`

The app waits for PostgreSQL to report healthy before starting and applies migrations automatically.

Useful commands:

```bash
docker compose up --build -d      # build and run in the background
docker compose logs -f app        # follow logs
docker compose down               # stop the stack, keep data
docker compose down -v            # stop and delete PostgreSQL data and uploads
docker compose up --build -d --force-recreate   # rebuild after code changes
```

`make docker-up`, `make docker-down`, `make docker-rebuild`, and `make docker-logs` wrap these commands.

The first build compiles the Rust workspace and downloads dependencies, so it can take several minutes. Later builds reuse the Cargo caches. If you change `WASM_BINDGEN_VERSION` in the `Dockerfile`, keep it in sync with the `wasm-bindgen` version in `Cargo.lock`.

Compose maps container port `3000` to host port `3000` by default; override with `FASTSALES_PORT` in `.env`. PostgreSQL is exposed on host port `5432` by default; override with `POSTGRES_PORT` if that port is already in use. For devices on the same network, use the host machine's IP address. For the Android emulator, use `http://10.0.2.2:3000`.

To inspect the database:

```bash
docker compose exec db psql -U fastsales -d fastsales
```

## Backend setup

Start PostgreSQL first. If you do not have one locally, run only the database service:

```bash
docker compose up -d db
```

Then start the backend from the repository root:

```bash
cargo run --bin backend
```

The server listens on `http://127.0.0.1:3000` and connects to
`postgres://fastsales:fastsales@localhost:5432/fastsales` by default.

On startup, the backend:

1. Connects to the configured PostgreSQL database.
2. Applies migrations from `backend/migrations/`.
3. Seeds the default staff account.
4. Starts the API, Swagger UI, upload endpoint, and Leptos routes.

Migrations are applied with `sqlx::migrate!()`.

## Web frontend setup

Install the Leptos command-line tool:

```bash
cargo install cargo-leptos
```

Run the web application with live reload:

```bash
cargo leptos watch
```

Build the production frontend:

```bash
cargo leptos build --release
```

The Leptos site configuration writes generated assets under `target/site/pkg`.

The Docker image produces the same layout without requiring `cargo-leptos` locally: it compiles `frontend` for `wasm32-unknown-unknown`, runs `wasm-bindgen`, copies the CSS and assets into `target/site`, and runs the release `backend` binary.

## Mobile setup

```bash
cd mobile
flutter pub get
flutter run
```

The API base URL is defined in `mobile/lib/config.dart`:

```dart
const String baseUrl = String.fromEnvironment(
  'API_BASE_URL',
  defaultValue: 'http://127.0.0.1:3000',
);
```

When running on an Android emulator, use an address reachable from the emulator, commonly `http://10.0.2.2:3000`. For a physical device, use the backend host's LAN IP address and ensure port `3000` is reachable.

Override the API address at run time:

```bash
flutter run --dart-define=API_BASE_URL=http://10.0.2.2:3000
```

To preview the app as a web build against a local backend:

```bash
flutter run -d web-server --web-port=8088 \
  --dart-define=API_BASE_URL=http://127.0.0.1:3000
```

The backend enables permissive CORS so Flutter web builds can call the API from their dev-server origin.

## POS location selection

When a staff member opens the POS (the web `/pos` portal or the mobile Sales screen) they
must first choose the store they are selling from:

- The picker lists all **active locations**. The choice is fixed for that session and is cleared
  on login and logout; the web stores it in `sessionStorage` (a new tab prompts again) and the
  mobile app keeps it in memory (an app restart prompts again).
- The chosen location is sent as `location_id` on every sale and is used for stock checks and
  deduction, weighted-average cost of goods sold, invoice numbering, payments and ledger
  posting.
- `/api/stock/me?location_id=…` returns that store's stock, and the POS caps cart quantities to
  it. The server still validates stock at checkout (HTTP 409).
- Recent POS sales are filtered to the store as well. POS-role users land straight on the POS
  after login; admins/accountants choose a store when they open it.
- A sale keeps the store it was captured at, including offline mobile sales that sync later. If
  the store is deactivated before the sync, the sale is retained as failed for review.

## Offline mode (mobile)

The mobile app keeps recording sales when the device has no connection:

- The product catalogue, customer list, and signed-in staff profile are cached on the device after a successful login or connectivity refresh. The POS product search and customer picker fall back to these snapshots when the API is unreachable.
- Tapping **Complete Sale** while offline stores the sale in a local outbox and shows "sale saved on this device". The cart's unit prices are captured with the sale, so later catalogue price changes do not alter what the customer was charged.
- When connectivity returns (or on app resume, re-login, or a manual **Retry now**), queued sales are posted to `POST /api/sales_transactions` in the order they were captured. Each sale keeps its original receipt number, which the backend uses as an idempotency key, so retries never create duplicates.
- An app-wide banner shows offline/pending/failed state. Tapping it lists queued sales, with retry and (for failed entries) discard actions.
- A sale the server rejects (for example, insufficient stock or a closed accounting period) is kept as **failed** with the server's reason rather than discarded. If a different staff member signs in on the device, their queued sales are blocked until the original staff member returns rather than being reassigned.
- The one-hour JWT may expire while sales are queued. The queue is preserved across sign-out and sign-in; after re-authentication the pending sales sync automatically.
- Sync only runs while the app is open (mobile OSes suspend background timers); reopening or reconnecting resumes it. Clearing app data or reinstalling removes unsynced sales.

## Receipt printing (mobile)

The mobile app prints receipts on a 58 mm thermal roll through the Android print framework:

- Completing a sale opens the system print dialog with a PDF receipt (turn it off under **Profile → Receipt printing → Print after each sale**). The same receipt is always available from the **Print** action in the success message and under **Sales History → transaction → Print receipt**.
- The receipt carries the business name, address, phone, TIN/VAT from **Settings**, the receipt and invoice numbers, store, cashier, customer, item lines, tax breakdown, payments, and the farewell message.
- Queued (offline) sales print from the device copy and are marked **NOT SYNCED YET**; reprints from history are marked **COPY**.
- Android has no silent-print API for third-party apps, so the dialog is confirmed with one tap on the remembered printer. Devices whose printer is exposed only as an Android print service (such as the H10S receipt plugin) work without extra setup.
- The PDF is sized from the content and ends with 10 mm of blank paper (`ReceiptDocumentBuilder.trailingFeedMm`), because the print head cannot reach the tear bar and the last line would otherwise be clipped.
- Receipts use the PDF standard font, so non-Latin-1 characters (for example `₵`) may not render; keep the currency symbol to `GHS`-style ASCII.

## Configuration

Environment variables can be set before starting the backend:

| Variable | Default | Description |
| --- | --- | --- |
| `DATABASE_URL` | `postgres://fastsales:fastsales@localhost:5432/fastsales` | PostgreSQL connection URL |
| `JWT_SECRET` | `dev-secret` | Secret used to sign and verify JWT bearer tokens |
| `PASSWORD_PEPPER` | Empty string | Additional secret included in staff password hashing |
| `CURRENCY_SYMBOL` | `GHS` | Currency symbol exposed to the mobile application |
| `SEED_DATA` | `true` | Populate demo master data when the seed migration runs for the first time |
| `FASTSALES_HOST` | `127.0.0.1` | Interface the Axum server binds to (container uses `0.0.0.0`) |
| `FASTSALES_PORT` | `3000` | Local TCP port used by the Axum server |

Docker Compose also reads `POSTGRES_DB`, `POSTGRES_USER`, `POSTGRES_PASSWORD`, and `POSTGRES_PORT` (defaults: `fastsales`, `fastsales`, `fastsales`, `5432`). These configure the `db` service and are interpolated into the app's `DATABASE_URL`.

Development example:

```bash
export DATABASE_URL="postgres://fastsales:fastsales@localhost:5432/fastsales"
export JWT_SECRET="replace-this-development-secret"
export PASSWORD_PEPPER=""
export CURRENCY_SYMBOL="GHS"
cargo run --bin backend
```

Production example:

```bash
export DATABASE_URL="postgres://fastsales:change-me@db.internal:5432/fastsales"
export JWT_SECRET="a-long-random-production-secret"
export PASSWORD_PEPPER="a-long-random-production-pepper"
cargo run --release --bin backend
```

Use strong, stable secrets in deployed environments. Changing `PASSWORD_PEPPER` prevents existing password hashes from being verified, so changing it requires rehashing or resetting staff passwords.

Compose interpolates `POSTGRES_DB`, `POSTGRES_USER`, and `POSTGRES_PASSWORD` into both the database service and the app's `DATABASE_URL`. Use URL-safe characters in the password, or percent-encode reserved characters.

## Roles and access

Staff accounts have one of three roles:

| Role | Access |
| --- | --- |
| `admin` | Full system: dashboard, products, customers, stock management, locations, all sales, reports, accounting, staff management, settings, and uploads |
| `accountant` | Read-only finance: the accounting pages and statements, plus reference data. Cannot change sales, products, staff, or settings |
| `pos` | POS portal and personal history: browse products/customers, register sales at their assigned location, and review their own transactions by date |

Role rules:

- The role is stored on the staff record and embedded in the JWT at login.
- Admin-only API routes return `403 Forbidden` for POS accounts.
- POS accounts can read products and customers so they can build a sale, but cannot create, update, or delete them.
- POS accounts can only read their own staff transactions and sales summary.
- POS accounts must be assigned to an active location. Sales deduct stock from that location.
- POS users are redirected to `/pos` after login; the web UI hides admin navigation and guards admin routes.
- Accounting endpoints require the `admin` or `accountant` role. Only `admin` can post manual journals, opening balances, or change accounting settings.
- New staff default to the `pos` role. Existing accounts are migrated to `pos`, except the seeded `admin` account which is promoted to `admin`.
- `accountant` accounts can read the books but cannot post manual journals, change accounting settings, void sales, or edit operational data. They land on `/accounting` after login and see only finance navigation.

To create an admin, set the role to `admin` in the staff form or API payload:

```json
{
  "first_name": "Ama",
  "last_name": "Admin",
  "mobile_number": "0200000000",
  "photo_link": "",
  "staff_id": "staff-0002",
  "username": "ama",
  "password": "change-me",
  "role": "admin"
}
```

## Stock management

Stock is tracked per location rather than as a single product-wide number.

- **Locations** are shops or warehouses. The migration creates one `Main Store` location and assigns existing staff, sales, and stock to it.
- **Stock levels** store the quantity of each physical product at each location. `products.stock` remains available in API responses as the maintained total across all locations.
- **Stock movements** are append-only audit records for initial stock, adjustments, transfers, sales, and sale voids. Each movement stores the reason, actor, locations, and item snapshots.
- **Service products** do not participate in stock. They can be sold without a stock check.

Admin web pages live under `/stock`:

| Page | Purpose |
| --- | --- |
| `/stock/locations` | Create and edit shops/warehouses; deactivate locations that are empty, unassigned, and not the last active location |
| `/stock/levels` | View stock by location and record multi-line increases or decreases with a reason |
| `/stock/transfers` | Move multiple products between locations with a reason |
| `/stock/movements` | Filter and browse the complete movement history |

Staff are assigned a location in the Staff form. Sales use the responsible staff member's location, set the sale branch from that location, and deduct stock atomically inside the sale transaction. POS and mobile clients receive `409 Conflict` when location stock is insufficient. Duplicate POS receipt numbers at the same location return the existing sale without deducting stock twice.

Stock is valued at moving weighted average per location and product. Each inbound movement carries a unit cost (the product cost, or the cost supplied on an adjustment), and each outbound movement removes value at the location's current average, flushing the whole remaining value when the last unit leaves. This keeps `stock_levels.value_cents` aligned with the Inventory account in the ledger.

Transaction Details includes **Void Transaction** for admins. Voiding requires a reason, restores physical stock at its original cost, writes a `sale_void` movement, posts a balanced journal reversal, reverses the recorded payments, and freezes the sale with `status = voided`. Nothing is deleted.

A posted sale is immutable: editing or deleting its lines returns `409 Conflict`. Corrections are made by voiding and re-issuing.

## Accounting

FastSales keeps a double-entry general ledger alongside the operational data. The journal is append-only, every entry balances, and every business event that moves money or value posts through one posting service.

### How sales reach the ledger

For each sale the server prices the basket itself, so the document, the journal, and the receipt can never disagree:

1. Line gross = `quantity x unit price - line discount` (tax-inclusive).
2. When taxation is enabled, the gross is split into a net amount and each levy, using largest-remainder rounding so the parts add back to the gross exactly.
3. Stock leaves at the location's weighted average cost and becomes cost of goods sold.
4. Payments are recorded as tender; any shortfall becomes a receivable.

The resulting entry is:

```
Dr  Cash / Bank / Mobile Money / Card   amount tendered
Dr  Accounts Receivable                 unpaid balance
Dr  Sales Discounts                     total line discounts
    Cr  Sales Revenue                   net revenue plus discounts
    Cr  VAT / NHIL / GETFund / COVID    output tax components
    Cr  Inventory                       cost of goods sold
Dr  Cost of Goods Sold                  cost of goods sold
```

Stock adjustments post `Dr/Cr Inventory` against `5200 Inventory Adjustments`. Sales without recorded tender are treated as cash sales, matching what the POS and mobile clients assume.

### Taxation

`Enable Taxation` lives on `/settings` next to the business identity fields. When it is on, `business_settings.tax_enabled` is `true`, the tax code assigned to each product is applied, and receipts print the tax breakdown plus the TIN and VAT number.

- Enabling requires a TIN and a VAT number.
- The switch is forward-only, with the effective date stored in `tax_enabled_from`, so a period that was invoiced without VAT is never restated.
- Rates live in `tax_components` and are effective-dated, so a rate change does not alter posted history.
- The seeded `GH_STANDARD` code compounds NHIL 2.5%, GETFund 2.5% and COVID-19 1% on the net value, then VAT 15% on the net plus those levies.

### Pages and endpoints

The admin sidebar links to `/accounting`, organised in tabs:

| Tab | Endpoint | Purpose |
| --- | --- | --- |
| Overview | `GET /api/accounting/summary` and `GET /api/accounting/reconciliation` | Posting status, cash, receivables, inventory value, period revenue, and ledger-to-subledger reconciliation |
| Journal | `GET /api/accounting/journal` | Entry list with drill-down lines, source document, and posting user |
| Trial Balance | `GET /api/accounting/trial-balance` | Debits and credits per account for a date range |
| Profit & Loss | `GET /api/accounting/profit-and-loss` | Revenue, cost of sales, gross profit, expenses, and net profit |
| Balance Sheet | `GET /api/accounting/balance-sheet` | Assets, liabilities, and equity with current-period earnings |
| Periods | `GET /api/accounting/periods` | Monthly fiscal periods and their status |
| Chart of Accounts | `GET /api/accounting/accounts` | The postable accounts used by the posting rules |

Write endpoints are admin-only:

| Endpoint | Purpose |
| --- | --- |
| `POST /api/accounting/opening-balances` | Post go-live balances; any difference is parked in `3000 Opening Balance Equity` |
| `POST /api/accounting/manual-journal` | Post a balanced adjusting entry |
| `POST /api/accounting/post-pending` | Catch up sales that were recorded while posting was disabled |
| `PUT /api/accounting/settings` | Enable posting, set the go-live date and fiscal year start |
| `POST /api/accounting/periods/{name}/close` and `/reopen` | Close or reopen a month |

`GET /api/accounting/payment-methods` and `GET /api/accounting/tax-codes` are available to every authenticated staff member because the POS needs them to take payment and price tax.

### Go-live runbook

Posting starts disabled so no figures are invented. Admins run the whole sequence from the **Ledger go-live** card at the top of Accounting -> Overview:

1. Set product unit costs and tax codes in `/products`.
2. Open `/settings` and fill in the TIN, VAT number, address, and contact details.
3. In the card, pick a **Go-live date** and save it. Nothing else can proceed until it is set, because without it the catch-up would try to journal the entire sales history.
4. Review the **Opening balances** lines. The Inventory row is prefilled from the reconciliation gap and a cash row is suggested; adjust both, then post. Any imbalance is parked in `3000 Opening Balance Equity` and the form shows the plug before you submit.
5. Click **Post pending sales (N)** to journal everything recorded while posting was off. Above 500 sales it asks you to run it again rather than looping.
6. Click **Enable posting**. The switch is one-way: once on it cannot be turned off from the UI, so the ledger never silently stops recording.
7. Confirm the Overview reports "Ledger and subledger agree" and the balance sheet states "Assets equal liabilities plus equity".

The API equivalents are `PUT /api/accounting/settings`, `POST /api/accounting/opening-balances`, and `POST /api/accounting/post-pending`, for automation. Opening balances are one entry per fiscal year: a repeated submission returns `409` naming the existing entry instead of posting a second set, which matters because the journal is append-only.

Sales dated before `go_live_date` are excluded from posting and from the close checklist, so historic demo or migrated data never blocks a period close.

A sale attempted while its accounting period is closed is not recorded at all: the whole transaction rolls back. The POS reports it as a ledger rejection rather than a stock problem.

### Fiscal control

- Posting takes a shared lock on the target fiscal period, and closing takes an exclusive lock, so a close cannot race a posting.
- Closing a period is blocked while unposted sales remain in it.
- The journal rejects `UPDATE` and `DELETE` at the database level; corrections are reversals.
- Invoice and credit-note numbers come from `invoice_sequences`, locked per location and fiscal year.
- `journal_entries` is unique on `(source_type, source_id, kind)`, so retries and catch-up runs never double-post.

## Business settings

Admins can open `/settings` to set the details printed on receipts:

| Setting | Default |
| --- | --- |
| Name of Business | `Myvlon Supermarket Chain` |
| Receipt Farewell Message | `Thanks for your Business!` |
| TIN | empty |
| VAT Number | empty |
| Address, Phone, Email | empty |
| Timezone | `Africa/Accra` |
| Enable Taxation | off |

Blank business name and farewell values fall back to the defaults. Receipts display the business name as the heading, the branch, the tax identity when taxation is enabled, the staff member who served the transaction, the invoice number, the tax breakdown, the tender lines, and the farewell message at the bottom. Existing receipts pick up the latest settings when opened.

The timezone decides which calendar day a sale posts on, so a late-evening sale lands in the correct fiscal period.

## Seed data

The `0011_seed_data.sql` migration populates demo master data when `SEED_DATA` is `true` (the default). It adds:

- Locations: Airport Shop and Central Warehouse
- A POS account: `pos` / `pos12345`, assigned to Main Store
- Customers: Ama Mensah, Kofi Boateng, and Adjoa Owusu
- Physical products with stock at Main Store and Airport Shop plus a delivery service
- Initial stock movements for the seeded stock
- Two demo sales with receipt items, so the dashboard, transactions, and receipt views have data
- Unit costs (65% of list price) and the `GH_STANDARD` tax code on every physical product (`0017_seed_costs_and_tax.sql`), so inventory is valued and sales are taxed out of the box

The seeded install also **opens the books**: `0020_seed_accounting.sql` costs the demo sale lines, and on first boot the backend posts the opening entry (stock as capital introduced) and journals the demo sales before enabling posting. Accounting therefore comes up reconciled and balanced rather than waiting for a go-live ritual, and the Overview card reads "No pending sales".

That bootstrap only ever runs against an empty journal, so it never overrides an operator who has posted or turned posting off; and it is all-or-nothing, so a failure leaves the ledger untouched and the go-live card becomes the fallback.

Set `SEED_DATA=false` before the first migration to start with an empty catalogue:

```bash
SEED_DATA=false docker compose up -d --build
```

With `SEED_DATA=false` the catalogue **and** the ledger stay empty, and posting stays off: a real business opens its own books through the go-live card, because only it knows its opening balances. The seed bootstrap does not run in that mode.

Re-seeding an existing database does not retro-open its books — the identity is tied to an empty journal, so recreate the volume (`docker compose down -v`) to see the seeded ledger again.

When running outside Compose, set the same environment variable before starting the backend. The migration reads it through the PostgreSQL `fastsales.seed_data` setting. Changing `SEED_DATA` after the seed migration has already run does not remove existing data.

## Deploy to Azure

GitHub Actions deploys the backend, web UI, PostgreSQL, and supporting Azure resources through [.github/workflows/deploy-azure.yml](.github/workflows/deploy-azure.yml). The workflow:

1. Signs in to Azure using GitHub OIDC.
2. Deploys [infra/main.bicep](infra/main.bicep).
3. Builds and pushes the Docker image to Azure Container Registry.
4. Updates the Azure Container App and waits for the backend health endpoint.
5. Builds the Android APK with `API_BASE_URL` set to the deployed Azure backend URL.
6. Uploads the APK as the `fastsales-android-apk` workflow artifact.

Required repository secrets:

- `AZURE_CLIENT_ID`
- `AZURE_TENANT_ID`
- `AZURE_SUBSCRIPTION_ID`
- `AZURE_DB_ADMIN_PASSWORD`
- `AZURE_JWT_SECRET`

See [infra/README.md](infra/README.md) for resource details and the OIDC setup. The workflow uses the `production` environment and runs on pushes to `main` or by manual dispatch.

## Authentication

The migration seeds one default staff account:

- Username: `admin`
- Password: `password123`

Change or remove the seeded account before deploying to a shared or production environment.

Log in:

```bash
curl -X POST http://127.0.0.1:3000/api/auth/login \
  -H "Content-Type: application/json" \
  -d '{"username":"admin","password":"password123"}'
```

The response contains a one-hour JWT. Send it as a bearer token:

```bash
curl http://127.0.0.1:3000/api/products \
  -H "Authorization: Bearer <token>"
```

`/api/auth/login` is public. Most management and report routes require bearer authentication. Uploaded files are served from `/uploads/{filename}`.

## API overview

| Area | Endpoints |
| --- | --- |
| Authentication | `POST /api/auth/login`, `GET /api/auth/profile` |
| Products | Any staff: `GET /api/products`, `GET /api/products/:id`; admin only: `POST`, `PUT`, `DELETE` |
| Customers | Any staff: `GET /api/customers`, `GET /api/customers/:id`; admin only: `POST`, `PUT`, `DELETE` |
| Sales items | Any staff: `POST /api/sales`; admin only: `GET /api/sales`, `GET/PUT/DELETE /api/sales/:id` |
| Sales transactions | Any staff: `GET/POST /api/sales_transactions` (an optional `location_id` on the sale selects the selling store) (POS results are limited to their own records), `GET /api/sales_transactions/:id` (POS only own); admin only: `DELETE /api/sales_transactions/:id` (void with a required reason) |
| Locations | Any staff: `GET /api/locations/available` (active stores for the POS picker); admin only: `GET/POST /api/locations`, `PUT/DELETE /api/locations/:id` |
| Stock | Admin only: `GET /api/stock`, `POST /api/stock/adjustments`, `POST /api/stock/transfers`, `GET /api/stock/movements`; any authenticated staff: `GET /api/stock/me` (optional `location_id`) |
| Sales reports | Admin only: today's/weekly stats, top products, product sales summaries, and the per-store breakdown; every report accepts an optional `location_id` filter |
| Sales report PDF | Any staff: `GET /api/reports/sales.pdf?start_date=&end_date=` (optional `location_id`, `query`; POS accounts are limited to their own sales). Returns `application/pdf` as a download |
| Staff | Admin only: `GET/POST /api/staff`, `GET/DELETE /api/staff/:id`; any staff: update own profile via `PUT /api/staff/:id` (role and location cannot be changed by POS staff) |
| Files | Admin only: `POST /api/upload` |
| Configuration | Any staff: `GET /api/currency`, `GET /api/settings`, `GET /api/accounting/payment-methods`, `GET /api/accounting/tax-codes`; admin only: `PUT /api/settings` |
| Accounting | Admin and accountant: `GET /api/accounting/accounts`, `/summary`, `/journal`, `/trial-balance`, `/profit-and-loss`, `/balance-sheet`, `/periods`, `/reconciliation`; admin only: `PUT /api/accounting/settings`, `POST /api/accounting/manual-journal`, `POST /api/accounting/opening-balances`, `POST /api/accounting/post-pending`, `POST /api/accounting/periods/:name/close`, `POST /api/accounting/periods/:name/reopen` |

The following report routes are exposed by the backend:

- `GET /api/sales/stats/today`
- `GET /api/sales/stats/week`
- `GET /api/sales/stats/top_products` (legacy alias: `/api/sales_stats/top_products`)
- `GET /api/sales/stats/by_product`
- `GET /api/sales/stats/by_location` — today's (or the requested range's) totals grouped by store
- `GET /api/sales/stats/by_staff` (POS accounts are limited to their own summary)
- `GET /api/staff/:id/transactions` (POS accounts are limited to their own transactions)
- `GET /api/reports/sales.pdf` — the exported Sales History report described below

Every route above accepts an optional `location_id` query parameter, as does
`GET /api/sales_transactions`. Omitting it reports on all stores, which is the default in
the web interface. The store filter only ever narrows what the caller's role already
allows, so a POS account still sees nothing but its own sales. `Sales Count` is a count of
transactions, not of line items.

### Sales History PDF report

**Download Report** on `/transactions-history` calls `GET /api/reports/sales.pdf` with the dates in the
filter panel and saves `fastsales-sales-report-<start>-to-<end>.pdf`. The server renders the PDF (A4,
`printpdf`, built-in Helvetica, logo embedded from `frontend/assets/fs_logo.png`), so the download works
the same in every browser and needs no client-side PDF library:

- Header band with the logo, business identity (address, phone, TIN, VAT number) and the period.
- Meta strip: period, stores covered, generation timestamp, and who generated it.
- Summary cards: transactions, gross sales, discounts, tax included in the sales, net sales, average sale.
- Top products by revenue with quantity, revenue and share.
- Every transaction in the period with the same filters as the page (date, receipt, customer, cashier,
  channel, total); voided sales are listed and tagged **VOID** but excluded from all totals.
- The business farewell message and `Page X of Y` on every page.

POS accounts get a report of their own sales only, exactly like the on-screen list. The report is capped
at 2 000 transactions, and a note is printed when the period exceeds that.

## API documentation

When the backend is running:

- Swagger UI: `http://127.0.0.1:3000/swagger-ui/`
- OpenAPI JSON: `http://127.0.0.1:3000/api-doc/openapi.json`
- Generated debug OpenAPI file: `openapi.json` in the repository root

The API uses integer cents for prices and totals. A sale request may omit all money fields: the server prices the basket from the product catalogue, applies the tax rules, and computes the totals.

## Database

The default database is PostgreSQL at `postgres://fastsales:fastsales@localhost:5432/fastsales`. Set `DATABASE_URL` to point at another PostgreSQL instance. Compose provisions the database automatically.

This version is PostgreSQL-only. A previously created local `fastsales.db` SQLite file is not read or migrated.

Identifiers are stored as PostgreSQL `UUID`, sale timestamps as `TIMESTAMPTZ`, customer birth dates as `DATE`, and money/quantity values as `BIGINT` cents.

The migrations define:

- Products and product details
- Customers and customer details
- Sale items and parent sales transactions
- Staff accounts with role and location assignment
- Business receipt settings
- Locations (shops and warehouses)
- Per-location stock levels and append-only stock movements
- Optional customer assignments
- Stored product names and prices on sale items
- Product unit costs and tax codes, plus weighted-average inventory value per stock level
- A chart of accounts, fiscal periods, and an append-only journal with balance triggers
- Tax codes and effective-dated tax components
- Payment methods and append-only payments
- Sale status, invoice numbers, and invoice sequences
- Immutable posted sales and void-and-replace sale lines
