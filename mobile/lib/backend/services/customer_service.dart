import '../models/customer.dart';
import 'api_service.dart';

class CustomerService extends ApiService {
  Future<List<Customer>> getCustomers({int? page, String? search}) async {
    final queryParams = {
      if (page != null) 'page': page.toString(),
      if (search != null) 'search': search,
    };
    final response = await get('/api/customers', queryParams: queryParams);
    return (response as List).map((e) => Customer.fromJson(e)).toList();
  }

  Future<Customer> createCustomer(CustomerInput input) async {
    final response = await post('/api/customers', body: input.toJson());
    return Customer.fromJson(response);
  }

  Future<Customer> getCustomer(String id) async {
    final response = await get('/api/customers/$id');
    return Customer.fromJson(response);
  }

  Future<Customer> updateCustomer(String id, CustomerInput input) async {
    final response = await put('/api/customers/$id', body: input.toJson());
    return Customer.fromJson(response);
  }

  Future<void> deleteCustomer(String id) async {
    await delete('/api/customers/$id');
  }
}
