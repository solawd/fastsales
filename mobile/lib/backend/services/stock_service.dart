import '../../offline/offline_store.dart';
import '../models/stock_level.dart';
import 'api_service.dart';

class StockService extends ApiService {
  final OfflineStore _store;

  StockService({OfflineStore? store})
    : _store = store ?? SharedPreferencesOfflineStore();

  /// Stock levels for the chosen location. Returns null when no snapshot is
  /// available (offline and never cached), so callers can distinguish that
  /// from a genuinely empty location.
  Future<List<StockLevel>?> getMyStock(String locationId) async {
    try {
      final response = await get(
        '/api/stock/me',
        queryParams: {'location_id': locationId},
      );
      final levels = (response as List)
          .map((e) => StockLevel.fromJson(e))
          .toList();
      await _store.saveStockLevels(locationId, levels);
      return levels;
    } on NetworkException {
      return _store.loadStockLevels(locationId);
    }
  }
}
