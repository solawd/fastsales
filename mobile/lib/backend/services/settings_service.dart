import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:shared_preferences/shared_preferences.dart';

import '../models/business_settings.dart';
import 'api_service.dart';

/// Reads the business identity used on printed receipts, caching the last
/// answer so a receipt can still be printed while the device is offline.
class SettingsService extends ApiService {
  static const _cacheKey = 'business_settings_cache_v1';
  static BusinessSettings? _memoryCache;

  /// Last known settings, or null when nothing has been fetched yet.
  static BusinessSettings? get cached => _memoryCache;

  Future<BusinessSettings> load() async {
    final memory = _memoryCache;
    if (memory != null) return memory;
    final stored = await _readCache();
    if (stored != null) {
      _memoryCache = stored;
      return stored;
    }
    return await refresh() ?? BusinessSettings.defaults;
  }

  /// Fetches the settings; returns null and keeps the cache when unreachable.
  Future<BusinessSettings?> refresh() async {
    try {
      final response = await get('/api/settings');
      if (response is! Map<String, dynamic>) return _memoryCache;
      final settings = BusinessSettings.fromJson(response);
      await _writeCache(settings);
      return settings;
    } on ApiException {
      return _memoryCache;
    } on NetworkException {
      return _memoryCache ?? await _readCache();
    }
  }

  @visibleForTesting
  static void resetCacheForTest() {
    _memoryCache = null;
  }

  Future<SharedPreferences> get _prefs => SharedPreferences.getInstance();

  Future<BusinessSettings?> _readCache() async {
    final prefs = await _prefs;
    final raw = prefs.getString(_cacheKey);
    if (raw == null) return null;
    try {
      return BusinessSettings.fromJson(jsonDecode(raw) as Map<String, dynamic>);
    } catch (_) {
      return null;
    }
  }

  Future<void> _writeCache(BusinessSettings settings) async {
    _memoryCache = settings;
    final prefs = await _prefs;
    await prefs.setString(_cacheKey, jsonEncode(settings.toJson()));
  }
}
