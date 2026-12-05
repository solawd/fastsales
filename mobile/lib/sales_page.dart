import 'dart:async';

import 'package:flutter/material.dart';

import 'auth_service.dart';
import 'backend/models/business_settings.dart';
import 'backend/models/customer.dart';
import 'backend/models/location.dart';
import 'backend/models/product.dart';
import 'backend/models/sale.dart';
import 'backend/models/stock_level.dart';
import 'backend/services/customer_service.dart';
import 'backend/services/location_service.dart';
import 'backend/services/product_service.dart';
import 'backend/services/sales_service.dart';
import 'backend/services/settings_service.dart';
import 'backend/services/staff_service.dart';
import 'backend/services/stock_service.dart';
import 'offline/offline_store.dart';
import 'offline/sale_sync_service.dart';
import 'offline/session_location.dart';
import 'receipts/print_preferences.dart';
import 'receipts/receipt_data.dart';
import 'receipts/receipt_printer.dart';
import 'widgets/app_drawer.dart';
import 'widgets/common_widgets.dart';
import 'widgets/product_autocomplete.dart';

class SalesPage extends StatefulWidget {
  const SalesPage({super.key});

  @override
  State<SalesPage> createState() => _SalesPageState();
}

class _SalesPageState extends State<SalesPage> {
  final _customerService = CustomerService();
  final _productService = ProductService();
  final _salesService = SalesService();
  final _staffService = StaffService();
  final _authService = AuthService();
  final _locationService = LocationService();
  final _stockService = StockService();
  final _settingsService = SettingsService();
  final _printPreferences = PrintPreferences();

  BusinessSettings _settings = BusinessSettings.defaults;
  bool _autoPrintAfterSale = true;

  List<Customer> _customers = [];
  List<Location> _locations = [];
  List<StockLevel>? _stockLevels;
  bool _isLoading = true;
  bool _loadingLocations = false;
  bool _stockLoading = false;
  bool _stockAttempted = false;
  String? _errorMessage;
  String? _locationError;

  Customer? _selectedCustomer;
  List<Product> _selectedProducts = [];
  // Use a map to track quantities. Key is product ID, value is quantity.
  final Map<String, int> _quantities = {};

  Location? get _location => SessionLocation.instance.current;

  @override
  void initState() {
    super.initState();
    _loadSettings();
    _loadPrintPreference();
    final location = _location;
    if (location == null) {
      _loadLocations();
    } else {
      _loadData();
      _loadStock(location.id);
    }
  }

  Future<void> _loadLocations() async {
    setState(() {
      _loadingLocations = true;
      _locationError = null;
    });
    try {
      final locations = await _locationService.getAvailableLocations();
      if (!mounted) return;
      setState(() {
        _locations = locations;
        _loadingLocations = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _locationError = e.toString();
        _loadingLocations = false;
      });
    }
  }

  Future<void> _selectLocation(Location location) async {
    SessionLocation.instance.select(location);
    if (!mounted) return;
    setState(() {
      _errorMessage = null;
      _selectedCustomer = null;
      _selectedProducts = [];
      _quantities.clear();
    });
    await Future.wait([_loadData(), _loadStock(location.id)]);
  }

  Future<void> _loadStock(String locationId) async {
    setState(() {
      _stockLoading = true;
      _stockAttempted = false;
      _stockLevels = null;
    });
    try {
      final levels = await _stockService.getMyStock(locationId);
      if (!mounted) return;
      setState(() {
        _stockLevels = levels;
        _stockLoading = false;
        _stockAttempted = true;
      });
    } catch (_) {
      if (!mounted) return;
      setState(() {
        _stockLevels = null;
        _stockLoading = false;
        _stockAttempted = true;
      });
    }
  }

  int? _availableStock(Product product) {
    if (product.productType == ProductType.service) return null;
    final levels = _stockLevels;
    if (levels == null) return null;
    for (final level in levels) {
      if (level.productId == product.id) return level.quantity;
    }
    return 0;
  }

  void _showMessage(String message) {
    ScaffoldMessenger.of(
      context,
    ).showSnackBar(SnackBar(content: Text(message)));
  }

  Future<void> _loadSettings() async {
    final settings = await _settingsService.load();
    if (!mounted) return;
    setState(() => _settings = settings);
  }

  Future<void> _loadPrintPreference() async {
    final autoPrint = await _printPreferences.autoPrintAfterSale();
    if (!mounted) return;
    setState(() => _autoPrintAfterSale = autoPrint);
  }

  ReceiptData _receiptFor(Sale sale) {
    return ReceiptData.fromSale(
      sale,
      settings: _settings,
      currencySymbol: AuthService.currencySymbol,
      storeName: _location?.name ?? '',
    );
  }

