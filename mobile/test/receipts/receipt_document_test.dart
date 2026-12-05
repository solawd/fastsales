import 'package:fast_sales/receipts/receipt_data.dart';
import 'package:fast_sales/receipts/receipt_document.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:pdf/pdf.dart';

ReceiptData _receipt({int itemCount = 1, bool pending = false}) {
  return ReceiptData(
    businessName: 'Myvlon Supermarket',
    address: '12 High Street, Accra',
    phone: '0200000000',
    tin: 'TIN-123',
    farewellMessage: 'Thanks for your Business!',
    receiptNumber: 'REC-1',
    invoiceNumber: 'INV-2026-000001',
    dateTime: DateTime(2026, 12, 5, 11, 43),
    storeName: 'Main Store',
    cashierName: 'Kofi Boateng',
    customerName: 'Ama Mensah',
    currencySymbol: 'GHS',
    subtotalCents: 1800 * itemCount,
    totalCents: 1800 * itemCount,
    taxes: const [ReceiptTax(name: 'VAT', amountCents: 235)],
    payments: const [ReceiptPayment(label: 'Cash', amountCents: 1800)],
    isPendingSync: pending,
    lines: [
      for (var i = 0; i < itemCount; i++)
        ReceiptLine(
          name: 'Classic Coffee Mug',
          quantity: 1,
          unitPriceCents: 1800,
          totalCents: 1800,
        ),
    ],
  );
}

void main() {
  const builder = ReceiptDocumentBuilder();

  test('sizes the page for 58 mm paper', () {
    final format = builder.pageFormat(_receipt());
    expect(format.width, closeTo(58 * PdfPageFormat.mm, 0.01));
    expect(format.height, greaterThan(format.width));
  });

  test('grows the page as items are added', () {
    final one = builder.pageFormat(_receipt(itemCount: 1)).height;
    final five = builder.pageFormat(_receipt(itemCount: 5)).height;
    expect(five, greaterThan(one));
  });

  test('adds a banner line for unsynced sales', () {
    final synced = builder.pageFormat(_receipt()).height;
    final pending = builder.pageFormat(_receipt(pending: true)).height;
    expect(pending, greaterThan(synced));
  });

  test('keeps blank paper after the last line so nothing is clipped', () {
    final withFeed = builder.pageFormat(_receipt()).height;
    final withoutFeed = const ReceiptDocumentBuilder(
      trailingFeedMm: 0,
    ).pageFormat(_receipt()).height;
    expect(withFeed - withoutFeed, closeTo(10 * PdfPageFormat.mm, 0.01));
  });

  test('produces a valid PDF', () async {
    final bytes = await builder.build(_receipt(itemCount: 3));
    expect(bytes.length, greaterThan(500));
    expect(String.fromCharCodes(bytes.take(5)), '%PDF-');
  });
}
