import '../../offline/offline_store.dart';
import '../models/location.dart';
import 'api_service.dart';

class LocationService extends ApiService {
  final OfflineStore _store;

  LocationService({OfflineStore? store})
    : _store = store ?? SharedPreferencesOfflineStore();

  /// Active stores the user can sell from, falling back to the cached list.
  Future<List<Location>> getAvailableLocations() async {
    try {
      final response = await get('/api/locations/available');
      final locations = (response as List)
          .map((e) => Location.fromJson(e))
          .toList();
      await _store.saveLocations(locations);
      return locations;
    } on NetworkException {
      return _store.loadLocations();
    }
  }

  /// Background refresh used after login/connectivity changes.
  Future<void> refreshCache() async {
    final response = await get(
      '/api/locations/available',
      handleAuthRedirect: false,
    );
    final locations = (response as List)
        .map((e) => Location.fromJson(e))
        .toList();
    await _store.saveLocations(locations);
  }
}
