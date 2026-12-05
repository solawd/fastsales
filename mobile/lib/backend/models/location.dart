enum LocationType {
  shop,
  warehouse;

  String get label => this == LocationType.shop ? 'Shop' : 'Warehouse';

  static LocationType fromJson(String? value) {
    return value == 'warehouse' ? LocationType.warehouse : LocationType.shop;
  }

  String toJson() => this == LocationType.warehouse ? 'warehouse' : 'shop';
}

class Location {
  final String id;
  final String name;
  final String code;
  final LocationType locationType;
  final String address;
  final bool isActive;

  const Location({
    required this.id,
    required this.name,
    required this.code,
    required this.locationType,
    required this.address,
    required this.isActive,
  });

  factory Location.fromJson(Map<String, dynamic> json) {
    return Location(
      id: json['id'] ?? '',
      name: json['name'] ?? '',
      code: json['code'] ?? '',
      locationType: LocationType.fromJson(json['location_type']),
      address: json['address'] ?? '',
      isActive: json['is_active'] ?? true,
    );
  }

  Map<String, dynamic> toJson() => {
    'id': id,
    'name': name,
    'code': code,
    'location_type': locationType.toJson(),
    'address': address,
    'is_active': isActive,
  };
}
