import '../../offline/offline_store.dart';
import '../models/product.dart';
import 'api_service.dart';

class ProductService extends ApiService {
  final OfflineStore _store;

  ProductService({OfflineStore? store})
    : _store = store ?? SharedPreferencesOfflineStore();

  Future<List<Product>> getProducts({
    int? page,
    int? limit,
    String? search,
  }) async {
    final queryParams = {
      if (page != null) 'page': page.toString(),
      if (limit != null) 'limit': limit.toString(),
      if (search != null && search.isNotEmpty) 'search': search,
    };

    try {
      final response = await get('/api/products', queryParams: queryParams);
      final products = (response as List)
          .map((e) => Product.fromJson(e))
          .toList();
      if (page == null && (search == null || search.isEmpty)) {
        await _store.saveProducts(products);
      } else {
        await _mergeIntoCache(products);
      }
      return products;
    } on NetworkException {
      final cached = await _store.loadProducts();
      final results = search != null && search.isNotEmpty
          ? _searchCached(cached, search)
          : cached;
      if (page != null && limit != null && limit > 0) {
        final start = (page - 1) * limit;
        if (start >= results.length) return const [];
        return results.skip(start).take(limit).toList();
      }
      return results;
    }
  }

  /// Fetches the whole catalogue and replaces the offline snapshot.
  Future<void> refreshCatalog() async {
    final response = await get('/api/products', handleAuthRedirect: false);
    final products = (response as List)
        .map((e) => Product.fromJson(e))
        .toList();
    await _store.saveProducts(products);
  }

  Future<Product> createProduct(ProductInput input) async {
    final response = await post('/api/products', body: input.toJson());
    return Product.fromJson(response);
  }

  Future<Product> getProduct(String id) async {
    final response = await get('/api/products/$id');
    return Product.fromJson(response);
  }

  Future<Product> updateProduct(String id, ProductInput input) async {
    final response = await put('/api/products/$id', body: input.toJson());
    return Product.fromJson(response);
  }

  Future<void> deleteProduct(String id) async {
    await delete('/api/products/$id');
  }

  Future<void> _mergeIntoCache(List<Product> products) async {
    final cached = await _store.loadProducts();
    final byId = {for (final product in cached) product.id: product};
    for (final product in products) {
      byId[product.id] = product;
    }
    await _store.saveProducts(byId.values.toList());
  }

  List<Product> _searchCached(List<Product> products, String query) {
    final term = query.toLowerCase();
    return products.where((product) {
      return product.name.toLowerCase().contains(term) ||
          product.description.toLowerCase().contains(term) ||
          product.details.any(
            (detail) =>
                detail.detailName.toLowerCase().contains(term) ||
                detail.detailValue.toLowerCase().contains(term),
          );
    }).toList();
  }
}
