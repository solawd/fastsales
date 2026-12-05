import 'package:data_table_2/data_table_2.dart';
import 'package:flutter/material.dart';
import 'package:intl/intl.dart';
import 'auth_service.dart';
import 'backend/models/business_settings.dart';
import 'backend/models/sale.dart';
import 'backend/services/api_service.dart';
import 'backend/services/sales_service.dart';
import 'backend/services/settings_service.dart';
import 'offline/offline_store.dart';
import 'offline/sale_sync_service.dart';
import 'offline/session_location.dart';
import 'receipts/receipt_data.dart';
import 'receipts/receipt_printer.dart';
import 'widgets/app_drawer.dart';
import 'widgets/common_widgets.dart';

class SalesHistoryPage extends StatefulWidget {
  const SalesHistoryPage({super.key});

  @override
  State<SalesHistoryPage> createState() => _SalesHistoryPageState();
}

class _SalesHistoryPageState extends State<SalesHistoryPage> {
  final _salesService = SalesService();
  final _settingsService = SettingsService();
  final _queryController = TextEditingController();
  final _startDateController = TextEditingController();
  final _endDateController = TextEditingController();

  List<Sale> _transactions = [];
  List<PendingSale> _pendingSales = [];
  bool _isLoading = true;
  bool _offlineFallback = false;
  BusinessSettings _settings = BusinessSettings.defaults;
  String? _errorMessage;
  int _currentPage = 1;
  int _lastQueuedCount = 0;
  final int _pageSize =
      10; // Modified from 20 to 10 so backend and frontend align precisely on 10

  @override
  void initState() {
    super.initState();
    _loadData();
    _loadSettings();
    SaleSyncService.maybeInstance?.addListener(_onSyncChanged);
  }

  Future<void> _loadSettings() async {
    final settings = await _settingsService.load();
    if (!mounted) return;
    setState(() => _settings = settings);
  }

  Future<void> _printReceipt(Sale sale) async {
    final receipt = ReceiptData.fromSale(
      sale,
      settings: _settings,
      currencySymbol: AuthService.currencySymbol,
      storeName: SessionLocation.instance.current?.name ?? '',
      isCopy: true,
    );
    final outcome = await ReceiptPrinter.instance.print(receipt);
    if (!mounted) return;
    final message = outcome.message;
    if (message != null) {
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(message)));
    }
  }

  @override
  void dispose() {
    SaleSyncService.maybeInstance?.removeListener(_onSyncChanged);
    super.dispose();
  }

  void _onSyncChanged() {
    final service = SaleSyncService.maybeInstance;
    if (service == null) return;
    final count = service.pendingCount + service.failedCount;
    if (count != _lastQueuedCount) {
      _lastQueuedCount = count;
      _loadData();
    }
  }

  Future<void> _loadData() async {
    setState(() {
      _isLoading = true;
      _errorMessage = null;
    });

    final syncService = SaleSyncService.maybeInstance;
    _pendingSales = syncService?.queuedSales ?? const [];
    _lastQueuedCount =
        (syncService?.pendingCount ?? 0) + (syncService?.failedCount ?? 0);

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
          _offlineFallback = false;
          _isLoading = false;
        });
      }
    } on NetworkException {
      if (mounted) {
        setState(() {
          _transactions = [];
          _offlineFallback = true;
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
    final localOnly =
        sale.status == 'pending_sync' || sale.status == 'failed_sync';
    showDialog(
      context: context,
      builder: (context) => AlertDialog(
        title: Text('Transaction ${sale.receiptNumber}'),
        content: localOnly
            ? _detailsContent(sale, pending: true)
            : FutureBuilder<Sale>(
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
                  return _detailsContent(snapshot.data!);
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

  Widget _detailsContent(Sale fullSale, {bool pending = false}) {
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
            Text('Channel: ${fullSale.salesChannel.name.toUpperCase()}'),
          ],
          if (pending)
            const Padding(
              padding: EdgeInsets.only(top: 6),
              child: Text(
                'Saved on this device — waiting to sync.',
                style: TextStyle(color: Color(0xFF8A4B00), fontSize: 12),
              ),
            ),
          const Divider(),
          const Text('Items:', style: TextStyle(fontWeight: FontWeight.bold)),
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
                          item.productName ?? 'Product Info Unavailable',
                        ),
                        subtitle: Text('Qty: ${item.quantity}'),
                        trailing: Text(
                          '${AuthService.currencySymbol} ${(item.totalCents / 100).toStringAsFixed(2)}',
                        ),
                      );
                    },
                  ),
          ),
          const Divider(),
          Align(
            alignment: Alignment.centerRight,
            child: TextButton.icon(
              onPressed: () => _printReceipt(fullSale),
              icon: const Icon(Icons.print, size: 18),
              label: const Text('Print receipt'),
            ),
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
                        if (_pendingSales.isNotEmpty)
                          _PendingSalesSection(
                            sales: _pendingSales,
                            onTap: (sale) =>
                                _showTransactionDetails(context, sale.toSale()),
                          ),
                        if (_offlineFallback)
                          const Padding(
                            padding: EdgeInsets.symmetric(vertical: 8),
                            child: Text(
                              'Offline — showing sales saved on this device only.',
                              style: TextStyle(
                                color: Color(0xFF8A4B00),
                                fontSize: 12,
                              ),
                            ),
                          ),
                        Expanded(
                          child: _transactions.isEmpty
                              ? Center(
                                  child: Text(
                                    _offlineFallback
                                        ? 'No synced transactions available offline.'
                                        : 'No transactions found.',
                                  ),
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

class _PendingSalesSection extends StatelessWidget {
  final List<PendingSale> sales;
  final ValueChanged<PendingSale> onTap;

  const _PendingSalesSection({required this.sales, required this.onTap});

  @override
  Widget build(BuildContext context) {
    return ContentCard(
      padding: const EdgeInsets.fromLTRB(16, 12, 16, 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            'Pending sync (${sales.length})',
            style: const TextStyle(
              fontWeight: FontWeight.bold,
              color: Color(0xFF0D1F40),
            ),
          ),
          const SizedBox(height: 4),
          ConstrainedBox(
            constraints: const BoxConstraints(maxHeight: 150),
            child: ListView.separated(
              shrinkWrap: true,
              itemCount: sales.length,
              separatorBuilder: (context, index) => const Divider(height: 1),
              itemBuilder: (context, index) {
                final sale = sales[index];
                final failed = sale.status == PendingSaleStatus.failed;
                final created = DateTime.tryParse(sale.createdAt)?.toLocal();
                final when = created == null
                    ? sale.createdAt
                    : DateFormat('MMM d, HH:mm').format(created);
                return ListTile(
                  dense: true,
                  contentPadding: EdgeInsets.zero,
                  onTap: () => onTap(sale),
                  title: Text(
                    sale.receiptNumber,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  subtitle: Text(
                    '$when · ${sale.currencySymbol} ${(sale.totalCents / 100).toStringAsFixed(2)}',
                  ),
                  trailing: Container(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 8,
                      vertical: 3,
                    ),
                    decoration: BoxDecoration(
                      color: failed
                          ? const Color(0xFFFDECEC)
                          : const Color(0xFFEAF2FB),
                      borderRadius: BorderRadius.circular(10),
                    ),
                    child: Text(
                      failed ? 'FAILED' : 'PENDING',
                      style: TextStyle(
                        fontSize: 9,
                        fontWeight: FontWeight.bold,
                        color: failed
                            ? const Color(0xFF9B1C1C)
                            : const Color(0xFF0D1F40),
                      ),
                    ),
                  ),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}
