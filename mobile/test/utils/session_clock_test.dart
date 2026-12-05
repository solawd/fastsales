import 'package:fast_sales/utils/session_clock.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  final serverTime = DateTime.utc(2026, 12, 5, 11, 40);

  String header(DateTime utc) {
    const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
    const months = [
      'Jan',
      'Feb',
      'Mar',
      'Apr',
      'May',
      'Jun',
      'Jul',
      'Aug',
      'Sep',
      'Oct',
      'Nov',
      'Dec',
    ];
    final d = utc.toUtc();
    final weekday = days[d.weekday - 1];
    final month = months[d.month - 1];
    String two(int value) => value.toString().padLeft(2, '0');
    return '$weekday, ${two(d.day)} $month ${d.year} '
        '${two(d.hour)}:${two(d.minute)}:${two(d.second)} GMT';
  }

  test('parses an RFC 1123 date', () {
    expect(
      SessionClock.parseHttpDate('Sun, 06 Nov 1994 08:49:37 GMT'),
      DateTime.utc(1994, 11, 6, 8, 49, 37),
    );
    expect(SessionClock.parseHttpDate('garbage'), isNull);
    expect(SessionClock.parseHttpDate(null), isNull);
    expect(SessionClock.parseHttpDate('Sun, 31 Feb 1994 08:49:37 GMT'), isNull);
  });

  test('corrects a device clock that runs years ahead', () {
    final clock = SessionClock.withDeviceClock(
      () => DateTime.utc(2029, 5, 5, 11, 46),
    );
    clock.recordServerDate(header(serverTime));

    expect(clock.hasServerTime, isTrue);
    expect(clock.now().difference(serverTime).inSeconds.abs(), lessThan(1));
  });

  test('corrects a device clock that runs behind', () {
    final clock = SessionClock.withDeviceClock(
      () => DateTime.utc(2024, 7, 3, 9, 22),
    );
    clock.recordServerDate(header(serverTime));

    expect(clock.now().difference(serverTime).inSeconds.abs(), lessThan(1));
  });

  test('ignores responses without a usable Date header', () {
    final clock = SessionClock.withDeviceClock(() => DateTime.utc(2029, 5, 5));
    clock.recordServerDate(null);
    clock.recordServerDate('not a date');

    expect(clock.hasServerTime, isFalse);
    expect(clock.now(), DateTime.utc(2029, 5, 5));
  });

  test('does not sign out on a wrong device clock before the server is seen', () {
    final clock = SessionClock.withDeviceClock(() => DateTime.utc(2029, 5, 5));
    final expiry = DateTime.utc(2026, 12, 5, 12);

    // The device thinks the token expired long ago, but no server time is known.
    expect(clock.hasExpired(expiry), isFalse);
  });

  test('evaluates expiry against the corrected clock', () {
    final clock = SessionClock.withDeviceClock(() => DateTime.utc(2029, 5, 5));
    clock.recordServerDate(header(serverTime));

    expect(clock.hasExpired(DateTime.utc(2026, 12, 5, 11, 39)), isTrue);
    expect(clock.hasExpired(DateTime.utc(2026, 12, 5, 11, 41)), isFalse);
  });

  test('reset drops the learned offset', () {
    final clock = SessionClock.withDeviceClock(() => DateTime.utc(2029, 5, 5));
    clock.recordServerDate(header(serverTime));
    clock.reset();

    expect(clock.hasServerTime, isFalse);
  });
}
