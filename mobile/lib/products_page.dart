import 'package:flutter/material.dart';

import 'auth_service.dart';
import 'backend/models/product.dart';
import 'backend/services/product_service.dart';
import 'widgets/app_drawer.dart';
import 'widgets/common_widgets.dart';

class ProductsPage extends StatefulWidget {
  const ProductsPage({super.key});

  @override
  State<ProductsPage> createState() => _ProductsPageState();
}

class _ProductsPageState extends State<ProductsPage> {
  final _productService = ProductService();
  final _searchController = TextEditingController();

  List<Product> _products = [];
  bool _isLoading = true;
  String? _errorMessage;
  int _currentPage = 1;

  static const int _pageSize = 20;

  @override
  void initState() {
    super.initState();
    _loadProducts();
  }

  Future<void> _loadProducts() async {
    setState(() {
      _isLoading = true;
      _errorMessage = null;
    });

    try {
      final products = await _productService.getProducts(
        page: _currentPage,
        limit: _pageSize,
        search: _searchController.text.isNotEmpty
            ? _searchController.text
            : null,
      );

      if (mounted) {
        setState(() {
          _products = products;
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

  void _onSearch() {
    setState(() {
      _currentPage = 1; // Reset to first page on new search
    });
    _loadProducts();
  }

  void _nextPage() {
    setState(() {
      _currentPage++;
    });
    _loadProducts();
  }

  void _previousPage() {
    if (_currentPage > 1) {
      setState(() {
        _currentPage--;
      });
      _loadProducts();
    }
  }

  @override
  Widget build(BuildContext context) {
    return MainScaffold(
      appBar: AppBar(title: const Text('Products')),
      drawer: const AppDrawer(),
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.all(16.0),
            child: Row(
              children: [
                Expanded(
                  child: ContentCard(
                    margin: EdgeInsets.zero,
                    child: TextField(
                      controller: _searchController,
                      decoration: const InputDecoration(
                        labelText: 'Search Products',
                        border: InputBorder.none,
                        prefixIcon: Icon(Icons.search),
                        contentPadding: EdgeInsets.zero,
                      ),
                      onSubmitted: (_) => _onSearch(),
                    ),
                  ),
                ),
                const SizedBox(width: 16),
                ElevatedButton(
                  onPressed: _onSearch,
                  child: const Text('Search'),
                ),
              ],
            ),
          ),
          Expanded(
            child: _isLoading
                ? const Center(child: CircularProgressIndicator())
                : _errorMessage != null
                ? Center(child: Text('Error: $_errorMessage'))
                : _products.isEmpty
                ? const Center(child: Text('No products found.'))
                : ListView.separated(
                    padding: const EdgeInsets.all(16.0),
                    itemCount: _products.length,
                    separatorBuilder: (context, index) =>
                        const SizedBox(height: 12),
                    itemBuilder: (context, index) {
                      final product = _products[index];
                      return ContentCard(
                        margin: EdgeInsets.zero,
                        padding: EdgeInsets.zero,
                        child: ListTile(
                          contentPadding: const EdgeInsets.all(16.0),
                          leading: CircleAvatar(
                            backgroundColor: const Color(0xFF7EBCE7),
                            foregroundColor: const Color(0xFF0D1F40),
                            child: Text(
                              product.name.isNotEmpty
                                  ? product.name[0].toUpperCase()
                                  : '?',
                            ),
                          ),
                          title: Text(
                            product.name,
                            style: const TextStyle(fontWeight: FontWeight.bold),
                          ),
                          subtitle: Text(
                            '${product.description}\nStock: ${product.stock} | ${AuthService.currencySymbol} ${product.priceCents / 100}',
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                          ),
                          isThreeLine: true,
                          trailing: const Icon(
                            Icons.arrow_forward_ios,
                            size: 16,
                          ),
                          onTap: () => _showProductDetails(context, product),
                        ),
                      );
                    },
                  ),
          ),
          Padding(
            padding: const EdgeInsets.symmetric(
              horizontal: 16.0,
              vertical: 8.0,
            ),
            child: Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                ElevatedButton(
                  onPressed: _currentPage > 1 && !_isLoading
                      ? _previousPage
                      : null,
                  style: ElevatedButton.styleFrom(
                    backgroundColor: Colors.white,
                    foregroundColor: const Color(0xFF0D1F40),
                  ),
                  child: const Text('Previous'),
                ),
                Text('Page $_currentPage'),
                ElevatedButton(
                  onPressed: (!_isLoading && _products.length == _pageSize)
                      ? _nextPage
                      : null,
                  style: ElevatedButton.styleFrom(
                    backgroundColor: Colors.white,
                    foregroundColor: const Color(0xFF0D1F40),
                  ),
                  child: const Text('Next'),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }

  void _showProductDetails(BuildContext context, Product product) {
    showDialog(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(product.name),
        content: SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: [
              Text('Description: ${product.description}'),
              const SizedBox(height: 8),
              Text(
                'Price: ${AuthService.currencySymbol}${product.priceCents / 100}',
              ),
              Text('Stock: ${product.stock}'),
              Text('Type: ${product.productType.name}'),
              const Divider(),
              const Text(
                'Details:',
                style: TextStyle(fontWeight: FontWeight.bold),
              ),
              if (product.details.isEmpty) const Text('No additional details.'),
              ...product.details.map(
                (d) => Padding(
                  padding: const EdgeInsets.only(top: 4.0),
                  child: Text('${d.detailName}: ${d.detailValue}'),
                ),
              ),
            ],
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: const Text('Close'),
          ),
        ],
      ),
    );
  }
}
