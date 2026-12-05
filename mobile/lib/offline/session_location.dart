import 'package:flutter/foundation.dart';

import '../backend/models/location.dart';

/// The store chosen for this app session. In-memory only: a restart or logout
/// starts a new session and asks the POS user to choose again.
class SessionLocation extends ChangeNotifier {
  SessionLocation._();

  static final SessionLocation instance = SessionLocation._();

  Location? _current;

  Location? get current => _current;

  bool get hasLocation => _current != null;

  void select(Location location) {
    _current = location;
    notifyListeners();
  }

  void clear() {
    if (_current == null) return;
    _current = null;
    notifyListeners();
  }
}
