import 'dart:async';
import 'dart:convert';
import 'dart:math';

import 'package:shared_preferences/shared_preferences.dart';

import '../backend/models/customer.dart';
import '../backend/models/location.dart';
import '../backend/models/product.dart';
import '../backend/models/sale.dart';
import '../backend/models/staff.dart';
import '../backend/models/stock_level.dart';

enum PendingSaleStatus {
  pending,
  failed;

  String get label => this == PendingSaleStatus.pending ? 'pending' : 'failed';

  static PendingSaleStatus fromJson(String? value) {
    return value == 'failed'
        ? PendingSaleStatus.failed
        : PendingSaleStatus.pending;
  }
}

/// A readable snapshot of one line, kept so pending sales can be shown without
/// resolving product IDs against a catalogue that may have changed.
class PendingSaleLine {
  final String productId;
  final String productName;
  final int quantity;
  final int unitPriceCents;
  final int totalCents;

  const PendingSaleLine({
    required this.productId,
    required this.productName,
    required this.quantity,
    required this.unitPriceCents,
    required this.totalCents,
  });

  factory PendingSaleLine.fromJson(Map<String, dynamic> json) {
    return PendingSaleLine(
      productId: json['product_id'] ?? '',
      productName: json['product_name'] ?? '',
      quantity: json['quantity'] ?? 0,
      unitPriceCents: json['unit_price_cents'] ?? 0,
      totalCents: json['total_cents'] ?? 0,
    );
  }

  Map<String, dynamic> toJson() => {
    'product_id': productId,
    'product_name': productName,
    'quantity': quantity,
    'unit_price_cents': unitPriceCents,
    'total_cents': totalCents,
  };
}

/// A sale captured on the device that has not yet been accepted by the server.
class PendingSale {
  final String localId;
  final Map<String, dynamic> payload;
  final String receiptNumber;
  final String staffId;
  final String staffName;
  final String locationName;
  final String? customerName;
  final String currencySymbol;
  final int totalCents;
  final String createdAt;
  final List<PendingSaleLine> lines;
  final int attempts;
  final String? lastError;
  final PendingSaleStatus status;

  const PendingSale({
    required this.localId,
    required this.payload,
    required this.receiptNumber,
    required this.staffId,
    this.staffName = '',
    this.locationName = '',
    this.customerName,
    this.currencySymbol = 'GHS',
    required this.totalCents,
    required this.createdAt,
    this.lines = const [],
    this.attempts = 0,
    this.lastError,
    this.status = PendingSaleStatus.pending,
  });

  SaleInput toInput() => SaleInput.fromJson(payload);

  bool get isToday {
    final date = DateTime.tryParse(payload['date_and_time'] ?? '');
    if (date == null) return false;
    final now = DateTime.now();
    final local = date.toLocal();
    return local.year == now.year &&
        local.month == now.month &&
        local.day == now.day;
  }

  Sale toSale() {
    final input = toInput();
    final nameByProduct = {
      for (final line in lines) line.productId: line.productName,
    };
    return Sale(
      id: localId,
      dateAndTime: input.dateAndTime,
      saleItems: input.saleItems
          .map(
            (item) => SaleItem(
              id: '${localId}_${item.productId}',
              productId: item.productId,
              customerId: item.customerId,
              dateOfSale: item.dateOfSale,
              quantity: item.quantity,
              discount: item.discount,
              totalCents: item.totalCents,
              totalResolved: item.totalResolved,
              note: item.note,
              pricePerItem: item.unitPriceCents,
              productName: nameByProduct[item.productId],
              saleId: localId,
            ),
          )
          .toList(),
      totalCents: totalCents,
      discount: input.discount,
      totalResolved: input.totalResolved,
      salesChannel: input.salesChannel,
      staffResponsible: input.staffResponsible,
      companyBranch: input.companyBranch,
      carNumber: input.carNumber,
      receiptNumber: receiptNumber,
      customerId: input.customerId,
      customerName: customerName,
      staffName: staffName,
      locationName: locationName,
      status: status == PendingSaleStatus.failed
          ? 'failed_sync'
          : 'pending_sync',
      payments: input.payments
          .map(
            (payment) => Payment(
              id: '${localId}_${payment.method}',
              method: payment.method,
              methodName: payment.method == 'cash' ? 'Cash' : payment.method,
              amountCents: payment.amountCents,
            ),
          )
          .toList(),
    );
  }

