import 'dart:convert';

import 'package:fast_sales/backend/models/customer.dart';
import 'package:fast_sales/backend/models/location.dart';
import 'package:fast_sales/backend/models/product.dart';
import 'package:fast_sales/backend/models/sale.dart';
import 'package:fast_sales/backend/models/staff.dart';
import 'package:fast_sales/backend/models/stock_level.dart';
import 'package:fast_sales/offline/offline_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

SaleInput _buildInput({
  String receipt = 'REC-1',
  String staffId = 'staff-1',
  int price = 1000,
  int quantity = 1,
}) {
  final date = DateTime.utc(2026, 1, 1, 10).toIso8601String();
  final total = price * quantity;
  return SaleInput(
    dateAndTime: date,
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

PendingSale _pendingFrom(SaleInput input) {
  return PendingSale(
    localId: input.receiptNumber,
    payload: input.toJson(),
    receiptNumber: input.receiptNumber,
    staffId: input.staffResponsible,
    totalCents: input.totalCents,
    createdAt: input.dateAndTime,
    lines: [
      PendingSaleLine(
        productId: 'prod-1',
        productName: 'Widget',
        quantity: 1,
        unitPriceCents: 1000,
        totalCents: 1000,
      ),
    ],
  );
}

Product _product(String id) => Product(
  id: id,
  name: 'Product $id',
  description: 'Description',
  priceCents: 500,
  stock: 10,
  productType: ProductType.physicalGood,
  details: const [],
);

Location _location(String id, String name) => Location(
  id: id,
  name: name,
  code: name.toUpperCase(),
  locationType: LocationType.shop,
  address: '1 High Street',
  isActive: true,
);

StockLevel _stockLevel(String locationId, String productId, int quantity) =>
    StockLevel(
      locationId: locationId,
      locationName: 'Main',
      productId: productId,
      productName: 'Product',
      productType: ProductType.physicalGood,
      quantity: quantity,
      totalStock: quantity + 10,
    );

Customer _customer(String id) => Customer(
  id: id,
  firstName: 'First',
  lastName: 'Last',
  mobileNumber: '000',
  email: 'a@b.c',
  dateOfBirth: '1990-01-01',
  details: const [],
);

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUp(() {
    SharedPreferences.setMockInitialValues({});
  });

  test('queues, updates, and removes pending sales', () async {
    final store = SharedPreferencesOfflineStore();
    final input = _buildInput();
    final pending = _pendingFrom(input);

    await store.enqueueSale(pending);
    var loaded = await store.loadPendingSales();
    expect(loaded, hasLength(1));
    expect(loaded.single.localId, 'REC-1');

    await store.updatePendingSale(
      loaded.single.copyWith(
        status: PendingSaleStatus.failed,
        lastError: 'out of stock',
      ),
    );
    loaded = await store.loadPendingSales();
    expect(loaded.single.status, PendingSaleStatus.failed);
    expect(loaded.single.lastError, 'out of stock');

    await store.removePendingSale('REC-1');
    expect(await store.loadPendingSales(), isEmpty);
  });

  test('enqueue is idempotent for the same receipt number', () async {
    final store = SharedPreferencesOfflineStore();
    final pending = _pendingFrom(_buildInput());

    await store.enqueueSale(pending);
    await store.enqueueSale(pending);

    expect(await store.loadPendingSales(), hasLength(1));
  });

  test('persists product, customer and staff snapshots', () async {
    final store = SharedPreferencesOfflineStore();
    await store.saveProducts([_product('p1'), _product('p2')]);
    await store.saveCustomers([_customer('c1')]);
    await store.saveCurrentStaff(
      Staff(
        id: 'staff-1',
        firstName: 'Ada',
        lastName: 'Lovelace',
        mobileNumber: '123',
        photoLink: '',
        staffId: 'EMP-1',
        username: 'ada',
        passwordHash: null,
      ),
    );

    expect(await store.loadProducts(), hasLength(2));
    expect((await store.loadCustomers()).single.id, 'c1');
    expect((await store.loadCurrentStaff())?.username, 'ada');
  });

  test('tolerates corrupt stored JSON', () async {
    SharedPreferences.setMockInitialValues({
      'offline.products': '{not json',
      'offline.pending_sales': jsonEncode([
        {'local_id': 'REC-ok', 'payload': <String, dynamic>{}},
        42,
        {
          'local_id': 'REC-broken',
          'payload': 'not a map',
          'lines': 'not a list',
        },
      ]),
    });
    final store = SharedPreferencesOfflineStore();

    expect(await store.loadProducts(), isEmpty);
    final pending = await store.loadPendingSales();
    expect(pending.map((sale) => sale.localId).toList(), ['REC-ok']);
  });

  test('concurrent enqueues never lose an entry', () async {
    final store = SharedPreferencesOfflineStore();
    final futures = List.generate(
      25,
      (index) =>
          store.enqueueSale(_pendingFrom(_buildInput(receipt: 'REC-$index'))),
    );
    await Future.wait(futures);

    final loaded = await store.loadPendingSales();
    expect(loaded, hasLength(25));
  });

  test('persists locations and per-location stock snapshots', () async {
    final store = SharedPreferencesOfflineStore();
    await store.saveLocations([
      _location('loc-1', 'Main'),
      _location('loc-2', 'Branch'),
    ]);
    expect(await store.loadLocations(), hasLength(2));

    await store.saveStockLevels('loc-1', [_stockLevel('loc-1', 'p1', 4)]);
    expect((await store.loadStockLevels('loc-1'))!.single.quantity, 4);
    // No snapshot has ever been saved for loc-2.
    expect(await store.loadStockLevels('loc-2'), isNull);

    await store.saveStockLevels('loc-2', []);
    expect(await store.loadStockLevels('loc-2'), isEmpty);
  });

  test('tolerates corrupt location and stock snapshots', () async {
    SharedPreferences.setMockInitialValues({
      'offline.locations': '{bad json',
      'offline.stock.loc-1': 'not json',
    });
    final store = SharedPreferencesOfflineStore();

    expect(await store.loadLocations(), isEmpty);
    expect(await store.loadStockLevels('loc-1'), isNull);
  });
}
