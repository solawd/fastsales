import 'package:flutter/foundation.dart';

/// Keeps this device's clock aligned with the API server so session decisions
/// (JWT expiry) do not depend on the phone's date being correct.
///
/// The offset is learned from the `Date` header every API response carries.
class SessionClock {
  SessionClock._({DateTime Function()? deviceNow})
    : _deviceNow = deviceNow ?? DateTime.now;

  static final SessionClock instance = SessionClock._();

  @visibleForTesting
  SessionClock.withDeviceClock(DateTime Function() deviceNow)
    : _deviceNow = deviceNow;

  final DateTime Function() _deviceNow;

  Duration? _offset;

  /// Whether a server timestamp has been observed yet. Until it has, expiry
  /// decisions are left to the server's `401` response.
  bool get hasServerTime => _offset != null;

  @visibleForTesting
  Duration? get offset => _offset;

  /// Server time, or device time when no server sample is available.
  DateTime now() => _deviceNow().toUtc().add(_offset ?? Duration.zero);

  /// True when [instant] is in the past according to the server clock.
  /// Returns false while no server sample is known, so a wrong device clock
  /// cannot sign the user out on its own.
  bool hasExpired(DateTime instant) {
    if (!hasServerTime) return false;
    return !now().isBefore(instant);
  }

  /// Records a server timestamp from an HTTP `Date` header (RFC 1123).
  /// Unparsable or missing values are ignored.
  void recordServerDate(String? header) {
    final serverTime = parseHttpDate(header);
    if (serverTime == null) return;
    _offset = serverTime.difference(_deviceNow().toUtc());
  }

  void reset() {
    _offset = null;
  }

  static const _months = {
    'jan': 1,
    'feb': 2,
    'mar': 3,
    'apr': 4,
    'may': 5,
    'jun': 6,
    'jul': 7,
    'aug': 8,
    'sep': 9,
    'oct': 10,
    'nov': 11,
    'dec': 12,
  };

  static final _httpDate = RegExp(
    r'^[A-Za-z]{3},\s*(\d{1,2})\s+([A-Za-z]{3})\s+(\d{4})\s+'
    r'(\d{2}):(\d{2}):(\d{2})',
  );

  /// Parses an RFC 1123 date (`Sun, 06 Nov 1994 08:49:37 GMT`).
  static DateTime? parseHttpDate(String? value) {
    if (value == null) return null;
    final match = _httpDate.firstMatch(value.trim());
    if (match == null) return null;
    final month = _months[match.group(2)!.toLowerCase()];
    if (month == null) return null;
    final day = int.parse(match.group(1)!);
    final year = int.parse(match.group(3)!);
    final hour = int.parse(match.group(4)!);
    final minute = int.parse(match.group(5)!);
    final second = int.parse(match.group(6)!);
    if (hour > 23 || minute > 59 || second > 60) return null;
    final parsed = DateTime.utc(year, month, day, hour, minute, second);
    if (parsed.day != day || parsed.month != month) return null;
    return parsed;
  }
}
