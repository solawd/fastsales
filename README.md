# FastSales

FastSales is a sales management system with a Rust API, a Leptos web interface, and a Flutter mobile client. It provides authentication, product and customer records, multi-item sales transactions, staff management, image uploads, and sales reporting backed by PostgreSQL.

## Features

### Web application

- Staff login and profile
- Product management with pricing, product type, description, and custom details
- Stock management with shops/warehouses, per-location stock levels, adjustments, transfers, and an auditable movement history
- Automatic stock reduction for physical products on every sale, using the staff member's assigned location
- Transaction voiding with a required reason and automatic stock restoration
- Customer management with optional middle name and custom customer details
- Sales transaction creation, editing, deletion, and detail views
- Legacy single-item sales support
- Paginated Transactions browser with search, date filters, customer/cashier columns, and click-through details
- Transactions History page with start/end date pickers, available to admins and POS staff
- Staff management with Admin/POS roles, location assignment, and staff transaction history
- Business settings for the receipt business name and farewell message
- Dedicated POS portal with a product cart and paginated recent sales (10 per page)
- Print-ready 80mm receipt view with browser printing from POS success and Transaction Details
- Dashboard views
- Sales reports with date filters, top products, and sales summaries
- Swagger UI and generated OpenAPI documentation

### Mobile application

- JWT login and secure token storage
- Dashboard with the current staff member's sales for the day
- Product browsing and management
- Sales entry and sales history, with sales deducted from the staff member's assigned location stock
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

Staff accounts have one of two roles:

| Role | Access |
| --- | --- |
| `admin` | Full system: dashboard, products, customers, stock management, locations, all sales, reports, staff management, settings, and uploads |
| `pos` | POS portal and personal history: browse products/customers, register sales at their assigned location, and review their own transactions by date |

Role rules:

- The role is stored on the staff record and embedded in the JWT at login.
- Admin-only API routes return `403 Forbidden` for POS accounts.
- POS accounts can read products and customers so they can build a sale, but cannot create, update, or delete them.
- POS accounts can only read their own staff transactions and sales summary.
- POS accounts must be assigned to an active location. Sales deduct stock from that location.
- POS users are redirected to `/pos` after login; the web UI hides admin navigation and guards admin routes.
- New staff default to the `pos` role. Existing accounts are migrated to `pos`, except the seeded `admin` account which is promoted to `admin`.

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

Transaction Details includes **Void Transaction** for admins. Voiding requires a reason, restores physical stock, writes a `sale_void` movement, and removes the sale.

## Business settings

Admins can open `/settings` to set the details printed on receipts:

| Setting | Default |
| --- | --- |
| Name of Business | `Myvlon Supermarket Chain` |
| Receipt Farewell Message | `Thanks for your Business!` |

Blank values fall back to these defaults. Receipts display the business name as the heading, the staff member who served the transaction, and the farewell message at the bottom. Existing receipts pick up the latest settings when opened.

## Seed data

The `0011_seed_data.sql` migration populates demo master data when `SEED_DATA` is `true` (the default). It adds:

- Locations: Airport Shop and Central Warehouse
- A POS account: `pos` / `pos12345`, assigned to Main Store
- Customers: Ama Mensah, Kofi Boateng, and Adjoa Owusu
- Physical products with stock at Main Store and Airport Shop plus a delivery service
- Initial stock movements for the seeded stock
- Two demo sales with receipt items, so the dashboard, transactions, and receipt views have data

Set `SEED_DATA=false` before the first migration to start with an empty catalogue:

```bash
SEED_DATA=false docker compose up -d --build
```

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
| Sales transactions | Any staff: `GET/POST /api/sales_transactions` (POS results are limited to their own records), `GET /api/sales_transactions/:id` (POS only own); admin only: `DELETE /api/sales_transactions/:id` (void with a required reason) |
| Locations | Admin only: `GET/POST /api/locations`, `PUT/DELETE /api/locations/:id` |
| Stock | Admin only: `GET /api/stock`, `POST /api/stock/adjustments`, `POST /api/stock/transfers`, `GET /api/stock/movements`; any authenticated staff: `GET /api/stock/me` |
| Sales reports | Admin only: today's/weekly stats, top products, and product sales summaries |
| Staff | Admin only: `GET/POST /api/staff`, `GET/DELETE /api/staff/:id`; any staff: update own profile via `PUT /api/staff/:id` (role and location cannot be changed by POS staff) |
| Files | Admin only: `POST /api/upload` |
| Configuration | Any staff: `GET /api/currency`, `GET /api/settings`; admin only: `PUT /api/settings` |

The following report routes are exposed by the backend:

- `GET /api/sales/stats/today`
- `GET /api/sales/stats/week`
- `GET /api/sales/stats/top_products` (legacy alias: `/api/sales_stats/top_products`)
- `GET /api/sales/stats/by_product`
- `GET /api/sales/stats/by_staff` (POS accounts are limited to their own summary)
- `GET /api/staff/:id/transactions` (POS accounts are limited to their own transactions)

## API documentation

When the backend is running:

- Swagger UI: `http://127.0.0.1:3000/swagger-ui/`
- OpenAPI JSON: `http://127.0.0.1:3000/api-doc/openapi.json`
- Generated debug OpenAPI file: `openapi.json` in the repository root

The API uses integer cents for prices and totals.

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
