@description('Azure region for all resources.')
param location string = resourceGroup().location

@description('Short name used to derive resource names.')
@minLength(3)
@maxLength(20)
param appName string = 'fastsales'

@description('Container image to deploy. The workflow replaces this with the built image.')
param containerImage string = 'mcr.microsoft.com/azuredocs/containerapps-helloworld:latest'

@description('PostgreSQL administrator login.')
param dbAdminLogin string = 'fastsalesadmin'

@description('PostgreSQL administrator password.')
@secure()
param dbAdminPassword string

@description('Secret used to sign JWT access tokens.')
@secure()
param jwtSecret string

@description('Optional password pepper. Leave empty to keep the seeded password hashes valid.')
@secure()
param passwordPepper string = ''

@description('Populate demo data on the first migration.')
param seedData bool = true

var suffix = uniqueString(resourceGroup().id)
var acrName = toLower('${appName}acr${suffix}')
var postgresName = toLower('${appName}-pg-${suffix}')
var planName = '${appName}-plan'
var webAppName = toLower('${appName}-${suffix}')
var databaseName = 'fastsales'

resource acr 'Microsoft.ContainerRegistry/registries@2023-07-01' = {
  name: acrName
  location: location
  sku: {
    name: 'Basic'
  }
  properties: {
    adminUserEnabled: true
  }
}

resource postgres 'Microsoft.DBforPostgreSQL/flexibleServers@2023-12-01-preview' = {
  name: postgresName
  location: location
  sku: {
    name: 'Standard_B1ms'
    tier: 'Burstable'
  }
  properties: {
    version: '16'
    administratorLogin: dbAdminLogin
    administratorLoginPassword: dbAdminPassword
    storage: {
      storageSizeGB: 32
      autoGrow: 'Disabled'
    }
    backup: {
      backupRetentionDays: 7
      geoRedundantBackup: 'Disabled'
    }
    highAvailability: {
      mode: 'Disabled'
    }
    network: {
      publicNetworkAccess: 'Enabled'
    }
    createMode: 'Default'
  }
}

resource postgresDatabase 'Microsoft.DBforPostgreSQL/flexibleServers/databases@2023-12-01-preview' = {
  parent: postgres
  name: databaseName
  properties: {
    charset: 'UTF8'
    collation: 'en_US.utf8'
  }
}

resource postgresFirewall 'Microsoft.DBforPostgreSQL/flexibleServers/firewallRules@2023-12-01-preview' = {
  parent: postgres
  name: 'AllowAzureServices'
  properties: {
    startIpAddress: '0.0.0.0'
    endIpAddress: '0.0.0.0'
  }
}

resource appServicePlan 'Microsoft.Web/serverfarms@2023-12-01' = {
  name: planName
  location: location
  kind: 'linux'
  sku: {
    name: 'B1'
    tier: 'Basic'
    capacity: 1
  }
  properties: {
    reserved: true
  }
}

var databaseUrl = 'postgres://${dbAdminLogin}:${uriComponent(dbAdminPassword)}@${postgres.properties.fullyQualifiedDomainName}:5432/${databaseName}?sslmode=require'

resource webApp 'Microsoft.Web/sites@2023-12-01' = {
  name: webAppName
  location: location
  identity: {
    type: 'SystemAssigned'
  }
  properties: {
    serverFarmId: appServicePlan.id
    httpsOnly: true
    siteConfig: {
      linuxFxVersion: 'DOCKER|${containerImage}'
      alwaysOn: true
      acrUseManagedIdentityCreds: true
      http20Enabled: true
      minTlsVersion: '1.2'
      ftpsState: 'Disabled'
      healthCheckPath: '/api-doc/openapi.json'
      appSettings: [
        {
          name: 'DATABASE_URL'
          value: databaseUrl
        }
        {
          name: 'JWT_SECRET'
          value: jwtSecret
        }
        {
          name: 'PASSWORD_PEPPER'
          value: passwordPepper
        }
        {
          name: 'SEED_DATA'
          value: string(seedData)
        }
        {
          name: 'FASTSALES_HOST'
          value: '0.0.0.0'
        }
        {
          name: 'FASTSALES_PORT'
          value: '3000'
        }
        {
          name: 'WEBSITES_PORT'
          value: '3000'
        }
        {
          name: 'WEBSITES_ENABLE_APP_SERVICE_STORAGE'
          value: 'true'
        }
        {
          name: 'UPLOADS_DIR'
          value: '/home/uploads'
        }
        {
          name: 'CURRENCY_SYMBOL'
          value: 'GHS'
        }
        {
          name: 'LEPTOS_ENV'
          value: 'PROD'
        }
      ]
    }
  }
  dependsOn: [
    postgresDatabase
    postgresFirewall
  ]
}

resource acrPullRole 'Microsoft.Authorization/roleAssignments@2022-04-01' = {
  name: guid(acr.id, webApp.id, 'acr-pull')
  scope: acr
  properties: {
    roleDefinitionId: subscriptionResourceId('Microsoft.Authorization/roleDefinitions', '7f951dda-4ed3-4680-a7ca-43fe172d538d')
    principalId: webApp.identity.principalId
    principalType: 'ServicePrincipal'
  }
}

output backendUrl string = 'https://${webApp.properties.defaultHostName}'
output acrLoginServer string = acr.properties.loginServer
output acrName string = acr.name
output webAppName string = webApp.name
output resourceGroupName string = resourceGroup().name
