import 'product.dart';

class StockLevel {
  final String locationId;
  final String locationName;
  final String productId;
  final String productName;
  final ProductType productType;
  final int quantity;
  final int totalStock;

  const StockLevel({
    required this.locationId,
    required this.locationName,
    required this.productId,
    required this.productName,
    required this.productType,
    required this.quantity,
    required this.totalStock,
  });

  factory StockLevel.fromJson(Map<String, dynamic> json) {
    return StockLevel(
      locationId: json['location_id'] ?? '',
      locationName: json['location_name'] ?? '',
      productId: json['product_id'] ?? '',
      productName: json['product_name'] ?? '',
      productType: ProductType.fromJson(
        json['product_type'] ?? 'physical_good',
      ),
      quantity: json['quantity'] ?? 0,
      totalStock: json['total_stock'] ?? 0,
    );
  }

  StockLevel copyWith({int? quantity, int? totalStock}) {
    return StockLevel(
      locationId: locationId,
      locationName: locationName,
      productId: productId,
      productName: productName,
      productType: productType,
      quantity: quantity ?? this.quantity,
      totalStock: totalStock ?? this.totalStock,
    );
  }

  Map<String, dynamic> toJson() => {
    'location_id': locationId,
    'location_name': locationName,
    'product_id': productId,
    'product_name': productName,
    'product_type': productType.toJson(),
    'quantity': quantity,
    'total_stock': totalStock,
  };
}
