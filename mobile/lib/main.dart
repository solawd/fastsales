import 'dart:async';

import 'package:flutter/material.dart';

import 'auth_service.dart';
import 'home_page.dart';
import 'login_page.dart';
import 'navigator_key.dart';
import 'sales_page.dart';
import 'offline/connectivity_service.dart';
import 'offline/offline_store.dart';
import 'offline/sale_sync_service.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final authService = AuthService();
  await authService.loadCurrencySymbol();

  final connectivity = ConnectivityPlusService();
  final store = SharedPreferencesOfflineStore();
  final syncService = SaleSyncService(
    store: store,
    connectivity: connectivity,
    authService: authService,
  );
  SaleSyncService.setInstance(syncService);

  final token = await authService.getToken();
  Widget startPage = const LoginPage();
  if (token != null) {
    final expired = await authService.isTokenExpired();
    final online = await connectivity.isOnline();
    if (expired && online) {
      // An expired session can still be used offline so sales are not blocked;
      // when the device is online, ask for a sign-in so the queue can drain.
      startPage = const LoginPage();
    } else if (await authService.getRole() == 'pos') {
      // POS users choose a store before selling; the Sales page gates on it.
      startPage = const SalesPage();
    } else {
      startPage = const HomePage();
    }
  }
  // Always load the outbox so queued sales are surfaced on the sign-in screen.
  await syncService.initialize();

  runApp(MyApp(startPage: startPage));
}

class MyApp extends StatefulWidget {
  final Widget? startPage;

  const MyApp({super.key, this.startPage});

  @override
  State<MyApp> createState() => _MyAppState();
}

class _MyAppState extends State<MyApp> with WidgetsBindingObserver {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed) return;
    final syncService = SaleSyncService.maybeInstance;
    if (syncService == null || !syncService.isInitialized) return;
    unawaited(syncService.refreshOfflineData());
    unawaited(syncService.retryNow());
  }

  // This widget is the root of your application.
  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      navigatorKey: navigatorKey,
      title: 'Fast Sales',
      theme: ThemeData(
        scaffoldBackgroundColor: const Color(0xFFF9FAFB),
        colorScheme: ColorScheme.fromSeed(
          seedColor: const Color(0xFF0D1F40),
          surface: Colors.white,
        ),
        appBarTheme: const AppBarTheme(
          backgroundColor: Color(0xFF0D1F40), // Dark Navy background
          foregroundColor: Colors.white, // White text
          elevation: 0,
          centerTitle: false,
        ),
        inputDecorationTheme: InputDecorationTheme(
          filled: true,
          fillColor: Colors.white,
          border: OutlineInputBorder(
            borderRadius: BorderRadius.circular(12),
            borderSide: BorderSide(color: Colors.grey.shade300),
          ),
          enabledBorder: OutlineInputBorder(
            borderRadius: BorderRadius.circular(12),
            borderSide: BorderSide(color: Colors.grey.shade300),
          ),
          focusedBorder: OutlineInputBorder(
            borderRadius: BorderRadius.circular(12),
            borderSide: const BorderSide(color: Color(0xFF0D1F40), width: 2),
          ),
          contentPadding: const EdgeInsets.symmetric(
            horizontal: 16,
            vertical: 16,
          ),
        ),
        cardTheme: CardThemeData(
          color: Colors.white,
          elevation: 0,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(16),
            side: BorderSide(color: Colors.grey.shade200),
          ),
        ),
        elevatedButtonTheme: ElevatedButtonThemeData(
          style: ElevatedButton.styleFrom(
            backgroundColor: const Color(0xFF0D1F40),
            foregroundColor: Colors.white,
            shape: RoundedRectangleBorder(
              borderRadius: BorderRadius.circular(12),
            ),
            padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 16),
            textStyle: const TextStyle(fontWeight: FontWeight.bold),
          ),
        ),
      ),
      home: widget.startPage ?? const LoginPage(),
    );
  }
}
