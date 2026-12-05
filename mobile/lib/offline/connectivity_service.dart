import 'dart:async';

import 'package:connectivity_plus/connectivity_plus.dart';

/// Network availability, abstracted so sync logic is testable without plugins.
abstract class ConnectivityService {
  Future<bool> isOnline();

  /// Emits whenever the device moves between online and offline.
  Stream<bool> get onStatusChange;
}

class ConnectivityPlusService implements ConnectivityService {
  final Connectivity _connectivity;

  ConnectivityPlusService({Connectivity? connectivity})
    : _connectivity = connectivity ?? Connectivity();

  bool _online(List<ConnectivityResult> results) {
    return results.any((result) => result != ConnectivityResult.none);
  }

  @override
  Future<bool> isOnline() async {
    try {
      return _online(await _connectivity.checkConnectivity());
    } catch (_) {
      // If the platform channel is unavailable, let requests decide.
      return true;
    }
  }

  @override
  Stream<bool> get onStatusChange {
    return _connectivity.onConnectivityChanged.map(_online).distinct();
  }
}
