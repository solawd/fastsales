import 'dart:async';
import 'dart:math';

import 'package:fast_sales/auth_service.dart';
import 'package:fast_sales/backend/models/product.dart';
import 'package:fast_sales/backend/models/sale.dart';
import 'package:fast_sales/backend/services/api_service.dart';
import 'package:fast_sales/backend/services/customer_service.dart';
import 'package:fast_sales/backend/services/location_service.dart';
import 'package:fast_sales/backend/services/product_service.dart';
import 'package:fast_sales/backend/services/sales_service.dart';
import 'package:fast_sales/backend/services/staff_service.dart';
import 'package:fast_sales/offline/connectivity_service.dart';
import 'package:fast_sales/offline/offline_store.dart';
import 'package:fast_sales/offline/sale_sync_service.dart';
import 'package:flutter_test/flutter_test.dart';

class FakeConnectivityService implements ConnectivityService {
  bool online;
  final _controller = StreamController<bool>.broadcast();

  FakeConnectivityService(this.online);

  @override
  Future<bool> isOnline() async => online;

  @override
  Stream<bool> get onStatusChange => _controller.stream;

  void emit(bool value) {
    online = value;
    _controller.add(value);
  }

  Future<void> dispose() => _controller.close();
}

class FakeAuthService extends AuthService {
  String? staffId = 'staff-1';
  String? token = 'test-token';
  bool expired = false;

  @override
  Future<String?> getToken() async => token;

  @override
  Future<String?> getStaffId() async => staffId;

  @override
  Future<bool> isTokenExpired() async => expired;
}

class FakeSalesService extends SalesService {
  final List<SaleInput> sent = [];
  Future<Sale> Function(SaleInput input)? onSend;

  @override
  Future<Sale> createSalesTransaction(
    SaleInput input, {
    bool handleAuthRedirect = true,
  }) {
    sent.add(input);
    final handler = onSend;
    if (handler != null) return handler(input);
    return Future.value(_saleFrom(input));
  }
}

class NoopProductService extends ProductService {
  NoopProductService(OfflineStore store) : super(store: store);

  @override
  Future<void> refreshCatalog() async {}
}

class NoopCustomerService extends CustomerService {
  NoopCustomerService(OfflineStore store) : super(store: store);

  @override
  Future<void> refreshCache() async {}
}

class NoopStaffService extends StaffService {
  NoopStaffService(OfflineStore store, AuthService auth)
    : super(store: store, authService: auth);

  @override
  Future<void> refreshCache() async {}
}

class NoopLocationService extends LocationService {
  NoopLocationService(OfflineStore store) : super(store: store);

  @override
  Future<void> refreshCache() async {}
}

Sale _saleFrom(SaleInput input) {
  return Sale(
    id: 'remote-${input.receiptNumber}',
    dateAndTime: input.dateAndTime,
    saleItems: const [],
    totalCents: input.totalCents,
    discount: input.discount,
    totalResolved: input.totalResolved,
    salesChannel: input.salesChannel,
    staffResponsible: input.staffResponsible,
    companyBranch: input.companyBranch,
    carNumber: input.carNumber,
    receiptNumber: input.receiptNumber,
  );
}

SaleInput _buildInput({
  String receipt = 'REC-1',
  String staffId = 'staff-1',
  String? locationId = 'loc-1',
  int price = 1500,
  int quantity = 1,
}) {
  final date = DateTime.utc(2026, 1, 1, 10).toIso8601String();
  final total = price * quantity;
  return SaleInput(
    dateAndTime: date,
    locationId: locationId,
    saleItems: [
      SaleItemInput(
        productId: 'prod-1',
        dateOfSale: date,
        quantity: quantity,
        discount: 0,
        totalCents: total,
        totalResolved: total,
        unitPriceCents: price,
      ),
    ],
    totalCents: total,
    discount: 0,
    totalResolved: total,
    salesChannel: SalesChannel.mobile,
    staffResponsible: staffId,
    companyBranch: 'HQ',
    carNumber: 'N/A',
    receiptNumber: receipt,
    payments: [PaymentInput(method: 'cash', amountCents: total)],
  );
}

class Harness {
  final InMemoryOfflineStore store = InMemoryOfflineStore();
  final FakeConnectivityService connectivity;
  final FakeAuthService auth = FakeAuthService();
  final FakeSalesService sales = FakeSalesService();
  late final SaleSyncService service;

  Harness({bool online = false})
    : connectivity = FakeConnectivityService(online) {
    service = SaleSyncService(
      store: store,
      salesService: sales,
      connectivity: connectivity,
      authService: auth,
      productService: NoopProductService(store),
      customerService: NoopCustomerService(store),
      staffService: NoopStaffService(store, auth),
      locationService: NoopLocationService(store),
      idGenerator: LocalIdGenerator(random: Random(7)),
    );
  }

