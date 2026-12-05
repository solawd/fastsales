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

class SaleTaxLine {
  final String componentName;
  final int amountCents;

  SaleTaxLine({required this.componentName, required this.amountCents});

  factory SaleTaxLine.fromJson(Map<String, dynamic> json) {
    return SaleTaxLine(
      componentName: json['component_name'] ?? '',
      amountCents: json['amount_cents'] ?? 0,
    );
  }
}

class Payment {
  final String id;
  final String method;
  final String methodName;
  final int amountCents;

  Payment({
    required this.id,
    required this.method,
    required this.methodName,
    required this.amountCents,
  });

  factory Payment.fromJson(Map<String, dynamic> json) {
    return Payment(
      id: json['id'] ?? '',
      method: json['method'] ?? '',
      methodName: json['method_name'] ?? json['method'] ?? '',
      amountCents: json['amount_cents'] ?? 0,
    );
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
  final String? customerName;
  final String? staffName;
  final String? locationName;
  final String status;
  final String invoiceNumber;
  final List<Payment> payments;
  final List<SaleTaxLine> taxes;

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
    this.customerName,
    this.staffName,
    this.locationName,
    this.status = 'posted',
    this.invoiceNumber = '',
    this.payments = const [],
    this.taxes = const [],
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
      customerName: json['customer_name'],
      staffName: json['staff_name'],
      locationName: json['location_name'],
      status: json['status'] ?? 'posted',
      invoiceNumber: json['invoice_number'] ?? '',
      payments:
          (json['payments'] as List?)
              ?.map((e) => Payment.fromJson(e))
              .toList() ??
          [],
      taxes:
          (json['taxes'] as List?)
              ?.map((e) => SaleTaxLine.fromJson(e))
              .toList() ??
          [],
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
      'customer_name': customerName,
      'staff_name': staffName,
      'location_name': locationName,
    };
  }
}

class PaymentInput {
  final String method;
  final int amountCents;

  PaymentInput({required this.method, required this.amountCents});

  factory PaymentInput.fromJson(Map<String, dynamic> json) {
    return PaymentInput(
      method: json['method'] ?? 'cash',
      amountCents: json['amount_cents'] ?? 0,
    );
  }

  Map<String, dynamic> toJson() => {
    'method': method,
    'amount_cents': amountCents,
  };
}

class SaleInput {
  final String dateAndTime;
  final List<SaleItemInput> saleItems;

  /// Store the sale was made at. When absent the server uses the staff
  /// member's assigned/default location.
  final String? locationId;
  final int totalCents;
  final int discount;
  final int totalResolved;
  final SalesChannel salesChannel;
  final String staffResponsible; // UUID
  final String companyBranch;
  final String carNumber;
  final String receiptNumber;
  final String? customerId; // UUID
  final List<PaymentInput> payments;

  SaleInput({
    required this.dateAndTime,
    required this.saleItems,
    this.locationId,
    required this.totalCents,
    required this.discount,
    required this.totalResolved,
    required this.salesChannel,
    required this.staffResponsible,
    required this.companyBranch,
    required this.carNumber,
    required this.receiptNumber,
    this.customerId,
    this.payments = const [],
  });

  Map<String, dynamic> toJson() {
    final Map<String, dynamic> data = {
      'date_and_time': dateAndTime,
      'payments': payments.map((e) => e.toJson()).toList(),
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
    if (locationId != null) {
      data['location_id'] = locationId;
    }
    return data;
  }

  factory SaleInput.fromJson(Map<String, dynamic> json) {
    return SaleInput(
      dateAndTime: json['date_and_time'] ?? '',
      locationId: json['location_id'],
      saleItems:
          (json['sale_items'] as List?)
              ?.map((e) => SaleItemInput.fromJson(e as Map<String, dynamic>))
              .toList() ??
          const [],
      totalCents: json['total_cents'] ?? 0,
      discount: json['discount'] ?? 0,
      totalResolved: json['total_resolved'] ?? 0,
      salesChannel: SalesChannel.fromJson(json['sales_channel'] ?? 'mobile'),
      staffResponsible: json['staff_responsible'] ?? '',
      companyBranch: json['company_branch'] ?? '',
      carNumber: json['car_number'] ?? '',
      receiptNumber: json['receipt_number'] ?? '',
      customerId: json['customer_id'],
      payments:
          (json['payments'] as List?)
              ?.map((e) => PaymentInput.fromJson(e as Map<String, dynamic>))
              .toList() ??
          const [],
    );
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

  /// Captured unit price. The server charges this when present so a price change
  /// after an offline sale was recorded cannot alter what the customer paid.
  final int? unitPriceCents;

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
    this.unitPriceCents,
  });

  factory SaleItemInput.fromJson(Map<String, dynamic> json) {
    return SaleItemInput(
      productId: json['product_id'] ?? '',
      customerId: json['customer_id'],
      dateOfSale: json['date_of_sale'] ?? '',
      quantity: json['quantity'] ?? 0,
      discount: json['discount'] ?? 0,
      totalCents: json['total_cents'] ?? 0,
      totalResolved: json['total_resolved'] ?? 0,
      note: json['note'],
      saleId: json['sale_id'],
      unitPriceCents: json['unit_price_cents'],
    );
  }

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
    if (unitPriceCents != null) {
      data['unit_price_cents'] = unitPriceCents;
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
