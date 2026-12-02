import 'api_service.dart';

class ConfigService extends ApiService {
  Future<String?> getCurrency() async {
    try {
      final response = await get('/api/currency');
      if (response != null && response is Map<String, dynamic>) {
        return response['currency'] as String?;
      }
      return null;
    } catch (e) {
      print('Error fetching currency: $e');
      return null;
    }
  }
}
