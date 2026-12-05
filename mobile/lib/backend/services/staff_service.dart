import '../../auth_service.dart';
import '../../offline/offline_store.dart';
import '../models/sale.dart';
import '../models/staff.dart';
import 'api_service.dart';

class StaffService extends ApiService {
  final OfflineStore _store;
  final AuthService _authService;

  StaffService({OfflineStore? store, AuthService? authService})
    : _store = store ?? SharedPreferencesOfflineStore(),
      _authService = authService ?? AuthService();

  Future<List<Staff>> getStaffList() async {
    final response = await get('/api/staff');
    return (response as List).map((e) => Staff.fromJson(e)).toList();
  }

  Future<Staff> createStaff(StaffInput input) async {
    final response = await post('/api/staff', body: input.toJson());
    return Staff.fromJson(response);
  }

  Future<Staff> getStaff(String id) async {
    final response = await get('/api/staff/$id');
    return Staff.fromJson(response);
  }

  Future<Staff> updateStaff(String id, StaffInput input) async {
    final response = await put('/api/staff/$id', body: input.toJson());
    return Staff.fromJson(response);
  }

  Future<void> deleteStaff(String id) async {
    await delete('/api/staff/$id');
  }

  Future<List<Sale>> getStaffTransactions(
    String id, {
    String? startDate,
    String? endDate,
    String? locationId,
  }) async {
    final queryParams = {
      if (startDate != null) 'start_date': startDate,
      if (endDate != null) 'end_date': endDate,
      if (locationId != null) 'location_id': locationId,
    };
    final response = await get(
      '/api/staff/$id/transactions',
      queryParams: queryParams,
    );
    return (response as List).map((e) => Sale.fromJson(e)).toList();
  }

  /// Fetches the signed-in staff profile, falling back to the cached copy
  /// (only when it belongs to the current token) while offline.
  Future<Staff?> getCurrentStaff() async {
    try {
      final response = await get('/api/auth/profile');
      if (response is Map<String, dynamic>) {
        final staff = Staff.fromJson(response);
        await _store.saveCurrentStaff(staff);
        return staff;
      }
      return null;
    } on NetworkException {
      final staffId = await _authService.getStaffId();
      if (staffId == null) return null;
      final cached = await _store.loadCurrentStaff();
      if (cached != null && cached.id == staffId) return cached;
      return null;
    }
  }

  /// Refreshes the cached profile for offline use.
  Future<void> refreshCache() async {
    final response = await get('/api/auth/profile', handleAuthRedirect: false);
    if (response is Map<String, dynamic>) {
      await _store.saveCurrentStaff(Staff.fromJson(response));
    }
  }
}
