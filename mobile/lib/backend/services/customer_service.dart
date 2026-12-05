import '../../offline/offline_store.dart';
import '../models/customer.dart';
import 'api_service.dart';

class CustomerService extends ApiService {
  final OfflineStore _store;

  CustomerService({OfflineStore? store})
    : _store = store ?? SharedPreferencesOfflineStore();

  Future<List<Customer>> getCustomers({int? page, String? search}) async {
    final queryParams = {
      if (page != null) 'page': page.toString(),
      if (search != null) 'search': search,
    };

    try {
      final response = await get('/api/customers', queryParams: queryParams);
      final customers = (response as List)
          .map((e) => Customer.fromJson(e))
          .toList();
      if (page == null && (search == null || search.isEmpty)) {
        await _store.saveCustomers(customers);
      } else {
        await _mergeIntoCache(customers);
      }
      return customers;
    } on NetworkException {
      final cached = await _store.loadCustomers();
      if (search != null && search.isNotEmpty) {
        return _searchCached(cached, search);
      }
      return cached;
    }
  }

  /// Fetches the whole customer list and replaces the offline snapshot.
  Future<void> refreshCache() async {
    final response = await get('/api/customers', handleAuthRedirect: false);
    final customers = (response as List)
        .map((e) => Customer.fromJson(e))
        .toList();
    await _store.saveCustomers(customers);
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

  Future<void> _mergeIntoCache(List<Customer> customers) async {
    final cached = await _store.loadCustomers();
    final byId = {for (final customer in cached) customer.id: customer};
    for (final customer in customers) {
      byId[customer.id] = customer;
    }
    await _store.saveCustomers(byId.values.toList());
  }

  List<Customer> _searchCached(List<Customer> customers, String query) {
    final term = query.toLowerCase();
    return customers.where((customer) {
      return customer.firstName.toLowerCase().contains(term) ||
          customer.lastName.toLowerCase().contains(term) ||
          (customer.middleName ?? '').toLowerCase().contains(term) ||
          customer.details.any(
            (detail) => detail.detailValue.toLowerCase().contains(term),
          );
    }).toList();
  }
}
