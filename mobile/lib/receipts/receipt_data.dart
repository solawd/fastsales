import '../backend/models/business_settings.dart';
import '../backend/models/sale.dart';

/// One printable item line.
class ReceiptLine {
  final String name;
  final int quantity;
  final int unitPriceCents;
  final int totalCents;

  const ReceiptLine({
    required this.name,
    required this.quantity,
    required this.unitPriceCents,
    required this.totalCents,
  });
}

/// One tax component printed under the subtotal.
class ReceiptTax {
  final String name;
  final int amountCents;

  const ReceiptTax({required this.name, required this.amountCents});
}

/// One tender applied to the sale.
class ReceiptPayment {
  final String label;
  final int amountCents;

  const ReceiptPayment({required this.label, required this.amountCents});
}

/// Everything a receipt needs, independent of where the sale came from.
class ReceiptData {
  final String businessName;
  final String address;
  final String phone;
  final String tin;
  final String vatNumber;
  final String farewellMessage;

  final String receiptNumber;
  final String invoiceNumber;
  final DateTime dateTime;
  final String storeName;
  final String cashierName;
  final String customerName;

  final List<ReceiptLine> lines;
  final List<ReceiptTax> taxes;
  final List<ReceiptPayment> payments;

  final int subtotalCents;
  final int discountCents;
  final int totalCents;

  final String currencySymbol;

  /// Printed from the sales history instead of at checkout.
  final bool isCopy;

  /// Still waiting in the on-device outbox.
  final bool isPendingSync;

  const ReceiptData({
    required this.businessName,
    required this.receiptNumber,
    required this.dateTime,
    required this.lines,
    required this.subtotalCents,
    required this.totalCents,
    required this.currencySymbol,
    this.address = '',
    this.phone = '',
    this.tin = '',
    this.vatNumber = '',
    this.farewellMessage = '',
    this.invoiceNumber = '',
    this.storeName = '',
    this.cashierName = '',
    this.customerName = '',
    this.taxes = const [],
    this.payments = const [],
    this.discountCents = 0,
    this.isCopy = false,
    this.isPendingSync = false,
  });

  /// Builds receipt data from an API sale or from a queued sale rebuilt by
  /// `PendingSale.toSale()`.
  factory ReceiptData.fromSale(
    Sale sale, {
    required BusinessSettings settings,
    required String currencySymbol,
    String storeName = '',
    bool isCopy = false,
  }) {
    final items = sale.saleItems;
    final subtotal = items.fold<int>(0, (sum, item) => sum + item.totalCents);
    final pending =
        sale.status == 'pending_sync' || sale.status == 'failed_sync';
    return ReceiptData(
      businessName: settings.businessName,
      address: settings.address,
      phone: settings.phone,
      tin: settings.tin,
      vatNumber: settings.vatNumber,
      farewellMessage: settings.receiptFarewellMessage,
      receiptNumber: sale.receiptNumber,
      invoiceNumber: sale.invoiceNumber,
      dateTime:
          DateTime.tryParse(sale.dateAndTime)?.toLocal() ?? DateTime.now(),
      storeName: storeName.isNotEmpty ? storeName : (sale.locationName ?? ''),
      cashierName: sale.staffName ?? '',
      customerName: sale.customerName ?? '',
      lines: items
          .map(
            (item) => ReceiptLine(
              name: item.productName?.trim().isNotEmpty == true
                  ? item.productName!.trim()
                  : 'Item ${item.productId.split('-').first}',
              quantity: item.quantity,
              unitPriceCents:
                  item.pricePerItem ??
                  (item.quantity > 0 ? item.totalCents ~/ item.quantity : 0),
              totalCents: item.totalCents,
            ),
          )
          .toList(),
      taxes: sale.taxes
          .map(
            (tax) => ReceiptTax(
              name: tax.componentName,
              amountCents: tax.amountCents,
            ),
          )
          .toList(),
      payments: sale.payments
          .map(
            (payment) => ReceiptPayment(
              label: payment.methodName.isEmpty
                  ? payment.method
                  : payment.methodName,
              amountCents: payment.amountCents,
            ),
          )
          .toList(),
      subtotalCents: subtotal,
      discountCents: sale.discount,
      totalCents: sale.totalCents,
      currencySymbol: currencySymbol,
      isCopy: isCopy,
      isPendingSync: pending,
    );
  }

  String formatCents(int cents) =>
      '$currencySymbol ${(cents / 100).toStringAsFixed(2)}';
}
