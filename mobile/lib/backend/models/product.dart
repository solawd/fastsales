enum ProductType {
  physicalGood,
  service;

  String toJson() {
    switch (this) {
      case ProductType.physicalGood:
        return 'physical_good';
      case ProductType.service:
        return 'service';
    }
  }

  static ProductType fromJson(String json) {
    switch (json) {
      case 'physical_good':
        return ProductType.physicalGood;
      case 'service':
        return ProductType.service;
      default:
        throw Exception('Unknown ProductType: $json');
    }
  }
}

class Product {
  final String id;
  final String name;
  final String description;
  final int priceCents;
  final int stock;
  final ProductType productType;
  final List<ProductDetails> details;

  Product({
    required this.id,
    required this.name,
    required this.description,
    required this.priceCents,
    required this.stock,
    required this.productType,
    required this.details,
  });

  factory Product.fromJson(Map<String, dynamic> json) {
    return Product(
      id: json['id'] ?? '',
      name: json['name'] ?? '',
      description: json['description'] ?? '',
      priceCents: json['price_cents'] ?? 0,
      stock: json['stock'] ?? 0,
      productType: ProductType.fromJson(
        json['product_type'] ?? 'physical_good',
      ),
      details:
          (json['details'] as List?)
              ?.map((e) => ProductDetails.fromJson(e))
              .toList() ??
          [],
    );
  }

  Map<String, dynamic> toJson() {
    return {
      'id': id,
      'name': name,
      'description': description,
      'price_cents': priceCents,
      'stock': stock,
      'product_type': productType.toJson(),
      'details': details.map((e) => e.toJson()).toList(),
    };
  }
}

class ProductInput {
  final String name;
  final String description;
  final int priceCents;
  final int stock;
  final ProductType productType;
  final List<ProductDetailsInput> details;

  ProductInput({
    required this.name,
    required this.description,
    required this.priceCents,
    required this.stock,
    required this.productType,
    required this.details,
  });

  Map<String, dynamic> toJson() {
    return {
      'name': name,
      'description': description,
      'price_cents': priceCents,
      'stock': stock,
      'product_type': productType.toJson(),
      'details': details.map((e) => e.toJson()).toList(),
    };
  }
}

class ProductDetails {
  final String productId;
  final String detailName;
  final String detailValue;

  ProductDetails({
    required this.productId,
    required this.detailName,
    required this.detailValue,
  });

  factory ProductDetails.fromJson(Map<String, dynamic> json) {
    return ProductDetails(
      productId: json['product_id'] ?? '',
      detailName: json['detail_name'] ?? '',
      detailValue: json['detail_value'] ?? '',
    );
  }

  Map<String, dynamic> toJson() {
    return {
      'product_id': productId,
      'detail_name': detailName,
      'detail_value': detailValue,
    };
  }
}

class ProductDetailsInput {
  final String detailName;
  final String detailValue;

  ProductDetailsInput({required this.detailName, required this.detailValue});

  Map<String, dynamic> toJson() {
    return {'detail_name': detailName, 'detail_value': detailValue};
  }
}

class ProductSalesSummary {
  final String productName;
  final int totalQuantity;
  final int totalAmountCents;

  ProductSalesSummary({
    required this.productName,
    required this.totalQuantity,
    required this.totalAmountCents,
  });

  factory ProductSalesSummary.fromJson(Map<String, dynamic> json) {
    return ProductSalesSummary(
      productName: json['product_name'],
      totalQuantity: json['total_quantity'],
      totalAmountCents: json['total_amount_cents'],
    );
  }
}

class TopProduct {
  final String productName;
  final int totalSalesCents;

  TopProduct({required this.productName, required this.totalSalesCents});

  factory TopProduct.fromJson(Map<String, dynamic> json) {
    return TopProduct(
      productName: json['product_name'],
      totalSalesCents: json['total_sales_cents'],
    );
  }
}
