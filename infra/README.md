# FastSales Azure infrastructure

`main.bicep` provisions:

- Azure Container Registry (Basic)
- Azure Database for PostgreSQL Flexible Server (Burstable B1ms, 32 GB)
- Azure Container Apps environment and container app
- Log Analytics workspace
- Azure Files share mounted at `/app/uploads`

The GitHub Actions workflow `.github/workflows/deploy-azure.yml` deploys this template with the
placeholder image, builds and pushes the FastSales image to ACR, updates the container app, then
builds the Android APK with `API_BASE_URL` set to the deployed Container App URL.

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
- Container App scales from 0 to 2 replicas
- HTTPS-only external ingress on port 3000
- PostgreSQL access limited to Azure services (plus the deployment operator)

The seeded `admin` / `password123` and `pos` / `pos12345` accounts are intended for initial access
only. Change those passwords immediately after the first deployment.
