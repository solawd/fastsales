import 'package:flutter_secure_storage/flutter_secure_storage.dart';

class AuthService {
  final _storage = const FlutterSecureStorage();
  static const _tokenKey = 'auth_token';
  static const _currencyKey = 'currency_symbol';
  static String _currencySymbol = 'GHS'; // Default

  static String get currencySymbol => _currencySymbol;

  Future<void> saveToken(String token) async {
    await _storage.write(key: _tokenKey, value: token);
  }

  Future<String?> getToken() async {
    return await _storage.read(key: _tokenKey);
  }

  Future<void> deleteToken() async {
    await _storage.delete(key: _tokenKey);
    await _storage.delete(key: _currencyKey);
    _currencySymbol = 'GHS'; // Reset to default
  }

  Future<void> saveCurrencySymbol(String symbol) async {
    _currencySymbol = symbol;
    await _storage.write(key: _currencyKey, value: symbol);
  }

  Future<void> loadCurrencySymbol() async {
    final symbol = await _storage.read(key: _currencyKey);
    if (symbol != null) {
      _currencySymbol = symbol;
    }
  }
}
