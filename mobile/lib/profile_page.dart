import 'package:flutter/material.dart';

import 'auth_service.dart';
import 'backend/models/staff.dart';
import 'backend/services/staff_service.dart';
import 'config.dart';
import 'login_page.dart';
import 'offline/sale_sync_service.dart';
import 'receipts/print_preferences.dart';
import 'widgets/app_drawer.dart';
import 'widgets/common_widgets.dart';

class ProfilePage extends StatefulWidget {
  const ProfilePage({super.key});

  @override
  State<ProfilePage> createState() => _ProfilePageState();
}

class _ProfilePageState extends State<ProfilePage> {
  final _staffService = StaffService();
  final _authService = AuthService();
  final _printPreferences = PrintPreferences();

  // Password Update Controllers
  final _newPasswordController = TextEditingController();
  final _confirmPasswordController = TextEditingController();

  Staff? _staff;
  bool _isLoading = true;
  bool _autoPrintAfterSale = true;
  String? _errorMessage;

  @override
  void initState() {
    super.initState();
    _loadProfile();
    _loadPrintPreference();
  }

  Future<void> _loadPrintPreference() async {
    final autoPrint = await _printPreferences.autoPrintAfterSale();
    if (!mounted) return;
    setState(() => _autoPrintAfterSale = autoPrint);
  }

  Future<void> _setAutoPrint(bool value) async {
    setState(() => _autoPrintAfterSale = value);
    await _printPreferences.setAutoPrintAfterSale(value);
  }

  Future<void> _loadProfile() async {
    setState(() {
      _isLoading = true;
      _errorMessage = null;
    });

    try {
      final token = await _authService.getToken();
      if (token == null) throw Exception('Not authenticated');

      final currentStaff = await _staffService.getCurrentStaff();
      if (currentStaff == null)
        throw Exception('Could not resolve staff details');
      final staff = currentStaff;

      if (mounted) {
        setState(() {
          _staff = staff;
          _isLoading = false;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _errorMessage = e.toString();
          _isLoading = false;
        });
      }
    }
  }

