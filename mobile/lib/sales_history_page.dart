import 'package:data_table_2/data_table_2.dart';
import 'package:flutter/material.dart';
import 'package:intl/intl.dart';
import 'auth_service.dart';
import 'backend/models/sale.dart';
import 'backend/services/sales_service.dart';
import 'widgets/app_drawer.dart';
import 'widgets/common_widgets.dart';

class SalesHistoryPage extends StatefulWidget {
  const SalesHistoryPage({super.key});

  @override
  State<SalesHistoryPage> createState() => _SalesHistoryPageState();
}

class _SalesHistoryPageState extends State<SalesHistoryPage> {
  final _salesService = SalesService();
  final _queryController = TextEditingController();
  final _startDateController = TextEditingController();
  final _endDateController = TextEditingController();

  List<Sale> _transactions = [];
  bool _isLoading = true;
  String? _errorMessage;
  int _currentPage = 1;
  final int _pageSize =
      10; // Modified from 20 to 10 so backend and frontend align precisely on 10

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
      final transactions = await _salesService.getSalesTransactions(
        query: _queryController.text,
        startDate: _startDateController.text.isEmpty
            ? null
            : _startDateController.text,
        endDate: _endDateController.text.isEmpty
            ? null
            : _endDateController.text,
        page: _currentPage,
        limit: _pageSize,
      );

      if (mounted) {
        setState(() {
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

  void _onSearch() {
    setState(() {
      _currentPage = 1;
    });
    _loadData();
  }

  Future<void> _selectDate(TextEditingController controller) async {
    final DateTime? picked = await showDatePicker(
      context: context,
      initialDate: DateTime.now(),
      firstDate: DateTime(2000),
      lastDate: DateTime(2101),
    );
    if (picked != null) {
      setState(() {
        controller.text = DateFormat('yyyy-MM-dd').format(picked);
      });
    }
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
                  Text(
                    'Date: ${DateFormat('yyyy-MM-dd HH:mm').format(DateTime.parse(fullSale.dateAndTime))}',
                  ),
                  Text(
                    'Total: ${AuthService.currencySymbol} ${(fullSale.totalCents / 100).toStringAsFixed(2)}',
                  ),
                  if (fullSale.salesChannel.name.isNotEmpty) ...[
                    const SizedBox(height: 4),
                    Text(
                      'Channel: ${fullSale.salesChannel.name.toUpperCase()}',
                    ),
                  ],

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
                                  '${AuthService.currencySymbol} ${(item.totalCents / 100).toStringAsFixed(2)}',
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

  @override
  Widget build(BuildContext context) {
    return MainScaffold(
      appBar: AppBar(title: const Text('Sales History')),
      drawer: const AppDrawer(),
      body: Padding(
        padding: const EdgeInsets.all(16.0),
        child: Column(
          children: [
            // Search Pane
            ContentCard(
              child: Column(
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: TextField(
                          controller: _queryController,
                          decoration: const InputDecoration(
                            labelText: 'Search (Receipt #, etc.)',
                            border: OutlineInputBorder(),
                            prefixIcon: Icon(Icons.search),
                          ),
                          onSubmitted: (_) => _onSearch(),
                        ),
                      ),
                      const SizedBox(width: 16),
                      ElevatedButton(
                        onPressed: _onSearch,
                        child: const Text('Search'),
                      ),
                    ],
                  ),
                  const SizedBox(height: 16),
                  Row(
                    children: [
                      Expanded(
                        child: TextField(
                          controller: _startDateController,
                          decoration: const InputDecoration(
                            labelText: 'Start Date (YYYY-MM-DD)',
                            border: OutlineInputBorder(),
                            suffixIcon: Icon(Icons.calendar_today),
                          ),
                          readOnly: true,
                          onTap: () => _selectDate(_startDateController),
                        ),
                      ),
                      const SizedBox(width: 16),
                      Expanded(
                        child: TextField(
                          controller: _endDateController,
                          decoration: const InputDecoration(
                            labelText: 'End Date (YYYY-MM-DD)',
                            border: OutlineInputBorder(),
                            suffixIcon: Icon(Icons.calendar_today),
                          ),
                          readOnly: true,
                          onTap: () => _selectDate(_endDateController),
                        ),
                      ),
                    ],
                  ),
                ],
              ),
            ),
            const SizedBox(height: 16),

            // Results
            Expanded(
              child: _isLoading
                  ? const Center(child: CircularProgressIndicator())
                  : _errorMessage != null
                  ? Center(child: Text('Error: $_errorMessage'))
                  : Column(
                      children: [
                        Expanded(
                          child: _transactions.isEmpty
                              ? const Center(
                                  child: Text('No transactions found.'),
                                )
                              : Theme(
                                  data: Theme.of(context).copyWith(
                                    // dividerColor: Colors.grey,
                                  ),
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
                                        label: Text('Date'),
                                        size: ColumnSize.M,
                                      ),
                                      DataColumn2(
                                        label: Text('Receipt #'),
                                        size: ColumnSize.L,
                                      ),
                                      DataColumn2(
                                        label: Text('Channel'),
                                        size: ColumnSize.S,
                                      ),
                                      DataColumn2(
                                        label: Text('Total'),
                                        size: ColumnSize.S,
                                        numeric: true,
                                      ),
                                    ],
                                    rows: _transactions.map((sale) {
                                      final date = DateTime.parse(
                                        sale.dateAndTime,
                                      );
                                      return DataRow(
                                        onSelectChanged: (_) =>
                                            _showTransactionDetails(
                                              context,
                                              sale,
                                            ),
                                        cells: [
                                          DataCell(
                                            Text(
                                              DateFormat(
                                                'yyyy-MM-dd HH:mm',
                                              ).format(date),
                                            ),
                                          ),
                                          DataCell(Text(sale.receiptNumber)),
                                          DataCell(
                                            Text(
                                              sale.salesChannel.name
                                                  .toUpperCase(),
                                            ),
                                          ),
                                          DataCell(
                                            Text(
                                              '\$${(sale.totalCents / 100).toStringAsFixed(2)}',
                                            ),
                                          ),
                                        ],
                                      );
                                    }).toList(),
                                  ),
                                ),
                        ),
                        // Simple Pagination Controls
                        Row(
                          mainAxisAlignment: MainAxisAlignment.center,
                          children: [
                            IconButton(
                              icon: const Icon(Icons.chevron_left),
                              onPressed: _currentPage > 1
                                  ? () {
                                      setState(() {
                                        _currentPage--;
                                      });
                                      _loadData();
                                    }
                                  : null,
                            ),
                            Text('Page $_currentPage'),
                            IconButton(
                              icon: const Icon(Icons.chevron_right),
                              onPressed: _transactions.length >= _pageSize
                                  ? () {
                                      setState(() {
                                        _currentPage++;
                                      });
                                      _loadData();
                                    }
                                  : null,
                            ),
                          ],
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