  PendingSale copyWith({
    int? attempts,
    String? lastError,
    bool clearLastError = false,
    PendingSaleStatus? status,
  }) {
    return PendingSale(
      localId: localId,
      payload: payload,
      receiptNumber: receiptNumber,
      staffId: staffId,
      staffName: staffName,
      locationName: locationName,
      customerName: customerName,
      currencySymbol: currencySymbol,
      totalCents: totalCents,
      createdAt: createdAt,
      lines: lines,
      attempts: attempts ?? this.attempts,
      lastError: clearLastError ? null : (lastError ?? this.lastError),
      status: status ?? this.status,
    );
  }

  factory PendingSale.fromJson(Map<String, dynamic> json) {
    return PendingSale(
      localId: json['local_id'] ?? '',
      payload: Map<String, dynamic>.from(json['payload'] ?? const {}),
      receiptNumber: json['receipt_number'] ?? '',
      staffId: json['staff_id'] ?? '',
      staffName: json['staff_name'] ?? '',
      locationName: json['location_name'] ?? '',
      customerName: json['customer_name'],
      currencySymbol: json['currency_symbol'] ?? 'GHS',
      totalCents: json['total_cents'] ?? 0,
      createdAt: json['created_at'] ?? '',
      lines:
          (json['lines'] as List?)
              ?.map((e) => PendingSaleLine.fromJson(e as Map<String, dynamic>))
              .toList() ??
          const [],
      attempts: json['attempts'] ?? 0,
      lastError: json['last_error'],
      status: PendingSaleStatus.fromJson(json['status']),
    );
  }

  Map<String, dynamic> toJson() => {
    'local_id': localId,
    'payload': payload,
    'receipt_number': receiptNumber,
    'staff_id': staffId,
    'staff_name': staffName,
    'location_name': locationName,
    'customer_name': customerName,
    'currency_symbol': currencySymbol,
    'total_cents': totalCents,
    'created_at': createdAt,
    'lines': lines.map((line) => line.toJson()).toList(),
    'attempts': attempts,
    'last_error': lastError,
    'status': status.label,
  };
}

/// Generates receipt numbers that double as idempotency keys on the server.
class LocalIdGenerator {
  final Random _random;

  LocalIdGenerator({Random? random}) : _random = random ?? Random.secure();

  String newReceiptNumber() => 'REC-${_uuidV4()}';

  String _uuidV4() {
    final bytes = List<int>.generate(16, (_) => _random.nextInt(256));
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    final hex = bytes
        .map((byte) => byte.toRadixString(16).padLeft(2, '0'))
        .join();
    return '${hex.substring(0, 8)}-${hex.substring(8, 12)}-'
        '${hex.substring(12, 16)}-${hex.substring(16, 20)}-'
        '${hex.substring(20)}';
  }
}

/// Local persistence for the offline catalogue snapshots and the sales outbox.
abstract class OfflineStore {
  Future<void> saveProducts(List<Product> products);
  Future<List<Product>> loadProducts();

  Future<void> saveCustomers(List<Customer> customers);
  Future<List<Customer>> loadCustomers();

  Future<void> saveCurrentStaff(Staff staff);
  Future<Staff?> loadCurrentStaff();

  Future<void> saveLocations(List<Location> locations);
  Future<List<Location>> loadLocations();
  Future<void> saveStockLevels(String locationId, List<StockLevel> levels);

  /// Null means no snapshot has ever been saved for this location.
  Future<List<StockLevel>?> loadStockLevels(String locationId);

  Future<void> enqueueSale(PendingSale sale);
  Future<List<PendingSale>> loadPendingSales();
  Future<void> updatePendingSale(PendingSale sale);
  Future<void> removePendingSale(String localId);
}

class SharedPreferencesOfflineStore implements OfflineStore {
  static const _productsKey = 'offline.products';
  static const _customersKey = 'offline.customers';
  static const _staffKey = 'offline.staff';
  static const _locationsKey = 'offline.locations';
  static const _stockPrefix = 'offline.stock.';
  static const _outboxKey = 'offline.pending_sales';
  static const _schemaKey = 'offline.schema_version';
  static const int schemaVersion = 2;

  /// Serialises read-modify-write cycles on the outbox across all instances so
  /// a submit cannot interleave with a sync and drop an entry.
  static Future<void> _outboxGate = Future<void>.value();

