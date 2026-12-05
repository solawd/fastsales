import 'package:flutter_secure_storage/flutter_secure_storage.dart';

import 'offline/session_location.dart';
import 'utils/jwt_utils.dart';
import 'utils/session_clock.dart';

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
    SessionClock.instance.reset();
    _currencySymbol = 'GHS'; // Reset to default
    SessionLocation.instance.clear();
  }

  /// The staff UUID from the JWT `sub` claim, without a network round trip.
  Future<String?> getStaffId() async {
    final token = await getToken();
    if (token == null) return null;
    return JwtUtils.getUserIdFromToken(token);
  }

  /// The role claim from the stored JWT (`pos`, `admin`, `accountant`).
  Future<String?> getRole() async {
    final token = await getToken();
    if (token == null) return null;
    final payload = JwtUtils.decode(token);
    final role = payload?['role'];
    return role is String ? role : null;
  }

  /// Whether the stored JWT has expired according to the server clock.
  /// Returns false when there is no token (callers handle that separately),
  /// and defers to the server's 401 until a server timestamp has been seen so
  /// a wrong device date cannot sign the user out on its own.
  Future<bool> isTokenExpired() async {
    final token = await getToken();
    if (token == null) return true;
    final payload = JwtUtils.decode(token);
    final exp = payload?['exp'];
    if (exp is! num) return false;
    final expiry = DateTime.fromMillisecondsSinceEpoch(
      exp.toInt() * 1000,
      isUtc: true,
    );
    return SessionClock.instance.hasExpired(expiry);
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
