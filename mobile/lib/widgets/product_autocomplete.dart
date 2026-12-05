import 'package:flutter/material.dart';
import '../auth_service.dart';
import '../backend/models/product.dart';

class ProductAutocomplete extends StatelessWidget {
  final Future<List<Product>> Function(String) onSearch;
  final ValueChanged<Product> onSelected;

  /// Optional location-specific availability. Return null when unknown or for
  /// services; the product's global stock is used when this is not provided.
  final int? Function(Product)? stockFor;

  const ProductAutocomplete({
    super.key,
    required this.onSearch,
    required this.onSelected,
    this.stockFor,
  });

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        return Autocomplete<Product>(
          displayStringForOption: (product) => product.name,
          optionsBuilder: (TextEditingValue textEditingValue) async {
            if (textEditingValue.text.isEmpty) {
              return const Iterable<Product>.empty();
            }
            return await onSearch(textEditingValue.text);
          },
          onSelected: (Product selection) {
            onSelected(selection);
          },
          fieldViewBuilder:
              (
                BuildContext context,
                TextEditingController textEditingController,
                FocusNode focusNode,
                VoidCallback onFieldSubmitted,
              ) {
                return TextField(
                  controller: textEditingController,
                  focusNode: focusNode,
                  decoration: InputDecoration(
                    labelText: 'Search & Select Product',
                    hintText: 'Type to search...',
                    border: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(12),
                    ),
                    prefixIcon: const Icon(Icons.search),
                    suffixIcon: IconButton(
                      icon: const Icon(Icons.clear),
                      onPressed: () {
                        textEditingController.clear();
                      },
                    ),
                  ),
                  onSubmitted: (_) => onFieldSubmitted(),
                );
              },
          optionsViewBuilder:
              (
                BuildContext context,
                AutocompleteOnSelected<Product> onSelected,
                Iterable<Product> options,
              ) {
                return Align(
                  alignment: Alignment.topLeft,
                  child: Material(
                    elevation: 4.0,
                    borderRadius: BorderRadius.circular(12),
                    color: Colors.white,
                    child: Container(
                      width: constraints.maxWidth,
                      constraints: const BoxConstraints(maxHeight: 300),
                      child: ListView.builder(
                        padding: EdgeInsets.zero,
                        shrinkWrap: true,
                        itemCount: options.length,
                        itemBuilder: (BuildContext context, int index) {
                          final Product option = options.elementAt(index);
                          return ListTile(
                            title: Text(
                              option.name,
                              style: const TextStyle(
                                fontWeight: FontWeight.bold,
                              ),
                            ),
                            subtitle: Text(
                              '${option.description}\n${_stockLabel(option, stockFor)} | ${AuthService.currencySymbol} ${(option.priceCents / 100).toStringAsFixed(2)}',
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                            ),
                            isThreeLine: true,
                            onTap: () {
                              onSelected(option);
                            },
                          );
                        },
                      ),
                    ),
                  ),
                );
              },
        );
      },
    );
  }
}

String _stockLabel(Product product, int? Function(Product)? stockFor) {
  if (product.productType == ProductType.service) return 'Service';
  final available = stockFor?.call(product);
  if (available == null) return 'Stock: --';
  return 'Stock: $available';
}
