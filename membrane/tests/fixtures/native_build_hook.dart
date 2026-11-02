import 'dart:io';

import 'package:code_assets/code_assets.dart';
import 'package:hooks/hooks.dart';

// Registers the example cdylib (linked into the package root by the test) as the
// code asset that the generated `@Native` bindings resolve to.
void main(List<String> args) async {
  await build(args, (input, output) async {
    if (!input.config.buildCodeAssets) return;

    final name = Platform.isMacOS ? 'libexample.dylib' : 'libexample.so';
    final lib = input.packageRoot.resolve(name);

    output.assets.code.add(CodeAsset(
      package: input.packageName,
      name: 'src/ffi_bindings.dart',
      linkMode: DynamicLoadingBundled(),
      file: lib,
    ));
    output.dependencies.add(lib);
  });
}
