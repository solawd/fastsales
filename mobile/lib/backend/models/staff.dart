class Staff {
  final String id;
  final String firstName;
  final String lastName;
  final String mobileNumber;
  final String photoLink;
  final String staffId;
  final String username;
  final String? passwordHash;

  Staff({
    required this.id,
    required this.firstName,
    required this.lastName,
    required this.mobileNumber,
    required this.photoLink,
    required this.staffId,
    required this.username,
    required this.passwordHash,
  });

  factory Staff.fromJson(Map<String, dynamic> json) {
    return Staff(
      id: json['id'] ?? '',
      firstName: json['first_name'] ?? '',
      lastName: json['last_name'] ?? '',
      mobileNumber: json['mobile_number'] ?? '',
      photoLink: json['photo_link'] ?? '',
      staffId: json['staff_id'] ?? '',
      username: json['username'] ?? '',
      passwordHash: json['password_hash'],
    );
  }

  Map<String, dynamic> toJson() {
    return {
      'id': id,
      'first_name': firstName,
      'last_name': lastName,
      'mobile_number': mobileNumber,
      'photo_link': photoLink,
      'staff_id': staffId,
      'username': username,
      'password_hash': passwordHash,
    };
  }
}

class StaffInput {
  final String firstName;
  final String lastName;
  final String mobileNumber;
  final String photoLink;
  final String staffId;
  final String username;
  final String? password;

  StaffInput({
    required this.firstName,
    required this.lastName,
    required this.mobileNumber,
    required this.photoLink,
    required this.staffId,
    required this.username,
    this.password,
  });

  Map<String, dynamic> toJson() {
    return {
      'first_name': firstName,
      'last_name': lastName,
      'mobile_number': mobileNumber,
      'photo_link': photoLink,
      'staff_id': staffId,
      'username': username,
      'password': password,
    };
  }
}