  Future<T> _withOutboxLock<T>(Future<T> Function() action) async {
    final previous = _outboxGate;
    final gate = Completer<void>();
    _outboxGate = gate.future;
    await previous;
    try {
      return await action();
    } finally {
      gate.complete();
    }
  }

  Future<SharedPreferences> get _prefs async {
    return SharedPreferences.getInstance();
  }

  @override
  Future<void> saveProducts(List<Product> products) async {
    final prefs = await _prefs;
    await prefs.setString(
      _productsKey,
      jsonEncode(products.map((product) => product.toJson()).toList()),
    );
    await prefs.setInt(_schemaKey, schemaVersion);
  }

  @override
  Future<List<Product>> loadProducts() async {
    final prefs = await _prefs;
    final raw = prefs.getString(_productsKey);
    if (raw == null || raw.isEmpty) return const [];
    try {
      final decoded = jsonDecode(raw);
      if (decoded is! List) return const [];
      return decoded
          .whereType<Map>()
          .map((entry) => Product.fromJson(Map<String, dynamic>.from(entry)))
          .toList();
    } catch (_) {
      return const [];
    }
  }

  @override
  Future<void> saveCustomers(List<Customer> customers) async {
    final prefs = await _prefs;
    await prefs.setString(
      _customersKey,
      jsonEncode(customers.map((customer) => customer.toJson()).toList()),
    );
    await prefs.setInt(_schemaKey, schemaVersion);
  }

  @override
  Future<List<Customer>> loadCustomers() async {
    final prefs = await _prefs;
    final raw = prefs.getString(_customersKey);
    if (raw == null || raw.isEmpty) return const [];
    try {
      final decoded = jsonDecode(raw);
      if (decoded is! List) return const [];
      return decoded
          .whereType<Map>()
          .map((entry) => Customer.fromJson(Map<String, dynamic>.from(entry)))
          .toList();
    } catch (_) {
      return const [];
    }
  }

  @override
  Future<void> saveCurrentStaff(Staff staff) async {
    final prefs = await _prefs;
    await prefs.setString(_staffKey, jsonEncode(staff.toJson()));
    await prefs.setInt(_schemaKey, schemaVersion);
  }

  @override
  Future<Staff?> loadCurrentStaff() async {
    final prefs = await _prefs;
    final raw = prefs.getString(_staffKey);
    if (raw == null || raw.isEmpty) return null;
    try {
      final decoded = jsonDecode(raw);
      if (decoded is! Map) return null;
      return Staff.fromJson(Map<String, dynamic>.from(decoded));
    } catch (_) {
      return null;
    }
  }

  Future<List<PendingSale>> _readOutbox(SharedPreferences prefs) async {
    final raw = prefs.getString(_outboxKey);
    if (raw == null || raw.isEmpty) return <PendingSale>[];
    try {
      final decoded = jsonDecode(raw);
      if (decoded is! List) return <PendingSale>[];
      final sales = <PendingSale>[];
      for (final entry in decoded) {
        if (entry is! Map) continue;
        try {
          sales.add(PendingSale.fromJson(Map<String, dynamic>.from(entry)));
        } catch (_) {
          // Skip a malformed entry rather than losing the whole queue.
        }
      }
      return sales;
    } catch (_) {
      return <PendingSale>[];
    }
  }

  Future<void> _writeOutbox(
    SharedPreferences prefs,
    List<PendingSale> sales,
  ) async {
    await prefs.setString(
      _outboxKey,
      jsonEncode(sales.map((sale) => sale.toJson()).toList()),
    );
    await prefs.setInt(_schemaKey, schemaVersion);
  }

  @override
  Future<void> saveLocations(List<Location> locations) async {
    final prefs = await _prefs;
    await prefs.setString(
      _locationsKey,
      jsonEncode(locations.map((location) => location.toJson()).toList()),
    );
    await prefs.setInt(_schemaKey, schemaVersion);
  }

  @override
  Future<List<Location>> loadLocations() async {
    final prefs = await _prefs;
    final raw = prefs.getString(_locationsKey);
    if (raw == null || raw.isEmpty) return const [];
    try {
      final decoded = jsonDecode(raw);
      if (decoded is! List) return const [];
      return decoded
          .whereType<Map>()
          .map((entry) => Location.fromJson(Map<String, dynamic>.from(entry)))
          .toList();
    } catch (_) {
      return const [];
    }
  }

