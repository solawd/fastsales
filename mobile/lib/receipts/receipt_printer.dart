import 'dart:typed_data';

import 'package:pdf/pdf.dart';
import 'package:printing/printing.dart';

import 'receipt_data.dart';
import 'receipt_document.dart';

enum PrintOutcomeStatus { printed, cancelled, unsupported, failed }

class PrintOutcome {
  final PrintOutcomeStatus status;
  final String? message;

  const PrintOutcome(this.status, [this.message]);

  bool get isPrinted => status == PrintOutcomeStatus.printed;
}

/// Seam over the platform printer so receipt printing can be tested without a
/// device print service.
abstract class PrintDriver {
  Future<bool> canPrint();

  Future<bool> printPdf({
    required String name,
    required PdfPageFormat format,
    required Uint8List bytes,
  });
}

/// Hands the receipt to Android's print framework, where the device's built-in
/// receipt printer service is registered.
class SystemPrintDriver implements PrintDriver {
  const SystemPrintDriver();

  @override
  Future<bool> canPrint() async {
    try {
      return (await Printing.info()).canPrint;
    } catch (_) {
      // Discovery can fail on devices without a spooler; let the job decide.
      return true;
    }
  }

  @override
  Future<bool> printPdf({
    required String name,
    required PdfPageFormat format,
    required Uint8List bytes,
  }) {
    return Printing.layoutPdf(
      name: name,
      format: format,
      onLayout: (_) async => bytes,
    );
  }
}

class ReceiptPrinter {
  ReceiptPrinter({
    PrintDriver? driver,
    ReceiptDocumentBuilder builder = const ReceiptDocumentBuilder(),
  }) : _driver = driver ?? const SystemPrintDriver(),
       _builder = builder;

  static final ReceiptPrinter instance = ReceiptPrinter();

  final PrintDriver _driver;
  final ReceiptDocumentBuilder _builder;

  Future<PrintOutcome> print(ReceiptData data) async {
    try {
      if (!await _driver.canPrint()) {
        return const PrintOutcome(
          PrintOutcomeStatus.unsupported,
          'This device has no print service available.',
        );
      }
      final bytes = await _builder.build(data);
      final printed = await _driver.printPdf(
        name: 'Receipt ${data.receiptNumber}',
        format: _builder.pageFormat(data),
        bytes: bytes,
      );
      return printed
          ? const PrintOutcome(PrintOutcomeStatus.printed)
          : const PrintOutcome(PrintOutcomeStatus.cancelled);
    } catch (error) {
      return PrintOutcome(PrintOutcomeStatus.failed, error.toString());
    }
  }
}
