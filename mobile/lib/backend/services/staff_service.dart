import '../models/sale.dart';
import '../models/staff.dart';
import 'api_service.dart';

class StaffService extends ApiService {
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
  }) async {
    final queryParams = {
      if (startDate != null) 'start_date': startDate,
      if (endDate != null) 'end_date': endDate,
    };
    final response = await get(
      '/api/staff/$id/transactions',
      queryParams: queryParams,
    );
    return (response as List).map((e) => Sale.fromJson(e)).toList();
  }

  Future<Staff?> getCurrentStaff() async {
    try {
      final response = await get('/api/auth/profile');
      if (response is Map<String, dynamic>) {
        return Staff.fromJson(response);
      }
      return null;
    } catch (e) {
      return null;
    }
  }
}
