/// Business identity printed on receipts (`GET /api/settings`).
class BusinessSettings {
  final String businessName;
  final String receiptFarewellMessage;
  final String tin;
  final String vatNumber;
  final String address;
  final String phone;
  final String email;
  final bool taxEnabled;

  const BusinessSettings({
    required this.businessName,
    required this.receiptFarewellMessage,
    this.tin = '',
    this.vatNumber = '',
    this.address = '',
    this.phone = '',
    this.email = '',
    this.taxEnabled = false,
  });

  static const defaults = BusinessSettings(
    businessName: 'FastSales',
    receiptFarewellMessage: 'Thanks for your business!',
  );

  factory BusinessSettings.fromJson(Map<String, dynamic> json) {
    final name = (json['business_name'] as String?)?.trim() ?? '';
    final farewell =
        (json['receipt_farewell_message'] as String?)?.trim() ?? '';
    return BusinessSettings(
      businessName: name.isEmpty ? defaults.businessName : name,
      receiptFarewellMessage: farewell.isEmpty
          ? defaults.receiptFarewellMessage
          : farewell,
      tin: json['tin'] ?? '',
      vatNumber: json['vat_number'] ?? '',
      address: json['address'] ?? '',
      phone: json['phone'] ?? '',
      email: json['email'] ?? '',
      taxEnabled: json['tax_enabled'] ?? false,
    );
  }

  Map<String, dynamic> toJson() => {
    'business_name': businessName,
    'receipt_farewell_message': receiptFarewellMessage,
    'tin': tin,
    'vat_number': vatNumber,
    'address': address,
    'phone': phone,
    'email': email,
    'tax_enabled': taxEnabled,
  };
}
