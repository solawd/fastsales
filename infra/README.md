# FastSales Azure infrastructure

`main.bicep` provisions:

- Azure Container Registry (Basic)
- Azure Database for PostgreSQL Flexible Server (Burstable B1ms, 32 GB)
- Azure App Service plan (Linux B1) and container web app
- App Service persistent storage mounted at `/home/uploads`

The GitHub Actions workflow `.github/workflows/deploy-azure.yml` deploys this template with the
placeholder image, builds and pushes the FastSales image to ACR, updates the web app, then
builds the Android APK with `API_BASE_URL` set to the deployed App Service URL.

## Required GitHub configuration

Create an Azure Entra application with GitHub OIDC federation and add these repository secrets:

| Secret | Description |
| --- | --- |
| `AZURE_CLIENT_ID` | Entra application client ID |
| `AZURE_TENANT_ID` | Entra tenant ID |
| `AZURE_SUBSCRIPTION_ID` | Azure subscription ID |
| `AZURE_DB_ADMIN_PASSWORD` | PostgreSQL administrator password |
| `AZURE_JWT_SECRET` | JWT signing secret |

The workflow uses the `production` GitHub environment and OIDC federation for the `main` branch.

## Defaults

- Resource group: `fastsales-prod-rg`
- Region: `eastus2`
- Demo seed data enabled
- App Service uses a single B1 instance
- HTTPS-only ingress on port 3000
- PostgreSQL access limited to Azure services (plus the deployment operator)

The seeded `admin` / `password123` and `pos` / `pos12345` accounts are intended for initial access
only. Change those passwords immediately after the first deployment.
