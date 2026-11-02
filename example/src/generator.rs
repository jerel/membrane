fn main() {
  // Make sure the lib.rs doesn't get optimized away during our generator compilation pass.
  // This line isn't necessary >= Rust 1.62 or when using the `cargo run -- target/debug/libexample.so` approach.
  example::load();

  let cdylib_path: String = std::env::args().skip(1).take(1).collect();

  let mut project = if cdylib_path.is_empty() {
    membrane::Membrane::new()
  } else {
    membrane::Membrane::new_from_cdylib(&cdylib_path)
  };

  // `MEMBRANE_NATIVE_ASSETS=1 cargo run` generates `@Native` bindings that are resolved through
  // the code asset which `hook/build.dart` registers, instead of `DynamicLibrary.open`.
  let native_assets = std::env::var("MEMBRANE_NATIVE_ASSETS").is_ok();
  if native_assets {
    let mut dart_config = membrane::DartConfig::default();
    dart_config.native_assets(NATIVE_ASSET_ID);
    project.dart_config(dart_config);
  }

  project
    .timeout(200)
    .package_destination_dir("../dart_example")
    .package_name("dart_example")
    .using_lib("libexample")
    .create_pub_package()
    .write_api()
    .write_c_headers()
    .write_bindings();

  let _ = std::fs::create_dir_all("../dart_example/bin");
  let _ = std::fs::write("../dart_example/bin/dart_example.dart", RUNNABLE_EXAMPLE);

  if native_assets {
    let _ = std::fs::create_dir_all("../dart_example/hook");
    let _ = std::fs::write("../dart_example/hook/build.dart", BUILD_HOOK);
  } else {
    // a leftover hook would fail to resolve its imports without the native assets dependencies
    let _ = std::fs::remove_dir_all("../dart_example/hook");
  }
}

static NATIVE_ASSET_ID: &str = "package:dart_example/src/ffi_bindings.dart";

// Registers the cdylib built by cargo as the code asset that the `@Native` bindings resolve to.
// Set `MEMBRANE_EXAMPLE_LIB` to use a library at a different path.
static BUILD_HOOK: &str = r#"import 'dart:io';

import 'package:code_assets/code_assets.dart';
import 'package:hooks/hooks.dart';

void main(List<String> args) async {
  await build(args, (input, output) async {
    if (!input.config.buildCodeAssets) return;

    final lib = Uri.file(Platform.environment['MEMBRANE_EXAMPLE_LIB'] ??
        input.packageRoot.resolve('../example/target/debug/libexample.so').toFilePath());

    output.assets.code.add(CodeAsset(
      package: input.packageName,
      name: 'src/ffi_bindings.dart',
      linkMode: DynamicLoadingBundled(),
      file: lib,
    ));
    output.dependencies.add(lib);
  });
}
"#;

static RUNNABLE_EXAMPLE: &str = r#"
import 'package:dart_example/accounts.dart';
import 'package:logging/logging.dart';

void main(List<String> arguments) async {
  Logger.root.level = Level.ALL;
  Logger.root.onRecord.listen((event) {
    print(event);
  });

  Logger('example').info('Starting dart_example application');

  var accounts = AccountsApi();
  var one = await accounts.contact(userId: "1");
  print('Item: ' + one.toString());
  var updated = await accounts.updateContact(
      id: "1",
      contact: Contact(id: 1, fullName: "Alice Smith", status: Status.pending),
      sendEmail: true);
  print('Updated: ' + updated.toString());

  try {
    await accounts.deleteContact(id: "1");
  } on AccountsApiError catch (err) {
    print(err);
  }

  accounts.contacts().take(1).forEach((contact) {
    print('Stream item: ' + contact.toString());
  });
}
"#;
