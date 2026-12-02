enum SalesChannel {
  mobile,
  web;

  String toJson() {
    switch (this) {
      case SalesChannel.mobile:
        return 'mobile';
      case SalesChannel.web:
        return 'web';
    }
  }

  static SalesChannel fromJson(String json) {
    switch (json) {
      case 'mobile':
        return SalesChannel.mobile;
      case 'web':
        return SalesChannel.web;
      default:
        throw Exception('Unknown SalesChannel: $json');
    }
  }
}

class Sale {
  final String id;
  final String dateAndTime;
  final List<SaleItem> saleItems;
  final int totalCents;
  final int discount;
  final int totalResolved;
  final SalesChannel salesChannel;
  final String staffResponsible; // UUID
  final String companyBranch;
  final String carNumber;
  final String receiptNumber;
  final String? customerId; // UUID

  Sale({
    required this.id,
    required this.dateAndTime,
    required this.saleItems,
    required this.totalCents,
    required this.discount,
    required this.totalResolved,
    required this.salesChannel,
    required this.staffResponsible,
    required this.companyBranch,
    required this.carNumber,
    required this.receiptNumber,
    this.customerId,
  });

  factory Sale.fromJson(Map<String, dynamic> json) {
    return Sale(
      id: json['id'] ?? '',
      dateAndTime: json['date_and_time'] ?? '',
      saleItems:
          (json['sale_items'] as List?)
              ?.map((e) => SaleItem.fromJson(e))
              .toList() ??
          [],
      totalCents: json['total_cents'] ?? 0,
      discount: json['discount'] ?? 0,
      totalResolved: json['total_resolved'] ?? 0,
      salesChannel: SalesChannel.fromJson(json['sales_channel']),
      staffResponsible: json['staff_responsible'] ?? '',
      companyBranch: json['company_branch'] ?? '',
      carNumber: json['car_number'] ?? '',
      receiptNumber: json['receipt_number'] ?? '',
      customerId: json['customer_id'],
    );
  }

  Map<String, dynamic> toJson() {
    return {
      'id': id,
      'date_and_time': dateAndTime,
      'sale_items': saleItems.map((e) => e.toJson()).toList(),
      'total_cents': totalCents,
      'discount': discount,
      'total_resolved': totalResolved,
      'sales_channel': salesChannel.toJson(),
      'staff_responsible': staffResponsible,
      'company_branch': companyBranch,
      'car_number': carNumber,
      'receipt_number': receiptNumber,
      'customer_id': customerId,
    };
  }
}

class SaleInput {
  final String dateAndTime;
  final List<SaleItemInput> saleItems;
  final int totalCents;
  final int discount;
  final int totalResolved;
  final SalesChannel salesChannel;
  final String staffResponsible; // UUID
  final String companyBranch;
  final String carNumber;
  final String receiptNumber;
  final String? customerId; // UUID

  SaleInput({
    required this.dateAndTime,
    required this.saleItems,
    required this.totalCents,
    required this.discount,
    required this.totalResolved,
    required this.salesChannel,
    required this.staffResponsible,
    required this.companyBranch,
    required this.carNumber,
    required this.receiptNumber,
    this.customerId,
  });

  Map<String, dynamic> toJson() {
    final Map<String, dynamic> data = {
      'date_and_time': dateAndTime,
      'sale_items': saleItems.map((e) => e.toJson()).toList(),
      'total_cents': totalCents,
      'discount': discount,
      'total_resolved': totalResolved,
      'sales_channel': salesChannel.toJson(),
      'staff_responsible': staffResponsible,
      'company_branch': companyBranch,
      'car_number': carNumber,
      'receipt_number': receiptNumber,
    };
    if (customerId != null) {
      data['customer_id'] = customerId;
    }
    return data;
  }
}

class SaleItem {
  final String id;
  final String productId;
  final String? customerId;
  final String dateOfSale;
  final int quantity;
  final int discount;
  final int totalCents;
  final int totalResolved;
  final String? note;
  final int? pricePerItem;
  final String? productName;
  final String? saleId;

