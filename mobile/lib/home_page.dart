import 'package:data_table_2/data_table_2.dart';
import 'package:flutter/material.dart';
import 'package:intl/intl.dart';

import 'auth_service.dart';
import 'backend/models/sale.dart';
import 'backend/services/sales_service.dart';
import 'backend/services/staff_service.dart';
import 'widgets/app_drawer.dart';
import 'widgets/common_widgets.dart';

class HomePage extends StatefulWidget {
  const HomePage({super.key});

  @override
  State<HomePage> createState() => _HomePageState();
}

class _HomePageState extends State<HomePage> {
  final _salesService = SalesService();
  final _staffService = StaffService();

  StaffSalesSummary? _salesStats;
  List<Sale> _transactions = [];
  bool _isLoading = true;
  String? _errorMessage;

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
      final currentStaff = await _staffService.getCurrentStaff();
      if (currentStaff == null)
        throw Exception('Could not resolve staff details');
      final userId = currentStaff.id;

      final today = DateTime.now();
      final dateStr = DateFormat('yyyy-MM-dd').format(today);

      // Fetch sales stats for the current staff
      final statsList = await _salesService.getSalesSummaryByStaff(
        startDate: dateStr,
        endDate: dateStr,
        staffId: userId,
      );

      final stats = statsList.isNotEmpty ? statsList.first : null;

      final transactions = await _staffService.getStaffTransactions(
        userId,
        startDate: dateStr,
        endDate: dateStr,
      );

      if (mounted) {
        setState(() {
          _salesStats = stats;
          _transactions = transactions;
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

  @override
  Widget build(BuildContext context) {
    return MainScaffold(
      appBar: AppBar(title: const Text('Fast Sales Dashboard')),
      drawer: const AppDrawer(),
      body: _isLoading
          ? const Center(child: CircularProgressIndicator())
          : _errorMessage != null
          ? Center(
              child: Text(
                'Error: $_errorMessage',
                style: const TextStyle(color: Colors.red),
              ),
            )
          : Padding(
              padding: const EdgeInsets.all(16.0),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  // Sales Summary Card
                  ContentCard(
                    padding: const EdgeInsets.all(20.0),
                    child: Column(
                      children: [
                        Text(
                          'Today\'s Sales',
                          style: Theme.of(context).textTheme.titleLarge
                              ?.copyWith(
                                fontWeight: FontWeight.bold,
                                color: const Color(0xFF0D1F40),
                              ),
                        ),
                        const SizedBox(height: 10),
                        Row(
                          mainAxisAlignment: MainAxisAlignment.spaceAround,
                          children: [
                            Column(
                              children: [
                                Text(
                                  'Total Amount',
                                  style: Theme.of(context).textTheme.labelLarge
                                      ?.copyWith(color: Colors.grey[600]),
                                ),
                                Text(
                                  '${AuthService.currencySymbol} ${(_salesStats?.totalSalesCents ?? 0) / 100}',
                                  style: Theme.of(context)
                                      .textTheme
                                      .headlineMedium
                                      ?.copyWith(
                                        fontWeight: FontWeight.bold,
                                        color: const Color(0xFF0D1F40),
                                      ),
                                ),
                              ],
                            ),
                            Column(
                              children: [
                                Text(
                                  'Transactions',
                                  style: Theme.of(context).textTheme.labelLarge
                                      ?.copyWith(color: Colors.grey[600]),
                                ),
                                Text(
                                  '${_salesStats?.transactionCount ?? 0}',
                                  style: Theme.of(context)
                                      .textTheme
                                      .headlineMedium
                                      ?.copyWith(
                                        fontWeight: FontWeight.bold,
                                        color: const Color(0xFF0D1F40),
                                      ),
                                ),
                              ],
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 24),
                  Text(
                    'Recent Transactions',
                    style: Theme.of(context).textTheme.titleLarge?.copyWith(
                      fontWeight: FontWeight.bold,
                      color: const Color(0xFF0D1F40),
                    ),
                  ),
                  const SizedBox(height: 16),
                  // Transactions List
                  Expanded(
                    child: _transactions.isEmpty
                        ? const Center(child: Text('No recent transactions.'))
                        : Theme(
                            data: Theme.of(
                              context,
                            ).copyWith(dividerColor: Colors.grey[200]),
                            child: DataTable2(
                              headingRowColor: MaterialStateProperty.all(
                                const Color(0xFF7EBCE7).withOpacity(0.1),
                              ),
                              headingTextStyle: const TextStyle(
                                fontWeight: FontWeight.bold,
                                color: Color(0xFF0D1F40),
                              ),
                              columnSpacing: 12,
                              horizontalMargin: 12,
                              minWidth: 600,
                              showCheckboxColumn: false,
                              columns: const [
                                DataColumn2(
                                  label: Text('Time'),
                                  size: ColumnSize.S,
                                ),
                                DataColumn2(
                                  label: Text('Receipt #'),
                                  size: ColumnSize.L,
                                ),
                                DataColumn2(
                                  label: Text('Total'),
                                  size: ColumnSize.S,
                                  numeric: true,
                                ),
                              ],
                              rows: _transactions.map((sale) {
                                final date = DateTime.parse(sale.dateAndTime);
                                return DataRow(
                                  onSelectChanged: (_) {
                                    _showTransactionDetails(context, sale);
                                  },
                                  cells: [
                                    DataCell(
                                      Text(DateFormat('HH:mm').format(date)),
                                    ),
                                    DataCell(Text(sale.receiptNumber)),
                                    DataCell(
                                      Text(
                                        '${AuthService.currencySymbol} ${(sale.totalCents / 100).toStringAsFixed(2)}',
                                      ),
                                    ),
                                  ],
                                );
                              }).toList(),
                            ),
                          ),
                  ),
                ],
              ),
            ),
    );
  }

  void _showTransactionDetails(BuildContext context, Sale sale) {
    showDialog(
      context: context,
      builder: (context) => AlertDialog(
        title: Text('Transaction ${sale.receiptNumber}'),
        content: FutureBuilder<Sale>(
          future: _salesService.getSalesTransaction(sale.id),
          builder: (context, snapshot) {
            if (snapshot.connectionState == ConnectionState.waiting) {
              return const SizedBox(
                height: 100,
                child: Center(child: CircularProgressIndicator()),
              );
            }
            if (snapshot.hasError) {
              return Text('Error loading details: ${snapshot.error}');
            }

            final fullSale = snapshot.data!;
            return SizedBox(
              width: double.maxFinite,
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text('Date: ${fullSale.dateAndTime}'),
                  Text(
                    'Total: ${AuthService.currencySymbol}${fullSale.totalCents / 100}',
                  ),
                  const Divider(),
                  const Text(
                    'Items:',
                    style: TextStyle(fontWeight: FontWeight.bold),
                  ),
                  SizedBox(
                    height: 200,
                    child: fullSale.saleItems.isEmpty
                        ? const Center(child: Text('No items found.'))
                        : ListView.builder(
                            shrinkWrap: true,
                            itemCount: fullSale.saleItems.length,
                            itemBuilder: (context, index) {
                              final item = fullSale.saleItems[index];
                              return ListTile(
                                title: Text(
                                  item.productName ??
                                      'Product Info Unavailable',
                                ),
                                subtitle: Text('Qty: ${item.quantity}'),
                                trailing: Text(
                                  '${AuthService.currencySymbol}${item.totalCents / 100}',
                                ),
                              );
                            },
                          ),
                  ),
                ],
              ),
            );
          },
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: const Text('Close'),
          ),
        ],
      ),
    );
  }
}
