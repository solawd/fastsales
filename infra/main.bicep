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

@minValue(0)
@maxValue(10)
param minReplicas int = 0

@minValue(1)
@maxValue(10)
param maxReplicas int = 2

var suffix = uniqueString(resourceGroup().id)
var acrName = toLower('${appName}acr${suffix}')
var postgresName = toLower('${appName}-pg-${suffix}')
var storageName = toLower(take('${appName}${suffix}', 24))
var logAnalyticsName = '${appName}-logs'
var environmentName = '${appName}-env'
var containerAppName = '${appName}-app'
var databaseName = 'fastsales'
var uploadShareName = 'uploads'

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

resource logAnalytics 'Microsoft.OperationalInsights/workspaces@2023-09-01' = {
  name: logAnalyticsName
  location: location
  properties: {
    sku: {
      name: 'PerGB2018'
    }
    retentionInDays: 30
  }
}

resource postgres 'Microsoft.DBforPostgreSQL/flexibleServers@2023-12-01-preview' = {
  name: postgresName
  location: location
  sku: {
    name: 'Standard_B2s'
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

resource storage 'Microsoft.Storage/storageAccounts@2023-05-01' = {
  name: storageName
  location: location
  sku: {
    name: 'Standard_LRS'
  }
  kind: 'StorageV2'
  properties: {
    minimumTlsVersion: 'TLS1_2'
    allowBlobPublicAccess: false
    supportsHttpsTrafficOnly: true
  }
}

resource fileService 'Microsoft.Storage/storageAccounts/fileServices@2023-05-01' = {
  parent: storage
  name: 'default'
}

resource uploadShare 'Microsoft.Storage/storageAccounts/fileServices/shares@2023-05-01' = {
  parent: fileService
  name: uploadShareName
  properties: {
    accessTier: 'TransactionOptimized'
  }
}

resource containerEnvironment 'Microsoft.App/managedEnvironments@2024-03-01' = {
  name: environmentName
  location: location
  properties: {
    appLogsConfiguration: {
      destination: 'log-analytics'
      logAnalyticsConfiguration: {
        customerId: logAnalytics.properties.customerId
        sharedKey: logAnalytics.listKeys().primarySharedKey
      }
    }
  }
}

resource uploadEnvironmentStorage 'Microsoft.App/managedEnvironments/storages@2024-03-01' = {
  parent: containerEnvironment
  name: uploadShareName
  properties: {
    azureFile: {
      accountName: storage.name
      shareName: uploadShare.name
      accessMode: 'ReadWrite'
      accountKey: storage.listKeys().keys[0].value
    }
  }
}

var databaseUrl = 'postgres://${dbAdminLogin}:${uriComponent(dbAdminPassword)}@${postgres.properties.fullyQualifiedDomainName}:5432/${databaseName}?sslmode=require'

resource containerApp 'Microsoft.App/containerApps@2024-03-01' = {
  name: containerAppName
  location: location
  identity: {
    type: 'SystemAssigned'
  }
  properties: {
    managedEnvironmentId: containerEnvironment.id
    configuration: {
      activeRevisionsMode: 'Single'
      ingress: {
        external: true
        targetPort: 3000
        transport: 'auto'
        allowInsecure: false
        traffic: [
          {
            latestRevision: true
            weight: 100
          }
        ]
      }
      registries: [
        {
          server: acr.properties.loginServer
          username: acr.listCredentials().username
          passwordSecretRef: 'acr-password'
        }
      ]
      secrets: concat(
        [
          {
            name: 'acr-password'
            value: acr.listCredentials().passwords[0].value
          }
          {
            name: 'database-url'
            value: databaseUrl
          }
          {
            name: 'jwt-secret'
            value: jwtSecret
          }
        ],
        empty(passwordPepper) ? [] : [
          {
            name: 'password-pepper'
            value: passwordPepper
          }
        ]
      )
    }
    template: {
      containers: [
        {
          name: 'app'
          image: containerImage
          resources: {
            cpu: json('0.5')
            memory: '1Gi'
          }
          env: concat(
            [
              {
                name: 'DATABASE_URL'
                secretRef: 'database-url'
              }
              {
                name: 'JWT_SECRET'
                secretRef: 'jwt-secret'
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
                name: 'CURRENCY_SYMBOL'
                value: 'GHS'
              }
              {
                name: 'LEPTOS_ENV'
                value: 'PROD'
              }
            ],
            empty(passwordPepper) ? [] : [
              {
                name: 'PASSWORD_PEPPER'
                secretRef: 'password-pepper'
              }
            ]
          )
          volumeMounts: [
            {
              volumeName: 'uploads'
              mountPath: '/app/uploads'
            }
          ]
        }
      ]
      volumes: [
        {
          name: 'uploads'
          storageType: 'AzureFile'
          storageName: uploadEnvironmentStorage.name
        }
      ]
      scale: {
        minReplicas: minReplicas
        maxReplicas: maxReplicas
      }
    }
  }
  dependsOn: [
    postgresDatabase
    postgresFirewall
  ]
}

output backendUrl string = 'https://${containerApp.properties.configuration.ingress.fqdn}'
output acrLoginServer string = acr.properties.loginServer
output acrName string = acr.name
output containerAppName string = containerApp.name
output resourceGroupName string = resourceGroup().name