  SaleItem({
    required this.id,
    required this.productId,
    this.customerId,
    required this.dateOfSale,
    required this.quantity,
    required this.discount,
    required this.totalCents,
    required this.totalResolved,
    this.note,
    this.pricePerItem,
    this.productName,
    this.saleId,
  });

  factory SaleItem.fromJson(Map<String, dynamic> json) {
    return SaleItem(
      id: json['id'] ?? '',
      productId: json['product_id'] ?? '',
      customerId: json['customer_id'],
      dateOfSale: json['date_of_sale'] ?? '',
      quantity: json['quantity'] ?? 0,
      discount: json['discount'] ?? 0,
      totalCents: json['total_cents'] ?? 0,
      totalResolved: json['total_resolved'] ?? 0,
      note: json['note'],
      pricePerItem: json['price_per_item'],
      productName: json['product_name'],
      saleId: json['sale_id'],
    );
  }

  Map<String, dynamic> toJson() {
    return {
      'id': id,
      'product_id': productId,
      'customer_id': customerId,
      'date_of_sale': dateOfSale,
      'quantity': quantity,
      'discount': discount,
      'total_cents': totalCents,
      'total_resolved': totalResolved,
      'note': note,
      'price_per_item': pricePerItem,
      'product_name': productName,
      'sale_id': saleId,
    };
  }
}

class SaleItemInput {
  final String productId;
  final String? customerId;
  final String dateOfSale;
  final int quantity;
  final int discount;
  final int totalCents;
  final int totalResolved;
  final String? note;
  final String? saleId;

  SaleItemInput({
    required this.productId,
    this.customerId,
    required this.dateOfSale,
    required this.quantity,
    required this.discount,
    required this.totalCents,
    required this.totalResolved,
    this.note,
    this.saleId,
  });

  Map<String, dynamic> toJson() {
    final Map<String, dynamic> data = {
      'product_id': productId,
      'date_of_sale': dateOfSale,
      'quantity': quantity,
      'discount': discount,
      'total_cents': totalCents,
      'total_resolved': totalResolved,
      'note': note,
      'sale_id': saleId,
    };
    if (customerId != null) {
      data['customer_id'] = customerId;
    }
    return data;
  }
}

class SalesItemsListResponse {
  final List<SaleItem> sales;
  final int totalSalesPeriodCents;

  SalesItemsListResponse({
    required this.sales,
    required this.totalSalesPeriodCents,
  });

  factory SalesItemsListResponse.fromJson(Map<String, dynamic> json) {
    return SalesItemsListResponse(
      sales: (json['sales'] as List).map((e) => SaleItem.fromJson(e)).toList(),
      totalSalesPeriodCents: json['total_sales_period_cents'],
    );
  }
}

class SalesStats {
  final int totalSalesCents;
  final int count;

  SalesStats({required this.totalSalesCents, required this.count});

  factory SalesStats.fromJson(Map<String, dynamic> json) {
    return SalesStats(
      totalSalesCents: json['total_sales_cents'],
      count: json['count'],
    );
  }
}

class DailySales {
  final String date;
  final int totalSalesCents;
  final int count;

  DailySales({
    required this.date,
    required this.totalSalesCents,
    required this.count,
  });

  factory DailySales.fromJson(Map<String, dynamic> json) {
    return DailySales(
      date: json['date'],
      totalSalesCents: json['total_sales_cents'],
      count: json['count'],
    );
  }
}

class StaffSalesSummary {
  final String staffId;
  final String staffName;
  final int totalSalesCents;
  final int transactionCount;

  StaffSalesSummary({
    required this.staffId,
    required this.staffName,
    required this.totalSalesCents,
    required this.transactionCount,
  });

  factory StaffSalesSummary.fromJson(Map<String, dynamic> json) {
    return StaffSalesSummary(
      staffId: json['staff_id'],
      staffName: json['staff_name'],
      totalSalesCents: json['total_sales_cents'],
      transactionCount: json['transaction_count'],
    );
  }
}
