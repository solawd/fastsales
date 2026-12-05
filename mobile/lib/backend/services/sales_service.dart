import '../models/sale.dart';
import '../models/product.dart';
import 'api_service.dart';

class SalesService extends ApiService {
  Future<SalesItemsListResponse> getSales({
    int? page,
    String? startDate,
    String? endDate,
  }) async {
    final queryParams = {
      if (page != null) 'page': page.toString(),
      if (startDate != null) 'start_date': startDate,
      if (endDate != null) 'end_date': endDate,
    };
    final response = await get('/api/sales', queryParams: queryParams);
    return SalesItemsListResponse.fromJson(response);
  }

  Future<SaleItem> createSale(SaleItemInput input) async {
    final response = await post('/api/sales', body: input.toJson());
    return SaleItem.fromJson(response);
  }

  Future<SaleItem> getSale(String id) async {
    final response = await get('/api/sales/$id');
    return SaleItem.fromJson(response);
  }

  Future<SaleItem> updateSale(String id, SaleItemInput input) async {
    final response = await put('/api/sales/$id', body: input.toJson());
    return SaleItem.fromJson(response);
  }

  Future<void> deleteSale(String id) async {
    await delete('/api/sales/$id');
  }

  Future<List<Sale>> getSalesTransactions({
    String? query,
    String? startDate,
    String? endDate,
    int? page,
    int? limit,
  }) async {
    final queryParams = {
      if (query != null && query.isNotEmpty) 'query': query,
      if (startDate != null) 'start_date': startDate,
      if (endDate != null) 'end_date': endDate,
      if (page != null) 'page': page.toString(),
      if (limit != null) 'limit': limit.toString(),
    };
    final response = await get(
      '/api/sales_transactions',
      queryParams: queryParams,
    );
    return (response as List).map((e) => Sale.fromJson(e)).toList();
  }

  Future<Sale> createSalesTransaction(
    SaleInput input, {
    bool handleAuthRedirect = true,
  }) async {
    final response = await post(
      '/api/sales_transactions',
      body: input.toJson(),
      handleAuthRedirect: handleAuthRedirect,
    );
    return Sale.fromJson(response);
  }

  Future<Sale> getSalesTransaction(String id) async {
    final response = await get('/api/sales_transactions/$id');
    return Sale.fromJson(response);
  }

  // Reports
  Future<List<ProductSalesSummary>> getSalesByProduct(
    String startDate,
    String endDate,
  ) async {
    final response = await get(
      '/api/sales/stats/by_product',
      queryParams: {'start_date': startDate, 'end_date': endDate},
    );
    return (response as List)
        .map((e) => ProductSalesSummary.fromJson(e))
        .toList();
  }

  Future<SalesStats> getTodaySales() async {
    final response = await get('/api/sales/stats/today');
    return SalesStats.fromJson(response);
  }

  Future<List<TopProduct>> getTopProducts({
    String? startDate,
    String? endDate,
  }) async {
    final queryParams = {
      if (startDate != null) 'start_date': startDate,
      if (endDate != null) 'end_date': endDate,
    };
    final response = await get(
      '/api/sales/stats/top_products',
      queryParams: queryParams,
    );
    return (response as List).map((e) => TopProduct.fromJson(e)).toList();
  }

  Future<List<DailySales>> getWeeklySalesStats() async {
    final response = await get('/api/sales/stats/week');
    return (response as List).map((e) => DailySales.fromJson(e)).toList();
  }

  Future<List<StaffSalesSummary>> getSalesSummaryByStaff({
    String? startDate,
    String? endDate,
    String? staffId,
    String? locationId,
  }) async {
    final queryParams = {
      if (startDate != null) 'start_date': startDate,
      if (endDate != null) 'end_date': endDate,
      if (staffId != null) 'staff_id': staffId,
      if (locationId != null) 'location_id': locationId,
    };
    final response = await get(
      '/api/sales/stats/by_staff',
      queryParams: queryParams,
    );
    return (response as List)
        .map((e) => StaffSalesSummary.fromJson(e))
        .toList();
  }
}
