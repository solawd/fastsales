import 'package:flutter/material.dart';
import 'package:intl/intl.dart';

import '../login_page.dart';
import 'offline_store.dart';
import 'sale_sync_service.dart';

/// App-wide indicator for offline mode and the sales outbox.
class SyncStatusBanner extends StatelessWidget {
  const SyncStatusBanner({super.key});

  @override
  Widget build(BuildContext context) {
    final service = SaleSyncService.maybeInstance;
    if (service == null) return const SizedBox.shrink();

    return ListenableBuilder(
      listenable: service,
      builder: (context, _) {
        final style = _styleFor(service);
        if (style == null) return const SizedBox.shrink();
        return Material(
          color: style.background,
          child: InkWell(
            onTap: () => _openQueue(context, service),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
              child: Row(
                children: [
                  Icon(style.icon, size: 18, color: style.foreground),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Text(
                      style.message,
                      style: TextStyle(
                        color: style.foreground,
                        fontSize: 13,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                  if (style.showChevron)
                    Icon(
                      Icons.chevron_right,
                      size: 18,
                      color: style.foreground,
                    ),
                ],
              ),
            ),
          ),
        );
      },
    );
  }

  _BannerStyle? _styleFor(SaleSyncService service) {
    final queued = service.pendingCount + service.failedCount;
    if (service.needsAuth && queued > 0) {
      return _BannerStyle(
        message:
            'Sign in to sync $queued sale${queued == 1 ? '' : 's'} saved on this device',
        background: const Color(0xFFFFF4E5),
        foreground: const Color(0xFF8A4B00),
        icon: Icons.lock_clock,
      );
    }
    if (service.failedCount > 0) {
      final failed = service.failedCount;
      return _BannerStyle(
        message:
            '$failed sale${failed == 1 ? '' : 's'} failed to sync — tap to review',
        background: const Color(0xFFFDECEC),
        foreground: const Color(0xFF9B1C1C),
        icon: Icons.error_outline,
      );
    }
    if (!service.isOnline) {
      final pending = service.pendingCount;
      return _BannerStyle(
        message: pending > 0
            ? 'Offline — $pending sale${pending == 1 ? '' : 's'} will sync when the connection returns'
            : 'Offline — sales will be saved on this device and synced later',
        background: const Color(0xFFFFF4E5),
        foreground: const Color(0xFF8A4B00),
        icon: Icons.cloud_off,
        showChevron: pending > 0,
      );
    }
    if (service.isSyncing) {
      return _BannerStyle(
        message: 'Syncing ${service.pendingCount} sale(s)…',
        background: const Color(0xFFEAF2FB),
        foreground: const Color(0xFF0D1F40),
        icon: Icons.sync,
      );
    }
    if (service.pendingCount > 0) {
      final pending = service.pendingCount;
      return _BannerStyle(
        message:
            '$pending sale${pending == 1 ? '' : 's'} waiting to sync — tap to view',
        background: const Color(0xFFEAF2FB),
        foreground: const Color(0xFF0D1F40),
        icon: Icons.cloud_upload_outlined,
      );
    }
    return null;
  }

  Future<void> _openQueue(BuildContext context, SaleSyncService service) async {
    if (service.needsAuth) {
      _signIn(context);
      return;
    }
    await showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.white,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(20)),
      ),
      builder: (context) => _SyncQueueSheet(service: service),
    );
  }
}

void _signIn(BuildContext context) {
  if (LoginPage.isShown) return;
  Navigator.of(context).pushAndRemoveUntil(
    MaterialPageRoute(builder: (context) => const LoginPage()),
    (route) => false,
  );
}

class _BannerStyle {
  final String message;
  final Color background;
  final Color foreground;
  final IconData icon;
  final bool showChevron;

  const _BannerStyle({
    required this.message,
    required this.background,
    required this.foreground,
    required this.icon,
    this.showChevron = true,
  });
}

class _SyncQueueSheet extends StatelessWidget {
  final SaleSyncService service;

  const _SyncQueueSheet({required this.service});

