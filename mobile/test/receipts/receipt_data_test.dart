import 'package:fast_sales/backend/models/business_settings.dart';
import 'package:fast_sales/backend/models/sale.dart';
import 'package:fast_sales/receipts/receipt_data.dart';
import 'package:flutter_test/flutter_test.dart';

Sale _sale({String status = 'posted', String invoice = 'INV-2026-000001'}) {
  return Sale(
    id: 'sale-1',
    dateAndTime: '2026-12-05T11:43:18.997Z',
    saleItems: [
      SaleItem(
        id: 'item-1',
        productId: 'aaaaaaaa-0001-4000-8000-000000000001',
        dateOfSale: '2026-12-05T11:43:18.997Z',
        quantity: 2,
        discount: 0,
        totalCents: 3600,
        totalResolved: 3600,
        pricePerItem: 1800,
        productName: 'Classic Coffee Mug',
      ),
      SaleItem(
        id: 'item-2',
        productId: 'aaaaaaaa-0003-4000-8000-000000000003',
        dateOfSale: '2026-12-05T11:43:18.997Z',
        quantity: 1,
        discount: 0,
        totalCents: 1200,
        totalResolved: 1200,
        pricePerItem: 1200,
        productName: 'Notebook',
      ),
    ],
    totalCents: 4800,
    discount: 0,
    totalResolved: 4800,
    salesChannel: SalesChannel.mobile,
    staffResponsible: 'staff-1',
    companyBranch: 'Headquarters',
    carNumber: 'N/A',
    receiptNumber: 'REC-1',
    status: status,
    invoiceNumber: invoice,
    customerName: 'Ama Mensah',
    staffName: 'Kofi Boateng',
    taxes: [
      SaleTaxLine(componentName: 'VAT', amountCents: 600),
      SaleTaxLine(componentName: 'NHIL', amountCents: 100),
    ],
    payments: [
      Payment(
        id: 'pay-1',
        method: 'cash',
        methodName: 'Cash',
        amountCents: 4800,
      ),
    ],
  );
}

void main() {
  const settings = BusinessSettings(
    businessName: 'Myvlon Supermarket',
    receiptFarewellMessage: 'Thanks for your Business!',
    address: '12 High Street, Accra',
    phone: '0200000000',
    tin: 'TIN-123',
  );

  group('ReceiptData.fromSale', () {
    test('maps items, taxes and payments', () {
      final receipt = ReceiptData.fromSale(
        _sale(),
        settings: settings,
        currencySymbol: 'GHS',
        storeName: 'Main Store',
      );

      expect(receipt.businessName, 'Myvlon Supermarket');
      expect(receipt.storeName, 'Main Store');
      expect(receipt.cashierName, 'Kofi Boateng');
      expect(receipt.customerName, 'Ama Mensah');
      expect(receipt.invoiceNumber, 'INV-2026-000001');
      expect(receipt.lines, hasLength(2));
      expect(receipt.lines.first.name, 'Classic Coffee Mug');
      expect(receipt.lines.first.unitPriceCents, 1800);
      expect(receipt.subtotalCents, 4800);
      expect(receipt.totalCents, 4800);
      expect(receipt.taxes.map((t) => t.name), ['VAT', 'NHIL']);
      expect(receipt.payments.single.label, 'Cash');
      expect(receipt.isCopy, isFalse);
      expect(receipt.isPendingSync, isFalse);
      expect(receipt.formatCents(4800), 'GHS 48.00');
    });

    test('flags queued sales and history copies', () {
      final queued = ReceiptData.fromSale(
        _sale(status: 'pending_sync'),
        settings: settings,
        currencySymbol: 'GHS',
      );
      expect(queued.isPendingSync, isTrue);

      final copy = ReceiptData.fromSale(
        _sale(),
        settings: settings,
        currencySymbol: 'GHS',
        isCopy: true,
      );
      expect(copy.isCopy, isTrue);
    });

    test('falls back to a readable item name and derives the unit price', () {
      final sale = _sale();
      final receipt = ReceiptData.fromSale(
        Sale(
          id: sale.id,
          dateAndTime: sale.dateAndTime,
          saleItems: [
            SaleItem(
              id: 'item-x',
              productId: 'nothing-useful',
              dateOfSale: sale.dateAndTime,
              quantity: 4,
              discount: 0,
              totalCents: 2000,
              totalResolved: 2000,
            ),
          ],
          totalCents: 2000,
          discount: 0,
          totalResolved: 2000,
          salesChannel: SalesChannel.mobile,
          staffResponsible: 'staff-1',
          companyBranch: 'HQ',
          carNumber: 'N/A',
          receiptNumber: 'REC-2',
        ),
        settings: settings,
        currencySymbol: 'GHS',
      );

      expect(receipt.lines.single.name, 'Item nothing');
      expect(receipt.lines.single.unitPriceCents, 500);
    });
  });

  test('BusinessSettings falls back when the API omits the identity', () {
    final parsed = BusinessSettings.fromJson({'business_name': '  '});
    expect(parsed.businessName, BusinessSettings.defaults.businessName);
    expect(
      parsed.receiptFarewellMessage,
      BusinessSettings.defaults.receiptFarewellMessage,
    );
  });
}