  Future<void> _printReceipt(ReceiptData receipt) async {
    final outcome = await ReceiptPrinter.instance.print(receipt);
    if (!mounted) return;
    final message = outcome.message;
    if (message != null) _showMessage(message);
  }

  Future<void> _loadData() async {
    if (_location == null) return;
    setState(() {
      _isLoading = true;
      _errorMessage = null;
    });

    try {
      // Load customers (Products loaded on demand)
      final results = await Future.wait([_customerService.getCustomers()]);

      if (mounted) {
        setState(() {
          _customers = results[0];
          // Products are loaded via Autocomplete
          _isLoading = false;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _errorMessage = e.toString();
          _isLoading = false;
        });
      }
    }
  }

  void _addProduct(Product product) {
    final location = _location;
    if (location != null && product.productType != ProductType.service) {
      if (_stockLoading) {
        _showMessage('Loading stock for ${location.name}...');
        return;
      }
      final available = _availableStock(product);
      final inCart = _quantities[product.id] ?? 0;
      if (available != null && inCart >= available) {
        _showMessage(
          available <= 0
              ? 'No stock at ${location.name}.'
              : 'Only $available available at ${location.name}.',
        );
        return;
      }
    }
    setState(() {
      if (_quantities.containsKey(product.id)) {
        _quantities[product.id] = _quantities[product.id]! + 1;
      } else {
        _quantities[product.id] = 1;
        _selectedProducts.add(product);
      }
    });
  }

  void _removeProduct(Product product) {
    setState(() {
      if (_quantities.containsKey(product.id)) {
        final currentQty = _quantities[product.id]!;
        if (currentQty > 1) {
          _quantities[product.id] = currentQty - 1;
        } else {
          _quantities.remove(product.id);
          _selectedProducts.removeWhere((p) => p.id == product.id);
        }
      }
    });
  }

  double get _totalAmount {
    double total = 0.0;
    for (var product in _selectedProducts) {
      final qty = _quantities[product.id] ?? 0;
      total += (product.priceCents / 100) * qty;
    }
    return total;
  }

  void _applySoldStock() {
    final levels = _stockLevels;
    if (levels == null) return;
    final sold = {
      for (final product in _selectedProducts)
        product.id: _quantities[product.id] ?? 0,
    };
    setState(() {
      _stockLevels = levels.map((level) {
        final quantity = sold[level.productId] ?? 0;
        if (quantity == 0) return level;
        return level.copyWith(
          quantity: (level.quantity - quantity).clamp(0, 1 << 30),
          totalStock: (level.totalStock - quantity).clamp(0, 1 << 30),
        );
      }).toList();
    });
  }

  Future<void> _processSale() async {
    if (_selectedProducts.isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Please select at least one product.')),
      );
      return;
    }

    setState(() {
      _isLoading = true;
    });

