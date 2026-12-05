import 'dart:async';
import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;

import '../../auth_service.dart';
import '../../config.dart';
import '../../login_page.dart';
import '../../navigator_key.dart';
import '../../utils/session_clock.dart';

/// A request that never reached the server (offline, DNS failure, timeout).
/// Callers can safely retry these.
class NetworkException implements Exception {
  final String message;

  const NetworkException(this.message);

  @override
  String toString() => message;
}

/// The server answered with a non-success status.
class ApiException implements Exception {
  final int statusCode;
  final String message;

  const ApiException(this.statusCode, this.message);

  bool get isRetryable => statusCode >= 500;

  @override
  String toString() => message;
}

class StockConflictException extends ApiException {
  const StockConflictException()
    : super(
        409,
        'Not enough stock at your assigned location for one or more items. '
        'Refresh and try again.',
      );
}

class UnauthorizedException extends ApiException {
  const UnauthorizedException()
    : super(401, 'Your session expired. Please sign in again.');
}

class ApiService {
  static const Duration _requestTimeout = Duration(seconds: 15);

  final _authService = AuthService();

  Future<Map<String, String>> _getHeaders() async {
    final token = await _authService.getToken();
    return {
      'Content-Type': 'application/json',
      if (token != null) 'Authorization': 'Bearer $token',
    };
  }

  Future<dynamic> get(
    String endpoint, {
    Map<String, dynamic>? queryParams,
    bool handleAuthRedirect = true,
  }) async {
    final uri = Uri.parse(
      '$baseUrl$endpoint',
    ).replace(queryParameters: queryParams);
    final headers = await _getHeaders();
    final response = await _send(() => http.get(uri, headers: headers));
    return _handleResponse(response, handleAuthRedirect: handleAuthRedirect);
  }

  Future<dynamic> post(
    String endpoint, {
    dynamic body,
    bool handleAuthRedirect = true,
  }) async {
    final uri = Uri.parse('$baseUrl$endpoint');
    final headers = await _getHeaders();
    final response = await _send(
      () => http.post(uri, headers: headers, body: jsonEncode(body)),
    );
    return _handleResponse(response, handleAuthRedirect: handleAuthRedirect);
  }

  Future<dynamic> put(
    String endpoint, {
    dynamic body,
    bool handleAuthRedirect = true,
  }) async {
    final uri = Uri.parse('$baseUrl$endpoint');
    final headers = await _getHeaders();
    final response = await _send(
      () => http.put(uri, headers: headers, body: jsonEncode(body)),
    );
    return _handleResponse(response, handleAuthRedirect: handleAuthRedirect);
  }

  Future<dynamic> delete(
    String endpoint, {
    bool handleAuthRedirect = true,
  }) async {
    final uri = Uri.parse('$baseUrl$endpoint');
    final headers = await _getHeaders();
    final response = await _send(() => http.delete(uri, headers: headers));
    return _handleResponse(response, handleAuthRedirect: handleAuthRedirect);
  }

  Future<http.Response> _send(Future<http.Response> Function() request) async {
    try {
      return await request().timeout(_requestTimeout);
    } on TimeoutException {
      throw const NetworkException(
        'The server took too long to respond. Check your internet connection.',
      );
    } on http.ClientException {
      throw const NetworkException(
        'No internet connection. Please check your network and try again.',
      );
    }
  }

  /// The backend answers 4xx with a plain-text reason; prefer it over the
  /// generic guidance so the user sees what actually failed.
  String? _serverMessage(http.Response response) {
    final text = response.body.trim();
    return text.isEmpty ? null : text;
  }

  Future<dynamic> _handleResponse(
    http.Response response, {
    bool handleAuthRedirect = true,
  }) async {
    // Every response carries the server clock; using it keeps session expiry
    // decisions correct even when the device date is wrong.
    SessionClock.instance.recordServerDate(response.headers['date']);
    if (response.statusCode >= 200 && response.statusCode < 300) {
      if (response.body.isEmpty) return null;
      return jsonDecode(response.body);
    } else if (response.statusCode == 401) {
      await _authService.deleteToken();
      if (handleAuthRedirect && navigatorKey.currentState != null) {
        navigatorKey.currentState!.pushAndRemoveUntil(
          MaterialPageRoute(builder: (context) => const LoginPage()),
          (route) => false,
        );
      }
      throw const UnauthorizedException();
    } else if (response.statusCode == 409) {
      throw const StockConflictException();
    } else if (response.statusCode == 400) {
      throw ApiException(
        400,
        _serverMessage(response) ??
            'The sale was rejected. The store may no longer be active, or the '
                'sale is outside the open accounting periods — ask an '
                'administrator to check.',
      );
    } else if (response.statusCode == 422) {
      throw ApiException(
        422,
        _serverMessage(response) ??
            'The sale could not be posted to the ledger. The accounting period '
                'may be closed. Please contact an administrator.',
      );
    } else {
      throw ApiException(
        response.statusCode,
        'Failed to load data: ${response.statusCode} ${response.body}',
      );
    }
  }
}
