import 'dart:async';

import 'package:flutter/foundation.dart';

import '../auth_service.dart';
import '../backend/models/sale.dart';
import '../backend/services/api_service.dart';
import '../backend/services/customer_service.dart';
import '../backend/services/location_service.dart';
import '../backend/services/product_service.dart';
import '../backend/services/sales_service.dart';
import '../backend/services/staff_service.dart';
import 'connectivity_service.dart';
import 'offline_store.dart';

/// Owns the offline sales outbox: queues sales captured while disconnected and
/// drains them when the API is reachable again.
class SaleSyncService extends ChangeNotifier {
  static SaleSyncService? _instance;

  static SaleSyncService get instance {
    final service = _instance;
    if (service == null) {
      throw StateError('SaleSyncService has not been initialized');
    }
    return service;
  }

  static SaleSyncService? get maybeInstance => _instance;

  static void setInstance(SaleSyncService service) {
    _instance = service;
  }

  static const Duration _initialBackoff = Duration(seconds: 30);
  static const Duration _maxBackoff = Duration(minutes: 5);

  final OfflineStore store;
  final SalesService salesService;
  final ConnectivityService connectivity;
  final AuthService authService;
  final ProductService productService;
  final CustomerService customerService;
  final StaffService staffService;
  final LocationService locationService;
  final LocalIdGenerator idGenerator;

  final List<PendingSale> _pending = [];
  StreamSubscription<bool>? _connectivitySub;
  Timer? _retryTimer;
  Duration _backoff = _initialBackoff;
  bool _online = true;
  bool _syncing = false;
  bool _needsAuth = false;
  bool _initialized = false;
  bool _disposed = false;

  factory SaleSyncService({
    OfflineStore? store,
    SalesService? salesService,
    ConnectivityService? connectivity,
    AuthService? authService,
    ProductService? productService,
    CustomerService? customerService,
    StaffService? staffService,
    LocationService? locationService,
    LocalIdGenerator? idGenerator,
  }) {
    final resolvedStore = store ?? SharedPreferencesOfflineStore();
    return SaleSyncService._(
      store: resolvedStore,
      salesService: salesService ?? SalesService(),
      connectivity: connectivity ?? ConnectivityPlusService(),
      authService: authService ?? AuthService(),
      productService: productService ?? ProductService(store: resolvedStore),
      customerService: customerService ?? CustomerService(store: resolvedStore),
      staffService: staffService ?? StaffService(store: resolvedStore),
      locationService: locationService ?? LocationService(store: resolvedStore),
      idGenerator: idGenerator ?? LocalIdGenerator(),
    );
  }

  SaleSyncService._({
    required this.store,
    required this.salesService,
    required this.connectivity,
    required this.authService,
    required this.productService,
    required this.customerService,
    required this.staffService,
    required this.locationService,
    required this.idGenerator,
  });

  bool get isOnline => _online;
  bool get isSyncing => _syncing;
  bool get needsAuth => _needsAuth;
  bool get isInitialized => _initialized;

  List<PendingSale> get queuedSales {
    final sales = List<PendingSale>.of(_pending);
    sales.sort((a, b) => b.createdAt.compareTo(a.createdAt));
    return List.unmodifiable(sales);
  }

  int get pendingCount =>
      _pending.where((sale) => sale.status == PendingSaleStatus.pending).length;

  int get failedCount =>
      _pending.where((sale) => sale.status == PendingSaleStatus.failed).length;

  List<PendingSale> get pendingSalesToday =>
      _pending.where((sale) => sale.isToday).toList();

  Future<void> initialize() async {
    if (_initialized) return;
    _initialized = true;
    _online = await connectivity.isOnline();
    _pending
      ..clear()
      ..addAll(await store.loadPendingSales());
    _connectivitySub = connectivity.onStatusChange.listen(
      _onConnectivityChanged,
    );
    _notify();
    if (_online) {
      unawaited(_startupRefresh());
    }
  }

  Future<void> _startupRefresh() async {
    await refreshOfflineData();
    await syncPending();
  }

  void _onConnectivityChanged(bool online) {
    if (_disposed) return;
    _online = online;
    if (online) {
      _backoff = _initialBackoff;
      unawaited(refreshOfflineData());
      unawaited(syncPending());
    } else {
      _cancelRetry();
    }
    _notify();
  }

  /// Sends a sale now, or queues it locally when the network is unavailable.
  Future<Sale> submitSale(
    SaleInput input, {
    List<PendingSaleLine> lines = const [],
    String? customerName,
    String staffName = '',
    String locationName = '',
    String currencySymbol = 'GHS',
  }) async {
    final pending = PendingSale(
      localId: input.receiptNumber,
      payload: input.toJson(),
      receiptNumber: input.receiptNumber,
      staffId: input.staffResponsible,
      staffName: staffName,
      locationName: locationName,
      customerName: customerName,
      currencySymbol: currencySymbol,
      totalCents: input.totalCents,
      createdAt: input.dateAndTime,
      lines: lines,
    );

    if (_online) {
      try {
        final sale = await salesService.createSalesTransaction(input);
        _needsAuth = false;
        return sale;
      } on NetworkException {
        // The server may be unreachable even though the device reports a
        // network; queue the sale and let the retry timer try again.
      } on ApiException catch (error) {
        // A 5xx may simply mean the request failed before the sale was
        // recorded. Queue it: the receipt number makes the retry idempotent.
        if (!error.isRetryable) rethrow;
      }
    }

    await store.enqueueSale(pending);
    _pending.add(pending);
    _needsAuth = false;
    _scheduleRetry();
    _notify();
    return pending.toSale();
  }

