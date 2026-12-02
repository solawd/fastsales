class Customer {
  final String id;
  final String firstName;
  final String lastName;
  final String? middleName;
  final String mobileNumber;
  final String email;
  final String dateOfBirth;
  final List<CustomerDetails> details;

  Customer({
    required this.id,
    required this.firstName,
    required this.lastName,
    this.middleName,
    required this.mobileNumber,
    required this.email,
    required this.dateOfBirth,
    required this.details,
  });

  factory Customer.fromJson(Map<String, dynamic> json) {
    return Customer(
      id: json['id'] ?? '',
      firstName: json['first_name'] ?? '',
      lastName: json['last_name'] ?? '',
      middleName: json['middle_name'],
      mobileNumber: json['mobile_number'] ?? '',
      email: json['email'] ?? '',
      dateOfBirth: json['date_of_birth'] ?? '',
      details:
          (json['details'] as List?)
              ?.map((e) => CustomerDetails.fromJson(e))
              .toList() ??
          [],
    );
  }

  Map<String, dynamic> toJson() {
    return {
      'id': id,
      'first_name': firstName,
      'last_name': lastName,
      'middle_name': middleName,
      'mobile_number': mobileNumber,
      'email': email,
      'date_of_birth': dateOfBirth,
      'details': details.map((e) => e.toJson()).toList(),
    };
  }
}

class CustomerInput {
  final String firstName;
  final String lastName;
  final String? middleName;
  final String mobileNumber;
  final String email;
  final String dateOfBirth;
  final List<CustomerDetailsInput> details;

  CustomerInput({
    required this.firstName,
    required this.lastName,
    this.middleName,
    required this.mobileNumber,
    required this.email,
    required this.dateOfBirth,
    required this.details,
  });

  Map<String, dynamic> toJson() {
    return {
      'first_name': firstName,
      'last_name': lastName,
      'middle_name': middleName,
      'mobile_number': mobileNumber,
      'email': email,
      'date_of_birth': dateOfBirth,
      'details': details.map((e) => e.toJson()).toList(),
    };
  }
}

class CustomerDetails {
  final String customerId;
  final String detailName;
  final String detailValue;

  CustomerDetails({
    required this.customerId,
    required this.detailName,
    required this.detailValue,
  });

  factory CustomerDetails.fromJson(Map<String, dynamic> json) {
    return CustomerDetails(
      customerId: json['customer_id'] ?? '',
      detailName: json['detail_name'] ?? '',
      detailValue: json['detail_value'] ?? '',
    );
  }

  Map<String, dynamic> toJson() {
    return {
      'customer_id': customerId,
      'detail_name': detailName,
      'detail_value': detailValue,
    };
  }
}

class CustomerDetailsInput {
  final String detailName;
  final String detailValue;

  CustomerDetailsInput({required this.detailName, required this.detailValue});

  Map<String, dynamic> toJson() {
    return {'detail_name': detailName, 'detail_value': detailValue};
  }
}