  Future<void> initialize() async {
    await service.initialize();
  }

  void dispose() {
    service.dispose();
    unawaited(connectivity.dispose());
  }
}

void main() {
  test('offline submit queues the sale with its captured price', () async {
    final harness = Harness(online: false);
    addTearDown(harness.dispose);
    await harness.initialize();

    final sale = await harness.service.submitSale(
      _buildInput(),
      lines: const [
        PendingSaleLine(
          productId: 'prod-1',
          productName: 'Widget',
          quantity: 1,
          unitPriceCents: 1500,
          totalCents: 1500,
        ),
      ],
      staffName: 'Ada Lovelace',
      locationName: 'Main Store',
      currencySymbol: 'GHS',
    );

    expect(harness.sales.sent, isEmpty);
    expect(sale.status, 'pending_sync');
    expect(harness.service.pendingCount, 1);
    expect(harness.store.pendingSales, hasLength(1));
    final queued = harness.service.queuedSales.single;
    expect(queued.payload['location_id'], 'loc-1');
    expect(queued.locationName, 'Main Store');
    expect(
      (queued.payload['sale_items'] as List).first['unit_price_cents'],
      1500,
    );
    expect(queued.lines.single.productName, 'Widget');
  });

  test('online submit posts immediately and keeps the queue empty', () async {
    final harness = Harness(online: true);
    addTearDown(harness.dispose);
    await harness.initialize();

    final sale = await harness.service.submitSale(_buildInput());

    expect(harness.sales.sent, hasLength(1));
    expect(sale.status, 'posted');
    expect(harness.service.pendingCount, 0);
    expect(harness.store.pendingSales, isEmpty);
  });

  test('a network failure during submit queues exactly once', () async {
    final harness = Harness(online: true);
    addTearDown(harness.dispose);
    await harness.initialize();
    harness.sales.onSend = (_) async => throw const NetworkException('offline');

    final sale = await harness.service.submitSale(_buildInput());

    expect(harness.sales.sent, hasLength(1));
    expect(sale.status, 'pending_sync');
    expect(harness.service.pendingCount, 1);
    expect(harness.store.pendingSales, hasLength(1));
  });

  test(
    'a server 5xx during submit is queued for an idempotent retry',
    () async {
      final harness = Harness(online: true);
      addTearDown(harness.dispose);
      await harness.initialize();
      harness.sales.onSend = (_) async =>
          throw const ApiException(503, 'unavailable');

      final sale = await harness.service.submitSale(_buildInput());

      expect(sale.status, 'pending_sync');
      expect(harness.service.pendingCount, 1);
      expect(harness.store.pendingSales, hasLength(1));
    },
  );

  test(
    'a stock conflict during an online submit is surfaced, not queued',
    () async {
      final harness = Harness(online: true);
      addTearDown(harness.dispose);
      await harness.initialize();
      harness.sales.onSend = (_) async => throw const StockConflictException();

      await expectLater(
        harness.service.submitSale(_buildInput()),
        throwsA(isA<StockConflictException>()),
      );
      expect(harness.store.pendingSales, isEmpty);
    },
  );

  test(
    'queued sale keeps the captured price across catalogue refreshes',
    () async {
      final harness = Harness(online: false);
      addTearDown(harness.dispose);
      await harness.initialize();

      await harness.service.submitSale(_buildInput(price: 1500));
      await harness.store.saveProducts([
        Product(
          id: 'prod-1',
          name: 'Widget',
          description: '',
          priceCents: 9900,
          stock: 1,
          productType: ProductType.physicalGood,
          details: const [],
        ),
      ]);

      final queued = harness.service.queuedSales.single;
      expect(queued.toInput().saleItems.single.unitPriceCents, 1500);
    },
  );

  test('reconnect syncs a queued sale once and clears it', () async {
    final harness = Harness(online: false);
    addTearDown(harness.dispose);
    await harness.initialize();
    await harness.service.submitSale(_buildInput());

    harness.connectivity.online = true;
    await harness.service.retryNow();

    expect(harness.sales.sent, hasLength(1));
    expect(harness.service.pendingCount, 0);
    expect(harness.store.pendingSales, isEmpty);
  });

  test('receipt number is stable across retries', () async {
    final harness = Harness(online: false);
    addTearDown(harness.dispose);
    await harness.initialize();
    await harness.service.submitSale(_buildInput(receipt: 'REC-stable'));

    harness.sales.onSend = (_) async => throw const NetworkException('down');
    harness.connectivity.online = true;
    await harness.service.retryNow();

    harness.sales.onSend = null;
    await harness.service.retryNow();

    expect(harness.sales.sent, hasLength(2));
    expect(harness.sales.sent[0].receiptNumber, 'REC-stable');
    expect(harness.sales.sent[1].receiptNumber, 'REC-stable');
    expect(harness.service.pendingCount, 0);
  });

  test('stock conflict marks a sale failed and keeps it', () async {
    final harness = Harness(online: false);
    addTearDown(harness.dispose);
    await harness.initialize();
    await harness.service.submitSale(_buildInput());
    harness.sales.onSend = (_) async => throw const StockConflictException();

    harness.connectivity.online = true;
    await harness.service.retryNow();

    expect(harness.service.failedCount, 1);
    expect(harness.service.pendingCount, 0);
    final failed = harness.service.queuedSales.single;
    expect(failed.lastError, contains('stock'));
  });

  test('retryFailed re-sends retained failures', () async {
    final harness = Harness(online: false);
    addTearDown(harness.dispose);
    await harness.initialize();
    await harness.service.submitSale(_buildInput(receipt: 'REC-retry'));
    harness.sales.onSend = (_) async => throw const StockConflictException();

    harness.connectivity.online = true;
    await harness.service.retryNow();
    expect(harness.service.failedCount, 1);

    harness.sales.onSend = null;
    await harness.service.retryFailed();
    expect(harness.service.failedCount, 0);
    expect(harness.store.pendingSales, isEmpty);
  });

  test('discard removes a failed sale only on request', () async {
    final harness = Harness(online: false);
    addTearDown(harness.dispose);
    await harness.initialize();
    await harness.service.submitSale(_buildInput());
    harness.sales.onSend = (_) async => throw const StockConflictException();

    harness.connectivity.online = true;
    await harness.service.retryNow();
    final failed = harness.service.queuedSales.single;
    expect(harness.store.pendingSales, hasLength(1));

    await harness.service.discard(failed);
    expect(harness.store.pendingSales, isEmpty);
    expect(harness.service.failedCount, 0);
  });

  test('a different staff member cannot sync another user sale', () async {
    final harness = Harness(online: false);
    addTearDown(harness.dispose);
    await harness.initialize();
    await harness.service.submitSale(
      _buildInput(staffId: 'staff-original'),
      staffName: 'Original User',
    );
    harness.auth.staffId = 'staff-other';

    harness.connectivity.online = true;
    await harness.service.retryNow();

    expect(harness.sales.sent, isEmpty);
    expect(harness.service.failedCount, 1);
    expect(
      harness.service.queuedSales.single.lastError,
      contains('Sign in as'),
    );
  });

  test('401 preserves the queue and asks for a sign-in', () async {
    final harness = Harness(online: false);
    addTearDown(harness.dispose);
    await harness.initialize();
    await harness.service.submitSale(_buildInput());
    harness.sales.onSend = (_) async => throw const UnauthorizedException();

    harness.connectivity.online = true;
    await harness.service.retryNow();

    expect(harness.service.needsAuth, isTrue);
    expect(harness.service.pendingCount, 1);
    expect(harness.store.pendingSales, hasLength(1));
  });

  test('an expired token stops before sending', () async {
    final harness = Harness(online: false);
    addTearDown(harness.dispose);
    await harness.initialize();
    await harness.service.submitSale(_buildInput());
    harness.auth.expired = true;

    harness.connectivity.online = true;
    await harness.service.retryNow();

    expect(harness.sales.sent, isEmpty);
    expect(harness.service.needsAuth, isTrue);
    expect(harness.service.pendingCount, 1);
  });

  test('server errors leave the sale pending instead of failing it', () async {
    final harness = Harness(online: false);
    addTearDown(harness.dispose);
    await harness.initialize();
    await harness.service.submitSale(_buildInput());
    harness.sales.onSend = (_) async =>
        throw const ApiException(500, 'server error');

    harness.connectivity.online = true;
    await harness.service.retryNow();

    expect(harness.service.failedCount, 0);
    expect(harness.service.pendingCount, 1);
    expect(harness.store.pendingSales, hasLength(1));
  });

  test('SaleInput keeps location_id across queue serialization', () {
    final input = _buildInput(locationId: 'loc-99');
    final restored = SaleInput.fromJson(input.toJson());
    expect(restored.locationId, 'loc-99');

    final withoutLocation = SaleInput.fromJson(
      _buildInput(locationId: null).toJson(),
    );
    expect(withoutLocation.locationId, isNull);
  });
}