    try {
      // The backend derives the staff member from the token, so use the claim
      // directly; the profile is only needed for the display name.
      final staffId = await _authService.getStaffId();
      if (staffId == null) {
        throw Exception('Your session expired. Please sign in again.');
      }
      final location = _location;
      if (location == null) {
        throw Exception('Choose the store you are selling from.');
      }
      final staff = await _staffService.getCurrentStaff();
      final staffName = staff == null
          ? ''
          : '${staff.firstName} ${staff.lastName}'.trim();

      final dateStr = DateTime.now().toUtc().toIso8601String();
      final syncService = SaleSyncService.maybeInstance;
      final receiptNumber = (syncService?.idGenerator ?? LocalIdGenerator())
          .newReceiptNumber();

      final saleItemsInput = <SaleItemInput>[];
      final displayLines = <PendingSaleLine>[];
      for (final product in _selectedProducts) {
        final qty = _quantities[product.id] ?? 0;
        final totalCents = product.priceCents * qty;
        saleItemsInput.add(
          SaleItemInput(
            productId: product.id,
            dateOfSale: dateStr,
            quantity: qty,
            discount: 0,
            totalCents: totalCents,
            totalResolved: totalCents,
            // Keep the price shown in the shop authoritative, even if the
            // catalogue changes before an offline sale is synced.
            unitPriceCents: product.priceCents,
            note: 'Sold via App',
            customerId: _selectedCustomer?.id,
          ),
        );
        displayLines.add(
          PendingSaleLine(
            productId: product.id,
            productName: product.name,
            quantity: qty,
            unitPriceCents: product.priceCents,
            totalCents: totalCents,
          ),
        );
      }

      final totalCents = (_totalAmount * 100).round();
      final customerName = _selectedCustomer == null
          ? null
          : '${_selectedCustomer!.firstName} ${_selectedCustomer!.lastName}'
                .trim();

      final saleInput = SaleInput(
        dateAndTime: dateStr,
        locationId: location.id,
        saleItems: saleItemsInput,
        totalCents: totalCents,
        discount: 0,
        totalResolved: totalCents,
        salesChannel: SalesChannel.mobile,
        staffResponsible: staffId,
        companyBranch: 'Headquarters', // Default
        carNumber: 'N/A',
        receiptNumber: receiptNumber,
        customerId: _selectedCustomer?.id,
        // Mobile checkout collects cash only; the server records the tender and any
        // balance as receivable.
        payments: [PaymentInput(method: 'cash', amountCents: totalCents)],
      );

      final Sale sale;
      if (syncService != null) {
        sale = await syncService.submitSale(
          saleInput,
          lines: displayLines,
          customerName: customerName,
          staffName: staffName,
          locationName: location.name,
          currencySymbol: AuthService.currencySymbol,
        );
      } else {
        sale = await _salesService.createSalesTransaction(saleInput);
      }

      if (!mounted) return;

      final queued = sale.status == 'pending_sync';
      // Keep the session's availability accurate for the next sale; refresh
      // from the server when it accepted the sale.
      _applySoldStock();
      if (!queued) {
        unawaited(_loadStock(location.id));
      }
      final receipt = _receiptFor(sale);
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            queued
                ? 'Sale saved on this device. It will sync automatically when the connection returns.'
                : 'Sale processed successfully!',
          ),
          action: SnackBarAction(
            label: 'Print',
            onPressed: () => _printReceipt(receipt),
          ),
        ),
      );
      if (_autoPrintAfterSale) {
        unawaited(_printReceipt(receipt));
      }

      // Reset form
      setState(() {
        _selectedCustomer = null;
        _selectedProducts = [];
        _quantities.clear();
        _isLoading = false;
      });
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text('Error processing sale: $e')));
      setState(() {
        _isLoading = false;
      });
    }
  }

  Widget _buildLocationPicker() {
    if (_loadingLocations) {
      return const Center(child: CircularProgressIndicator());
    }
    if (_locationError != null) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                'Could not load locations: $_locationError',
                textAlign: TextAlign.center,
                style: const TextStyle(color: Colors.red),
              ),
              const SizedBox(height: 12),
              ElevatedButton(
                onPressed: _loadLocations,
                child: const Text('Retry'),
              ),
            ],
          ),
        ),
      );
    }
    if (_locations.isEmpty) {
      return const Center(
        child: Padding(
          padding: EdgeInsets.all(24),
          child: Text(
            'No active locations are available.\nConnect once so the store list can be cached, or ask an administrator to set one up.',
            textAlign: TextAlign.center,
          ),
        ),
      );
    }
    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        Text(
          'Which store are you selling from?',
          style: Theme.of(context).textTheme.titleLarge?.copyWith(
            fontWeight: FontWeight.bold,
            color: const Color(0xFF0D1F40),
          ),
        ),
        const SizedBox(height: 4),
        const Text(
          'This choice stays for the session. Sign in again to change it.',
          style: TextStyle(color: Colors.grey),
        ),
        const SizedBox(height: 16),
        ..._locations.map((location) {
          final details = [
            location.code,
            location.locationType.label,
            if (location.address.trim().isNotEmpty) location.address.trim(),
          ].join(' · ');
          return Card(
            margin: const EdgeInsets.only(bottom: 8),
            child: ListTile(
              title: Text(
                location.name,
                style: const TextStyle(fontWeight: FontWeight.bold),
              ),
              subtitle: Text(details),
              trailing: const Icon(Icons.chevron_right),
              onTap: () => _selectLocation(location),
            ),
          );
        }),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final location = _location;
    if (location == null) {
      return MainScaffold(
        appBar: AppBar(title: const Text('Choose Location')),
        drawer: const AppDrawer(),
        body: _buildLocationPicker(),
      );
    }
    return MainScaffold(
      appBar: AppBar(title: Text('New Sale · ${location.name}')),
      drawer: const AppDrawer(),
      body: _isLoading
          ? const Center(child: CircularProgressIndicator())
          : SingleChildScrollView(
              padding: const EdgeInsets.all(16.0),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (_stockAttempted && _stockLevels == null)
                    Container(
                      margin: const EdgeInsets.only(bottom: 16),
                      padding: const EdgeInsets.all(12),
                      decoration: BoxDecoration(
                        color: const Color(0xFFFFFBEB),
                        borderRadius: BorderRadius.circular(12),
                        border: Border.all(color: const Color(0xFFF59E0B)),
                      ),
                      child: const Text(
                        'Location stock could not be loaded. You can still record sales; the server will validate stock at checkout.',
                        style: TextStyle(color: Color(0xFF92400E)),
                      ),
                    ),
                  if (_errorMessage != null)
                    Padding(
                      padding: const EdgeInsets.only(bottom: 16.0),
                      child: Text(
                        'Error: $_errorMessage',
                        style: const TextStyle(color: Colors.red),
                      ),
                    ),

                  // Customer Selection
                  ContentCard(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'Customer',
                          style: Theme.of(context).textTheme.titleMedium
                              ?.copyWith(fontWeight: FontWeight.bold),
                        ),
                        const SizedBox(height: 8),
                        DropdownButtonFormField<Customer>(
                          decoration: const InputDecoration(
                            labelText: 'Select Customer',
                            border: OutlineInputBorder(),
                          ),
                          value: _selectedCustomer,
                          items: _customers.map((customer) {
                            return DropdownMenuItem(
                              value: customer,
                              child: Text(
                                '${customer.firstName} ${customer.lastName}',
                              ),
                            );
                          }).toList(),
                          onChanged: (value) {
                            setState(() {
                              _selectedCustomer = value;
                            });
                          },
                        ),
                      ],
                    ),
                  ),

                  const SizedBox(height: 16),

                  // Product Selection
                  ContentCard(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'Add Products',
                          style: Theme.of(context).textTheme.titleMedium
                              ?.copyWith(fontWeight: FontWeight.bold),
                        ),
                        const SizedBox(height: 8),
                        ProductAutocomplete(
                          stockFor: _availableStock,
                          onSearch: (query) =>
                              _productService.getProducts(search: query),
                          onSelected: (product) {
                            _addProduct(product);
                          },
                        ),
                      ],
                    ),
                  ),

                  const SizedBox(height: 16),

                  // Cart / Selected Items
                  Text(
                    'Cart Items',
                    style: Theme.of(context).textTheme.titleLarge?.copyWith(
                      fontWeight: FontWeight.bold,
                      color: const Color(0xFF0D1F40),
                    ),
                  ),
                  const SizedBox(height: 8),
                  if (_selectedProducts.isEmpty)
                    const Padding(
                      padding: EdgeInsets.all(16.0),
                      child: Text(
                        'No items added yet.',
                        style: TextStyle(color: Colors.grey),
                      ),
                    )
                  else
                    ListView.builder(
                      shrinkWrap: true,
                      physics: const NeverScrollableScrollPhysics(),
                      itemCount: _selectedProducts.length,
                      itemBuilder: (context, index) {
                        final product = _selectedProducts[index];
                        final qty = _quantities[product.id] ?? 0;
                        return Card(
                          elevation: 0,
                          shape: RoundedRectangleBorder(
                            borderRadius: BorderRadius.circular(12),
                            side: BorderSide(
                              color: const Color(0xFF7EBCE7).withOpacity(0.5),
                            ),
                          ),
                          margin: const EdgeInsets.only(bottom: 8),
                          child: ListTile(
                            title: Text(product.name),
                            subtitle: Text(
                              '${AuthService.currencySymbol} ${(product.priceCents / 100).toStringAsFixed(2)} x $qty',
                            ),
                            trailing: Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                Text(
                                  '${AuthService.currencySymbol} ${((product.priceCents * qty) / 100).toStringAsFixed(2)}',
                                  style: const TextStyle(
                                    fontWeight: FontWeight.bold,
                                    fontSize: 16,
                                  ),
                                ),
                                IconButton(
                                  icon: const Icon(Icons.remove_circle_outline),
                                  onPressed: () => _removeProduct(product),
                                ),
                                IconButton(
                                  icon: const Icon(Icons.add_circle_outline),
                                  onPressed: () => _addProduct(product),
                                ),
                              ],
                            ),
                          ),
                        );
                      },
                    ),

                  const SizedBox(height: 24),

                  // Total and Action
                  ContentCard(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            const Text(
                              'Total Amount',
                              style: TextStyle(color: Colors.grey),
                            ),
                            Text(
                              '${AuthService.currencySymbol} ${_totalAmount.toStringAsFixed(2)}',
                              style: Theme.of(context).textTheme.headlineMedium
                                  ?.copyWith(
                                    fontWeight: FontWeight.bold,
                                    color: const Color(0xFF0D1F40),
                                  ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 16),
                        ElevatedButton(
                          onPressed: _isLoading ? null : _processSale,
                          style: ElevatedButton.styleFrom(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 32,
                              vertical: 16,
                            ),
                          ),
                          child: const Text('Complete Sale'),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
    );
  }
}
