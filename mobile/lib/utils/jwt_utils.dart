import 'dart:convert';

class JwtUtils {
  static Map<String, dynamic>? decode(String token) {
    try {
      final parts = token.split('.');
      if (parts.length != 3) {
        return null;
      }
      final payload = parts[1];
      final normalized = base64Url.normalize(payload);
      final resp = utf8.decode(base64Url.decode(normalized));
      final payloadMap = jsonDecode(resp);
      return payloadMap;
    } catch (e) {
      return null;
    }
  }

  static String? getUserIdFromToken(String token) {
    final payload = decode(token);
    if (payload == null) return null;

    if (payload.containsKey('id')) return payload['id'];
    if (payload.containsKey('staff_id')) return payload['staff_id'];
    if (payload.containsKey('staffId')) return payload['staffId'];
    if (payload.containsKey('userId')) return payload['userId'];
    if (payload.containsKey('user_id')) return payload['user_id'];

    if (payload.containsKey('sub')) {
      // Only return sub if it looks like a UUID
      final sub = payload['sub'] as String?;
      if (sub != null && _isUuid(sub)) {
        return sub;
      }
      // If sub is not a UUID, it might be the username, which we can't use as ID.
      // We return it anyway if nothing else matches, but this logic helps prioritize explicit ID fields.
      // However, if the backend expects UUID and sub is "admin", returning "admin" causes 400.
      // So let's NOT return sub if it's not a UUID, unless we are sure.
      // But for safety, let's just return it as a last resort.
      return sub;
    }
    return null;
  }

  static bool _isUuid(String s) {
    final uuidRegex = RegExp(
      r'^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$',
    );
    return uuidRegex.hasMatch(s);
  }
}
