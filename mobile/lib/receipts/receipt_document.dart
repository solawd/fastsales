import 'dart:typed_data';

import 'package:intl/intl.dart';
import 'package:pdf/pdf.dart';
import 'package:pdf/widgets.dart' as pw;

import 'receipt_data.dart';

/// Renders a receipt as a single-page PDF sized for a thermal roll.
///
/// Every row has a fixed height, so the page height is computed from the
/// content instead of printing a fixed-length sheet with blank paper at the
/// end of each receipt.
class ReceiptDocumentBuilder {
  const ReceiptDocumentBuilder({
    this.paperWidthMm = 58,
    this.marginMm = 3,
    this.trailingFeedMm = 10,
  });

  final double paperWidthMm;
  final double marginMm;

  /// Blank paper kept after the last line. Thermal heads cannot print right up
  /// to the tear bar, so without this feed the farewell message gets clipped.
  final double trailingFeedMm;

  static const double _body = 7.6;
  static const double _small = 7.0;
  static const double _rowHeight = 10.2;
  static const double _smallRowHeight = 9.2;
  static const double _dividerHeight = 7.0;
  static const double _bottomSlack = 6.0;

  /// Character budget for one line at the body size on this paper width.
  int get _lineChars {
    final contentWidth = (paperWidthMm - marginMm * 2) * PdfPageFormat.mm;
    return (contentWidth / (_body * 0.55)).floor();
  }

  PdfPageFormat pageFormat(ReceiptData data) {
    final blocks = _blocks(data);
    final content =
        blocks.fold<double>(0, (sum, block) => sum + block.height) +
        _bottomSlack;
    return PdfPageFormat(
      paperWidthMm * PdfPageFormat.mm,
      content + marginMm * 2 * PdfPageFormat.mm,
    );
  }

  Future<Uint8List> build(ReceiptData data) {
    final blocks = _blocks(data);
    final document = pw.Document();
    document.addPage(
      pw.Page(
        pageFormat: pageFormat(data),
        margin: pw.EdgeInsets.all(marginMm * PdfPageFormat.mm),
        build: (context) => pw.Column(
          crossAxisAlignment: pw.CrossAxisAlignment.stretch,
          mainAxisSize: pw.MainAxisSize.min,
          children: blocks
              .map(
                (block) =>
                    pw.SizedBox(height: block.height, child: block.widget),
              )
              .toList(),
        ),
      ),
    );
    return document.save();
  }

