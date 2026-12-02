import '../models/product.dart';
import 'api_service.dart';

class ProductService extends ApiService {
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
    final response = await get('/api/products', queryParams: queryParams);
    return (response as List).map((e) => Product.fromJson(e)).toList();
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
}