  @override
  Future<void> saveStockLevels(
    String locationId,
    List<StockLevel> levels,
  ) async {
    final prefs = await _prefs;
    await prefs.setString(
      '$_stockPrefix$locationId',
      jsonEncode(levels.map((level) => level.toJson()).toList()),
    );
    await prefs.setInt(_schemaKey, schemaVersion);
  }

  @override
  Future<List<StockLevel>?> loadStockLevels(String locationId) async {
    final prefs = await _prefs;
    final raw = prefs.getString('$_stockPrefix$locationId');
    if (raw == null) return null;
    try {
      final decoded = jsonDecode(raw);
      if (decoded is! List) return null;
      return decoded
          .whereType<Map>()
          .map((entry) => StockLevel.fromJson(Map<String, dynamic>.from(entry)))
          .toList();
    } catch (_) {
      return null;
    }
  }

  @override
  Future<void> enqueueSale(PendingSale sale) {
    return _withOutboxLock(() async {
      final prefs = await _prefs;
      final sales = await _readOutbox(prefs);
      if (sales.any((entry) => entry.localId == sale.localId)) return;
      sales.add(sale);
      await _writeOutbox(prefs, sales);
    });
  }

  @override
  Future<List<PendingSale>> loadPendingSales() {
    return _withOutboxLock(() async {
      final prefs = await _prefs;
      return _readOutbox(prefs);
    });
  }

  @override
  Future<void> updatePendingSale(PendingSale sale) {
    return _withOutboxLock(() async {
      final prefs = await _prefs;
      final sales = await _readOutbox(prefs);
      final index = sales.indexWhere((entry) => entry.localId == sale.localId);
      if (index == -1) return;
      sales[index] = sale;
      await _writeOutbox(prefs, sales);
    });
  }

  @override
  Future<void> removePendingSale(String localId) {
    return _withOutboxLock(() async {
      final prefs = await _prefs;
      final sales = await _readOutbox(prefs);
      final before = sales.length;
      sales.removeWhere((entry) => entry.localId == localId);
      if (sales.length == before) return;
      await _writeOutbox(prefs, sales);
    });
  }
}

/// Non-persistent store used by unit tests.
class InMemoryOfflineStore implements OfflineStore {
  List<Product> products = [];
  List<Customer> customers = [];
  Staff? staff;
  List<Location> locations = [];
  Map<String, List<StockLevel>> stockLevelsByLocation = {};
  List<PendingSale> pendingSales = [];

  @override
  Future<void> saveProducts(List<Product> products) async {
    this.products = List.of(products);
  }

  @override
  Future<List<Product>> loadProducts() async => List.of(products);

  @override
  Future<void> saveCustomers(List<Customer> customers) async {
    this.customers = List.of(customers);
  }

  @override
  Future<List<Customer>> loadCustomers() async => List.of(customers);

  @override
  Future<void> saveCurrentStaff(Staff staff) async {
    this.staff = staff;
  }

  @override
  Future<Staff?> loadCurrentStaff() async => staff;

  @override
  Future<void> saveLocations(List<Location> locations) async {
    this.locations = List.of(locations);
  }

  @override
  Future<List<Location>> loadLocations() async => List.of(locations);

  @override
  Future<void> saveStockLevels(
    String locationId,
    List<StockLevel> levels,
  ) async {
    stockLevelsByLocation[locationId] = List.of(levels);
  }

  @override
  Future<List<StockLevel>?> loadStockLevels(String locationId) async {
    final levels = stockLevelsByLocation[locationId];
    return levels == null ? null : List.of(levels);
  }

  @override
  Future<void> enqueueSale(PendingSale sale) async {
    if (pendingSales.any((entry) => entry.localId == sale.localId)) return;
    pendingSales.add(sale);
  }

  @override
  Future<List<PendingSale>> loadPendingSales() async => List.of(pendingSales);

  @override
  Future<void> updatePendingSale(PendingSale sale) async {
    final index = pendingSales.indexWhere(
      (entry) => entry.localId == sale.localId,
    );
    if (index == -1) return;
    pendingSales[index] = sale;
  }

  @override
  Future<void> removePendingSale(String localId) async {
    pendingSales.removeWhere((entry) => entry.localId == localId);
  }
}