  @override
  Widget build(BuildContext context) {
    final height = MediaQuery.of(context).size.height * 0.7;
    return SafeArea(
      child: SizedBox(
        height: height,
        child: ListenableBuilder(
          listenable: service,
          builder: (context, _) {
            final sales = service.queuedSales;
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Padding(
                  padding: const EdgeInsets.fromLTRB(20, 20, 20, 8),
                  child: Row(
                    children: [
                      const Expanded(
                        child: Text(
                          'Sales waiting to sync',
                          style: TextStyle(
                            fontSize: 18,
                            fontWeight: FontWeight.bold,
                            color: Color(0xFF0D1F40),
                          ),
                        ),
                      ),
                      IconButton(
                        onPressed: () => Navigator.pop(context),
                        icon: const Icon(Icons.close),
                      ),
                    ],
                  ),
                ),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 20),
                  child: Row(
                    children: [
                      OutlinedButton.icon(
                        onPressed: service.isSyncing
                            ? null
                            : () => service.retryNow(),
                        icon: const Icon(Icons.sync, size: 18),
                        label: const Text('Retry now'),
                      ),
                      if (service.failedCount > 0) ...[
                        const SizedBox(width: 8),
                        OutlinedButton.icon(
                          onPressed: service.isSyncing
                              ? null
                              : () => service.retryFailed(),
                          icon: const Icon(Icons.refresh, size: 18),
                          label: const Text('Retry failed'),
                        ),
                      ],
                    ],
                  ),
                ),
                if (service.needsAuth)
                  const Padding(
                    padding: EdgeInsets.fromLTRB(20, 12, 20, 0),
                    child: Text(
                      'Your session expired. Sign in again to send these sales — '
                      'they will stay on this device until then.',
                      style: TextStyle(color: Color(0xFF8A4B00)),
                    ),
                  ),
                const SizedBox(height: 8),
                Expanded(
                  child: sales.isEmpty
                      ? const Center(child: Text('No queued sales.'))
                      : ListView.separated(
                          padding: const EdgeInsets.symmetric(horizontal: 16),
                          itemCount: sales.length,
                          separatorBuilder: (context, index) =>
                              const Divider(height: 1),
                          itemBuilder: (context, index) {
                            final sale = sales[index];
                            return _PendingSaleTile(
                              sale: sale,
                              service: service,
                            );
                          },
                        ),
                ),
              ],
            );
          },
        ),
      ),
    );
  }
}

class _PendingSaleTile extends StatelessWidget {
  final PendingSale sale;
  final SaleSyncService service;

  const _PendingSaleTile({required this.sale, required this.service});

  @override
  Widget build(BuildContext context) {
    final failed = sale.status == PendingSaleStatus.failed;
    final created = DateTime.tryParse(sale.createdAt)?.toLocal();
    final when = created == null
        ? sale.createdAt
        : DateFormat('MMM d, HH:mm').format(created);
    final people = [
      if (sale.locationName.isNotEmpty) sale.locationName,
      if (sale.customerName != null && sale.customerName!.isNotEmpty)
        sale.customerName!,
      if (sale.staffName.isNotEmpty) sale.staffName,
    ];
    return ListTile(
      contentPadding: const EdgeInsets.symmetric(horizontal: 4, vertical: 6),
      title: Text(
        sale.receiptNumber,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: const TextStyle(fontWeight: FontWeight.w600),
      ),
      subtitle: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            '$when · ${sale.currencySymbol} ${(sale.totalCents / 100).toStringAsFixed(2)}',
          ),
          if (people.isNotEmpty)
            Text(
              people.join(' · '),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: const TextStyle(fontSize: 12),
            ),
          if (failed && sale.lastError != null)
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: Text(
                sale.lastError!,
                style: const TextStyle(color: Color(0xFF9B1C1C), fontSize: 12),
              ),
            ),
        ],
      ),
      trailing: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
            decoration: BoxDecoration(
              color: failed ? const Color(0xFFFDECEC) : const Color(0xFFEAF2FB),
              borderRadius: BorderRadius.circular(12),
            ),
            child: Text(
              failed ? 'FAILED' : 'PENDING',
              style: TextStyle(
                fontSize: 10,
                fontWeight: FontWeight.bold,
                color: failed
                    ? const Color(0xFF9B1C1C)
                    : const Color(0xFF0D1F40),
              ),
            ),
          ),
          if (failed)
            IconButton(
              tooltip: 'Discard',
              icon: const Icon(Icons.delete_outline),
              onPressed: () => service.discard(sale),
            ),
        ],
      ),
    );
  }
}
