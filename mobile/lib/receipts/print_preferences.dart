import 'package:shared_preferences/shared_preferences.dart';

/// Device-local receipt printing preferences.
class PrintPreferences {
  static const _autoPrintKey = 'print_after_sale';

  /// Whether completing a sale should open the print dialog automatically.
  /// Defaults to on; a shop without a printer can switch it off from Profile.
  Future<bool> autoPrintAfterSale() async {
    final prefs = await SharedPreferences.getInstance();
    return prefs.getBool(_autoPrintKey) ?? true;
  }

  Future<void> setAutoPrintAfterSale(bool value) async {
    final prefs = await SharedPreferences.getInstance();
    await prefs.setBool(_autoPrintKey, value);
  }
}
