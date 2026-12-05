import 'dart:typed_data';

import 'package:fast_sales/receipts/receipt_data.dart';
import 'package:fast_sales/receipts/receipt_printer.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:pdf/pdf.dart';

final _receipt = ReceiptData(
  businessName: 'Myvlon Supermarket',
  receiptNumber: 'REC-1',
  dateTime: DateTime(2026, 12, 5, 11, 43),
  lines: const [
    ReceiptLine(
      name: 'Classic Coffee Mug',
      quantity: 1,
      unitPriceCents: 1800,
      totalCents: 1800,
    ),
  ],
  subtotalCents: 1800,
  totalCents: 1800,
  currencySymbol: 'GHS',
);

class _FakeDriver implements PrintDriver {
  _FakeDriver({this.canPrintResult = true, this.result = true, this.error});

  final bool canPrintResult;
  final bool result;
  final Object? error;
  int calls = 0;

  @override
  Future<bool> canPrint() async => canPrintResult;

  @override
  Future<bool> printPdf({
    required String name,
    required PdfPageFormat format,
    required Uint8List bytes,
  }) async {
    calls++;
    if (error != null) throw error!;
    return result;
  }
}

void main() {
  test('reports a printed job', () async {
    final driver = _FakeDriver();
    final outcome = await ReceiptPrinter(driver: driver).print(_receipt);
    expect(outcome.status, PrintOutcomeStatus.printed);
    expect(driver.calls, 1);
  });

  test('reports a cancelled print dialog', () async {
    final outcome = await ReceiptPrinter(
      driver: _FakeDriver(result: false),
    ).print(_receipt);
    expect(outcome.status, PrintOutcomeStatus.cancelled);
  });

  test('reports a missing print service without submitting', () async {
    final driver = _FakeDriver(canPrintResult: false);
    final outcome = await ReceiptPrinter(driver: driver).print(_receipt);
    expect(outcome.status, PrintOutcomeStatus.unsupported);
    expect(driver.calls, 0);
  });

  test('turns platform failures into a message', () async {
    final outcome = await ReceiptPrinter(
      driver: _FakeDriver(error: StateError('spooler unavailable')),
    ).print(_receipt);
    expect(outcome.status, PrintOutcomeStatus.failed);
    expect(outcome.message, contains('spooler unavailable'));
  });
}
