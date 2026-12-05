import 'package:data_table_2/data_table_2.dart';
import 'package:flutter/material.dart';
import 'package:intl/intl.dart';

import 'auth_service.dart';
import 'backend/models/business_settings.dart';
import 'backend/models/sale.dart';
import 'backend/services/api_service.dart';
import 'backend/services/sales_service.dart';
import 'backend/services/settings_service.dart';
import 'backend/services/staff_service.dart';
import 'offline/sale_sync_service.dart';
import 'offline/session_location.dart';
import 'receipts/receipt_data.dart';
import 'receipts/receipt_printer.dart';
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
  final _authService = AuthService();
  final _settingsService = SettingsService();

  StaffSalesSummary? _salesStats;
  List<Sale> _transactions = [];
  bool _isLoading = true;
  bool _offlineFallback = false;
  int _lastQueuedCount = 0;
  BusinessSettings _settings = BusinessSettings.defaults;
  String? _errorMessage;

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
    final sessionLocation = SessionLocation.instance.current;
    final queuedToday = (syncService?.pendingSalesToday ?? const [])
        .where(
          (sale) =>
              sessionLocation == null ||
              sale.payload['location_id'] == sessionLocation.id,
        )
        .toList();
    final queuedSales = queuedToday.map((sale) => sale.toSale()).toList();
    _lastQueuedCount =
        (syncService?.pendingCount ?? 0) + (syncService?.failedCount ?? 0);

    try {
      final currentStaff = await _staffService.getCurrentStaff();
      final userId = currentStaff?.id ?? await _authService.getStaffId();
      if (userId == null) {
        throw Exception('Could not resolve staff details');
      }

      final today = DateTime.now();
      final dateStr = DateFormat('yyyy-MM-dd').format(today);

      // Fetch sales stats for the current staff
      final statsList = await _salesService.getSalesSummaryByStaff(
        startDate: dateStr,
        endDate: dateStr,
        staffId: userId,
        locationId: sessionLocation?.id,
      );

      final stats = statsList.isNotEmpty ? statsList.first : null;

      final transactions = await _staffService.getStaffTransactions(
        userId,
        startDate: dateStr,
        endDate: dateStr,
        locationId: sessionLocation?.id,
      );

      final queuedTotal = queuedToday.fold<int>(
        0,
        (sum, sale) => sum + sale.totalCents,
      );

      if (mounted) {
        setState(() {
          _salesStats = StaffSalesSummary(
            staffId: userId,
            staffName: stats?.staffName ?? currentStaff?.firstName ?? '',
            totalSalesCents: (stats?.totalSalesCents ?? 0) + queuedTotal,
            transactionCount:
                (stats?.transactionCount ?? 0) + queuedToday.length,
          );
          _transactions = [...queuedSales, ...transactions];
          _offlineFallback = false;
          _isLoading = false;
        });
      }
    } on NetworkException {
      // Keep the dashboard useful offline: show sales captured on the device.
      if (mounted) {
        setState(() {
          _salesStats = StaffSalesSummary(
            staffId: '',
            staffName: '',
            totalSalesCents: queuedToday.fold<int>(
              0,
              (sum, sale) => sum + sale.totalCents,
            ),
            transactionCount: queuedToday.length,
          );
          _transactions = queuedSales;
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

  @override
  Widget build(BuildContext context) {
    final sessionLocation = SessionLocation.instance.current;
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
                          sessionLocation == null
                              ? 'Today\'s Sales'
                              : 'Today\'s Sales · ${sessionLocation.name}',
                          textAlign: TextAlign.center,
                          style: Theme.of(context).textTheme.titleLarge
                              ?.copyWith(
                                fontWeight: FontWeight.bold,
                                color: const Color(0xFF0D1F40),
                              ),
                        ),
                        if (_offlineFallback)
                          const Padding(
                            padding: EdgeInsets.only(top: 4),
                            child: Text(
                              'Offline — showing sales saved on this device',
                              style: TextStyle(
                                color: Color(0xFF8A4B00),
                                fontSize: 12,
                              ),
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
                                    DataCell(
                                      Row(
                                        mainAxisSize: MainAxisSize.min,
                                        children: [
                                          Flexible(
                                            child: Text(
                                              sale.receiptNumber,
                                              overflow: TextOverflow.ellipsis,
                                            ),
                                          ),
                                          if (sale.status != 'posted')
                                            Padding(
                                              padding: const EdgeInsets.only(
                                                left: 6,
                                              ),
                                              child: _PendingBadge(
                                                failed:
                                                    sale.status ==
                                                    'failed_sync',
                                              ),
                                            ),
                                        ],
                                      ),
                                    ),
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
          Text('Date: ${fullSale.dateAndTime}'),
          Text(
            'Total: ${AuthService.currencySymbol}${fullSale.totalCents / 100}',
          ),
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
                          '${AuthService.currencySymbol}${item.totalCents / 100}',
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
}

class _PendingBadge extends StatelessWidget {
  final bool failed;

  const _PendingBadge({required this.failed});

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
      decoration: BoxDecoration(
        color: failed ? const Color(0xFFFDECEC) : const Color(0xFFEAF2FB),
        borderRadius: BorderRadius.circular(8),
      ),
      child: Text(
        failed ? 'FAILED' : 'PENDING',
        style: TextStyle(
          fontSize: 9,
          fontWeight: FontWeight.bold,
          color: failed ? const Color(0xFF9B1C1C) : const Color(0xFF0D1F40),
        ),
      ),
    );
  }
}
