import '../models/auth.dart';
import 'api_service.dart';
import '../../auth_service.dart';

class AuthApiService extends ApiService {
  final AuthService _authService = AuthService();

  Future<AuthResponse> login(String username, String password) async {
    final response = await post(
      '/api/auth/login',
      body: AuthRequest(username: username, password: password).toJson(),
    );
    final authResponse = AuthResponse.fromJson(response);
    await _authService.saveToken(authResponse.token);
    return authResponse;
  }
}