  List<_Block> _blocks(ReceiptData data) {
    final blocks = <_Block>[];

    blocks.add(
      _Block(
        _centered(data.businessName, size: 10.5, weight: pw.FontWeight.bold),
        15,
      ),
    );
    for (final line in _wrap(data.address, _lineChars)) {
      blocks.add(_Block(_centered(line, size: _small), _smallRowHeight));
    }
    final contact = [
      if (data.phone.isNotEmpty) 'Tel: ${data.phone}',
      if (data.vatNumber.isNotEmpty) 'VAT: ${data.vatNumber}',
    ].join('  ');
    if (contact.isNotEmpty) {
      blocks.add(_Block(_centered(contact, size: _small), _smallRowHeight));
    }
    if (data.tin.isNotEmpty) {
      blocks.add(
        _Block(_centered('TIN: ${data.tin}', size: _small), _smallRowHeight),
      );
    }

    blocks.add(_Block(_divider(), _dividerHeight));

    void meta(String label, String value) {
      if (value.trim().isEmpty) return;
      final lines = _wrap('$label$value', _lineChars);
      for (final line in lines) {
        blocks.add(_Block(_text(line), _rowHeight));
      }
    }

    meta('Receipt: ', data.receiptNumber);
    meta('Invoice: ', data.invoiceNumber);
    meta('Date: ', DateFormat('yyyy-MM-dd HH:mm').format(data.dateTime));
    meta('Store: ', data.storeName);
    meta('Cashier: ', data.cashierName);
    meta('Customer: ', data.customerName);

    if (data.isPendingSync) {
      blocks.add(
        _Block(
          _centered('NOT SYNCED YET', size: 8, weight: pw.FontWeight.bold),
          12,
        ),
      );
    }
    if (data.isCopy) {
      blocks.add(
        _Block(_centered('COPY', size: 8, weight: pw.FontWeight.bold), 12),
      );
    }

    blocks.add(_Block(_divider(), _dividerHeight));
    blocks.add(
      _Block(
        _row(
          _text('ITEM', size: _small, weight: pw.FontWeight.bold),
          _text('AMOUNT', size: _small, weight: pw.FontWeight.bold),
        ),
        _rowHeight,
      ),
    );

    for (final line in data.lines) {
      final nameLines = _wrap(line.name, _lineChars - 12);
      for (var index = 0; index < nameLines.length; index++) {
        blocks.add(
          _Block(
            _row(
              _text(nameLines[index]),
              index == 0
                  ? _text(
                      data.formatCents(line.totalCents),
                      size: _body,
                      weight: pw.FontWeight.bold,
                    )
                  : pw.SizedBox(),
            ),
            _rowHeight,
          ),
        );
      }
      final quantity =
          '${line.quantity} x ${data.formatCents(line.unitPriceCents)}';
      blocks.add(
        _Block(
          _text(quantity, size: _small, color: PdfColors.grey700),
          _smallRowHeight,
        ),
      );
    }

    blocks.add(_Block(_divider(), _dividerHeight));

    void totalRow(String label, String amount, {bool bold = false}) {
      blocks.add(
        _Block(
          _row(
            _text(
              label,
              size: _body,
              weight: bold ? pw.FontWeight.bold : pw.FontWeight.normal,
            ),
            _text(
              amount,
              size: _body,
              weight: bold ? pw.FontWeight.bold : pw.FontWeight.normal,
            ),
          ),
          bold ? _rowHeight + 2 : _rowHeight,
        ),
      );
    }

    totalRow('Subtotal', data.formatCents(data.subtotalCents));
    if (data.discountCents > 0) {
      totalRow('Discount', '-${data.formatCents(data.discountCents)}');
    }
    if (data.taxes.isNotEmpty) {
      // Shelf prices are tax inclusive, so the components are a breakdown of
      // the total rather than amounts added on top of it.
      blocks.add(
        _Block(
          _text('Taxes included:', size: _small, color: PdfColors.grey700),
          _smallRowHeight,
        ),
      );
      for (final tax in data.taxes) {
        totalRow(tax.name, data.formatCents(tax.amountCents));
      }
    }
    totalRow('TOTAL', data.formatCents(data.totalCents), bold: true);

    if (data.payments.isNotEmpty) {
      blocks.add(_Block(_divider(), _dividerHeight));
      for (final payment in data.payments) {
        totalRow(payment.label, data.formatCents(payment.amountCents));
      }
    }

    if (data.farewellMessage.trim().isNotEmpty) {
      blocks.add(_Block(_divider(), _dividerHeight));
      for (final line in _wrap(data.farewellMessage, _lineChars)) {
        blocks.add(_Block(_centered(line, size: _small), _smallRowHeight));
      }
    }

    // Advance the paper past the print head after the last visible line.
    blocks.add(_Block(pw.SizedBox(), trailingFeedMm * PdfPageFormat.mm));

    return blocks;
  }

  pw.Widget _text(
    String value, {
    double size = _body,
    pw.FontWeight weight = pw.FontWeight.normal,
    PdfColor color = PdfColors.black,
  }) {
    return pw.Text(
      value,
      maxLines: 1,
      overflow: pw.TextOverflow.clip,
      style: pw.TextStyle(fontSize: size, fontWeight: weight, color: color),
    );
  }

  pw.Widget _centered(
    String value, {
    double size = _body,
    pw.FontWeight weight = pw.FontWeight.normal,
  }) {
    return pw.Center(
      child: pw.Text(
        value,
        maxLines: 1,
        overflow: pw.TextOverflow.clip,
        style: pw.TextStyle(fontSize: size, fontWeight: weight),
      ),
    );
  }

  pw.Widget _row(pw.Widget left, pw.Widget right) {
    return pw.Row(
      mainAxisAlignment: pw.MainAxisAlignment.spaceBetween,
      crossAxisAlignment: pw.CrossAxisAlignment.start,
      children: [
        pw.Expanded(child: left),
        right,
      ],
    );
  }

  pw.Widget _divider() {
    return pw.Center(
      child: pw.Container(height: 0.5, color: PdfColors.grey600),
    );
  }

  List<String> _wrap(String value, int maxChars) {
    final text = value.trim();
    if (text.isEmpty || maxChars <= 4) return [text];
    final words = text.split(RegExp(r'\s+'));
    final lines = <String>[];
    var current = StringBuffer();
    for (final word in words) {
      final candidate = current.isEmpty ? word : '${current.toString()} $word';
      if (candidate.length <= maxChars) {
        current = StringBuffer(candidate);
        continue;
      }
      if (current.isNotEmpty) {
        lines.add(current.toString());
        current = StringBuffer();
      }
      // Break words that are longer than a full line on their own.
      var rest = word;
      while (rest.length > maxChars) {
        lines.add(rest.substring(0, maxChars));
        rest = rest.substring(maxChars);
      }
      current = StringBuffer(rest);
    }
    if (current.isNotEmpty) lines.add(current.toString());
    return lines.isEmpty ? [text] : lines;
  }
}

class _Block {
  final pw.Widget widget;
  final double height;

  _Block(this.widget, this.height);
}
