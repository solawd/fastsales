import 'dart:math';

import 'package:flutter/material.dart';

import 'auth_service.dart';
import 'backend/models/customer.dart';
import 'backend/models/product.dart';
import 'backend/models/sale.dart';
import 'backend/services/customer_service.dart';
import 'backend/services/product_service.dart';
import 'backend/services/sales_service.dart';
import 'backend/services/staff_service.dart';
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

  List<Customer> _customers = [];
  bool _isLoading = true;
  String? _errorMessage;

  Customer? _selectedCustomer;
  List<Product> _selectedProducts = [];
  // Use a map to track quantities. Key is product ID, value is quantity.
  final Map<String, int> _quantities = {};

  @override
  void initState() {
    super.initState();
    _loadData();
  }

  Future<void> _loadData() async {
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
      final currentStaff = await _staffService.getCurrentStaff();
      if (currentStaff == null) {
        throw Exception('Could not resolve current staff user.');
      }

      final dateStr = DateTime.now().toUtc().toIso8601String();

      final saleItemsInput = _selectedProducts.map((product) {
        final qty = _quantities[product.id]!;
        final totalCents = product.priceCents * qty;
        return SaleItemInput(
          productId: product.id,
          dateOfSale: dateStr,
          quantity: qty,
          discount: 0,
          totalCents: totalCents,
          totalResolved: totalCents,
          note: 'Sold via App',
          customerId: _selectedCustomer?.id,
        );
      }).toList();

      final totalCents = (_totalAmount * 100).round();

      final saleInput = SaleInput(
        dateAndTime: dateStr,
        saleItems: saleItemsInput,
        totalCents: totalCents,
        discount: 0,
        totalResolved: totalCents,
        salesChannel: SalesChannel.mobile,
        staffResponsible: currentStaff.id,
        companyBranch: 'Headquarters', // Default
        carNumber: 'N/A',
        receiptNumber: 'REC-${DateTime.now().millisecondsSinceEpoch}-${Random().nextInt(0xFFFF).toRadixString(16)}',
        customerId: _selectedCustomer?.id,
        // Mobile checkout collects cash only; the server records the tender and any
        // balance as receivable.
        payments: [PaymentInput(method: 'cash', amountCents: totalCents)],
      );

      await _salesService.createSalesTransaction(saleInput);

      if (!mounted) return;

      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Sale processed successfully!')),
      );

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

  @override
  Widget build(BuildContext context) {
    return MainScaffold(
      appBar: AppBar(title: const Text('New Sale')),
      drawer: const AppDrawer(),
      body: _isLoading
          ? const Center(child: CircularProgressIndicator())
          : SingleChildScrollView(
              padding: const EdgeInsets.all(16.0),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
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