  /// Drains pending sales in capture order. Failed sales are retained and
  /// surfaced to the user rather than discarded.
  Future<void> syncPending() async {
    if (_disposed || _syncing || !_online) return;

    final pending =
        _pending
            .where((sale) => sale.status == PendingSaleStatus.pending)
            .toList()
          ..sort((a, b) => a.createdAt.compareTo(b.createdAt));
    if (pending.isEmpty) {
      _cancelRetry();
      return;
    }

    _syncing = true;
    _needsAuth = false;
    _notify();
    try {
      if (await authService.isTokenExpired()) {
        _needsAuth = true;
        return;
      }
      final staffId = await authService.getStaffId();
      if (staffId == null) {
        _needsAuth = true;
        return;
      }

      for (final entry in pending) {
        if (!_pending.any((sale) => sale.localId == entry.localId)) {
          continue; // discarded while the sync was running
        }
        if (entry.staffId != staffId) {
          await _markFailed(
            entry,
            'Sign in as ${entry.staffName.isEmpty ? 'the original staff member' : entry.staffName} to sync this sale.',
          );
          continue;
        }
        try {
          await salesService.createSalesTransaction(
            entry.toInput(),
            handleAuthRedirect: false,
          );
          await _remove(entry);
          _backoff = _initialBackoff;
        } on NetworkException {
          break;
        } on UnauthorizedException {
          _needsAuth = true;
          break;
        } on ApiException catch (error) {
          if (error.isRetryable) {
            break;
          }
          await _markFailed(entry, error.toString());
        } catch (error) {
          await _markFailed(entry, error.toString());
        }
      }
    } finally {
      _syncing = false;
      _scheduleRetry();
      _notify();
    }
  }

  Future<void> retryFailed() async {
    final failed = _pending
        .where((sale) => sale.status == PendingSaleStatus.failed)
        .toList();
    if (failed.isEmpty) return;
    for (final entry in failed) {
      final updated = entry.copyWith(
        status: PendingSaleStatus.pending,
        attempts: 0,
        clearLastError: true,
      );
      await store.updatePendingSale(updated);
      _replace(updated);
    }
    _needsAuth = false;
    _notify();
    await syncPending();
  }

  Future<void> retryNow() async {
    _backoff = _initialBackoff;
    _online = await connectivity.isOnline();
    _notify();
    await syncPending();
  }

  Future<void> discard(PendingSale sale) async {
    await store.removePendingSale(sale.localId);
    _pending.removeWhere((entry) => entry.localId == sale.localId);
    _scheduleRetry();
    _notify();
  }

  Future<void> discardAllFailed() async {
    final failed = _pending
        .where((sale) => sale.status == PendingSaleStatus.failed)
        .toList();
    for (final sale in failed) {
      await store.removePendingSale(sale.localId);
      _pending.removeWhere((entry) => entry.localId == sale.localId);
    }
    _notify();
  }

  /// Called after a successful sign-in: clears the auth block, refreshes the
  /// cached data and drains anything queued from the previous session.
  Future<void> handleSignedIn() async {
    _needsAuth = false;
    _backoff = _initialBackoff;
    _notify();
    await refreshOfflineData();
    await syncPending();
  }

  /// Called after the current user signs out. The outbox is kept on the device
  /// and will sync after the original staff member signs back in.
  void handleSignedOut() {
    _needsAuth = _pending.isNotEmpty;
    _cancelRetry();
    _notify();
  }

  /// Refreshes the cached catalogue and staff profile used by the POS offline.
  Future<void> refreshOfflineData() async {
    if (!_online || _needsAuth) return;
    if (await authService.getToken() == null) return;
    await _safely(locationService.refreshCache);
    await _safely(productService.refreshCatalog);
    await _safely(customerService.refreshCache);
    await _safely(staffService.refreshCache);
  }

  Future<void> _safely(Future<void> Function() action) async {
    try {
      await action();
    } on NetworkException {
      // Keep serving cached data; the next connectivity/retry event refreshes.
    } on UnauthorizedException {
      _needsAuth = true;
      _notify();
    } catch (_) {
      // Background refresh must not disturb the cashier.
    }
  }

  Future<void> _markFailed(PendingSale entry, String message) async {
    final updated = entry.copyWith(
      status: PendingSaleStatus.failed,
      attempts: entry.attempts + 1,
      lastError: message,
    );
    await store.updatePendingSale(updated);
    _replace(updated);
  }

  Future<void> _remove(PendingSale entry) async {
    await store.removePendingSale(entry.localId);
    _pending.removeWhere((sale) => sale.localId == entry.localId);
  }

  void _replace(PendingSale sale) {
    final index = _pending.indexWhere((entry) => entry.localId == sale.localId);
    if (index == -1) return;
    _pending[index] = sale;
  }

  void _scheduleRetry() {
    if (_disposed || !_online || _needsAuth) return;
    if (!_pending.any((sale) => sale.status == PendingSaleStatus.pending)) {
      _cancelRetry();
      return;
    }
    _cancelRetry();
    _retryTimer = Timer(_backoff, () {
      unawaited(syncPending());
    });
    final doubled = _backoff * 2;
    _backoff = doubled > _maxBackoff ? _maxBackoff : doubled;
  }

  void _cancelRetry() {
    _retryTimer?.cancel();
    _retryTimer = null;
  }

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    _cancelRetry();
    _connectivitySub?.cancel();
    super.dispose();
  }
}