  Future<void> _updatePassword() async {
    if (_newPasswordController.text != _confirmPasswordController.text) {
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(const SnackBar(content: Text('Passwords do not match')));
      return;
    }
    if (_newPasswordController.text.isEmpty) {
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(const SnackBar(content: Text('Password cannot be empty')));
      return;
    }

    try {
      if (_staff == null) return;

      final input = StaffInput(
        firstName: _staff!.firstName,
        lastName: _staff!.lastName,
        mobileNumber: _staff!.mobileNumber,
        photoLink: _staff!.photoLink,
        staffId: _staff!.staffId,
        username: _staff!.username,
        password: _newPasswordController.text, // Setting new password
      );

      await _staffService.updateStaff(_staff!.id, input);

      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('Password updated successfully')),
        );
        _newPasswordController.clear();
        _confirmPasswordController.clear();
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('Failed to update password: $e')),
        );
      }
    }
  }

  Future<void> _logout() async {
    final syncService = SaleSyncService.maybeInstance;
    final queued =
        (syncService?.pendingCount ?? 0) + (syncService?.failedCount ?? 0);
    if (queued > 0) {
      final proceed = await showDialog<bool>(
        context: context,
        builder: (context) => AlertDialog(
          title: const Text('Unsynced sales'),
          content: Text(
            '$queued sale${queued == 1 ? '' : 's'} saved on this device '
            '${queued == 1 ? 'has' : 'have'} not synced yet. They will stay on '
            'this device and sync the next time the original staff member '
            'signs in. Sign out anyway?',
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(context, false),
              child: const Text('Cancel'),
            ),
            TextButton(
              onPressed: () => Navigator.pop(context, true),
              child: const Text('Sign out'),
            ),
          ],
        ),
      );
      if (proceed != true) return;
    }
    await _authService.deleteToken();
    SaleSyncService.maybeInstance?.handleSignedOut();
    if (mounted) {
      Navigator.of(context).pushReplacement(
        MaterialPageRoute(builder: (context) => const LoginPage()),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    return MainScaffold(
      appBar: AppBar(
        title: const Text('Profile'),
        actions: [
          IconButton(icon: const Icon(Icons.logout), onPressed: _logout),
        ],
      ),
      drawer: const AppDrawer(),
      body: _isLoading
          ? const Center(child: CircularProgressIndicator())
          : _errorMessage != null
          ? Center(child: Text('Error: $_errorMessage'))
          : SingleChildScrollView(
              padding: const EdgeInsets.all(16.0),
              child: Column(
                children: [
                  // Profile Header
                  Center(
                    child: Column(
                      children: [
                        CircleAvatar(
                          radius: 50,
                          backgroundColor: const Color(
                            0xFF7EBCE7,
                          ), // Secondary color for avatar
                          backgroundImage:
                              _staff?.photoLink != null &&
                                  _staff!.photoLink.isNotEmpty
                              ? NetworkImage('$baseUrl${_staff!.photoLink}')
                              : null,
                          child:
                              _staff?.photoLink == null ||
                                  _staff!.photoLink.isEmpty
                              ? Text(
                                  _staff!.firstName[0].toUpperCase(),
                                  style: const TextStyle(
                                    fontSize: 40,
                                    color: Color(
                                      0xFF0D1F40,
                                    ), // Dark Navy text on light avatar
                                  ),
                                )
                              : null,
                        ),
                        const SizedBox(height: 16),
                        Text(
                          '${_staff!.firstName} ${_staff!.lastName}',
                          style: Theme.of(context).textTheme.headlineSmall
                              ?.copyWith(
                                fontWeight: FontWeight.bold,
                                color: const Color(0xFF0D1F40),
                              ),
                        ),
                        Text(
                          '@${_staff!.username}',
                          style: Theme.of(context).textTheme.bodyMedium
                              ?.copyWith(color: Colors.grey[600]),
                        ),
                        Text(
                          'ID: ${_staff!.staffId}',
                          style: Theme.of(context).textTheme.bodySmall
                              ?.copyWith(color: Colors.grey[500]),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 32),

                  // Details Card
                  ContentCard(
                    child: ListTileTheme(
                      iconColor: const Color(0xFF7EBCE7),
                      child: Column(
                        children: [
                          ListTile(
                            leading: const Icon(Icons.phone),
                            title: const Text('Mobile Number'),
                            subtitle: Text(_staff!.mobileNumber),
                          ),
                          // Add more fields if available
                        ],
                      ),
                    ),
                  ),

                  const SizedBox(height: 32),

                  // Receipt printing settings
                  Text(
                    'Receipt Printing',
                    style: Theme.of(context).textTheme.titleLarge?.copyWith(
                      fontWeight: FontWeight.bold,
                      color: const Color(0xFF0D1F40),
                    ),
                  ),
                  const SizedBox(height: 16),
                  ContentCard(
                    child: SwitchListTile(
                      contentPadding: EdgeInsets.zero,
                      secondary: const Icon(
                        Icons.print,
                        color: Color(0xFF7EBCE7),
                      ),
                      title: const Text('Print after each sale'),
                      subtitle: const Text(
                        'Opens the print dialog with the receipt as soon as a sale is completed.',
                      ),
                      value: _autoPrintAfterSale,
                      onChanged: _setAutoPrint,
                    ),
                  ),

                  const SizedBox(height: 32),
                  const Divider(),
                  const SizedBox(height: 16),

                  // Change Password Section
                  Text(
                    'Change Password',
                    style: Theme.of(context).textTheme.titleLarge?.copyWith(
                      fontWeight: FontWeight.bold,
                      color: const Color(0xFF0D1F40),
                    ),
                  ),
                  const SizedBox(height: 16),
                  ContentCard(
                    child: Column(
                      children: [
                        TextField(
                          controller: _newPasswordController,
                          decoration: const InputDecoration(
                            labelText: 'New Password',
                          ),
                          obscureText: true,
                        ),
                        const SizedBox(height: 16),
                        TextField(
                          controller: _confirmPasswordController,
                          decoration: const InputDecoration(
                            labelText: 'Confirm Password',
                          ),
                          obscureText: true,
                        ),
                        const SizedBox(height: 16),
                        SizedBox(
                          width: double.infinity,
                          child: ElevatedButton(
                            onPressed: _updatePassword,
                            child: const Text('Update Password'),
                          ),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
    );
  }
}
