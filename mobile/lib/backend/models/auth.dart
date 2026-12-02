class AuthRequest {
  final String username;
  final String password;

  AuthRequest({required this.username, required this.password});

  Map<String, dynamic> toJson() {
    return {'username': username, 'password': password};
  }
}

class AuthResponse {
  final String token;
  final String tokenType;
  final int expiresIn;

  AuthResponse({
    required this.token,
    required this.tokenType,
    required this.expiresIn,
  });

  factory AuthResponse.fromJson(Map<String, dynamic> json) {
    return AuthResponse(
      token: json['token'],
      tokenType: json['token_type'],
      expiresIn: json['expires_in'],
    );
  }
}
