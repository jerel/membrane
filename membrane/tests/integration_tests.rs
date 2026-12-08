mod test_utils;

mod test {
  use super::test_utils::*;
  use pretty_assertions::assert_eq;

  use membrane::{DartConfig, Membrane};
  use serial_test::serial;
  use std::{
    env,
    fs::{read_to_string, remove_dir_all},
    path::PathBuf,
  };

  #[test]
  #[serial]
  #[cfg(feature = "c-example")]
  fn test_c_project() {
    let path = dart_example_path();

    // reference the example lib so it doesn't get optimized away
    let _ = example::load();

    Membrane::new()
      .timeout(200)
      .package_destination_dir(&path)
      .using_lib("libexample")
      .create_pub_package()
      .write_api()
      .write_c_headers()
      .write_bindings();

    build_lib(&path.to_path_buf(), &mut vec!["--features", "c-example"]);
    run_dart(&path.to_path_buf(), vec!["pub", "add", "test"], false);

    run_dart(
      &path.to_path_buf(),
      vec![
        "test",
        "test/threading_c_test.dart",
        "test/render_c_test.dart",
      ],
      true,
    );
  }

  #[test]
  #[serial]
  fn base_project() {
    let path = dart_example_path();

    // reference the example lib so it doesn't get optimized away
    example::load();

    Membrane::new()
      .timeout(200)
      .package_destination_dir(&path)
      .using_lib("libexample")
      .create_pub_package()
      .write_api()
      .write_c_headers()
      .write_bindings();

    let api = read_to_string(path.join("lib/src").join("accounts_ffi.dart")).unwrap();
    assert!(api.contains("@immutable\nclass AccountsApi {"));
    assert_contains_part(
      &api,
      "///
/// This is a docblock that was written in Rust and
/// will be added to the generated Dart code.
///
Future<Contact> contact({required String userId}) async {",
    );

    // the default loader opens the library by name and does not use native assets
    let loader = read_to_string(path.join("lib/src/membrane_loader_ffi.dart")).unwrap();
    assert!(loader.contains("DynamicLibrary.open('libexample.so')"));
    assert!(!loader.contains("@Native"));
    assert!(api.contains("final _bindings = loader.bindings;"));
    assert!(!api.contains("ensureLoaded"));
    assert!(!read_to_string(path.join("ffigen.yaml"))
      .unwrap()
      .contains("ffi-native"));

    let web_api = read_to_string(path.join("lib/src").join("accounts_web.dart")).unwrap();
    assert!(web_api.contains("@immutable\nclass AccountsApi {"));
    assert_contains_part(
      &web_api,
      "///
/// This is a docblock that was written in Rust and
/// will be added to the generated Dart code.
///
Future<Contact> contact({required String userId}) async {",
    );

    let dart_type = read_to_string(
      path
        .join("lib")
        .join("src")
        .join("accounts")
        .join("contact.dart"),
    )
    .unwrap();

    assert_contains_part(
      &dart_type,
      r#"
@immutable
class Contact {
  const Contact({
    required this.id,
    required this.fullName,
    required this.status,
  });"#,
    );

    let headers = read_to_string(
      path
        .join("lib")
        .join("src")
        .join("accounts")
        .join("accounts.h"),
    )
    .unwrap();

    assert_contains_part(
      &headers,
      "MembraneResponse membrane_accounts_contact(int64_t port, const char *user_id);",
    );

    // verify that borrowed types are no longer created in the borrowing namespace
    assert!(path.join("lib/src/locations/location.dart").exists());
    assert!(path.join("lib/src/accounts/contact.dart").exists());
    assert!(path.join("lib/src/accounts/status.dart").exists());
    assert!(path.join("lib/src/accounts/filter.dart").exists());
    assert!(path.join("lib/src/accounts/match.dart").exists());
    assert!(path.join("lib/src/common/shared_type.dart").exists());
    assert!(!path.join("lib/src/orgs/location.dart").exists());
    assert!(!path.join("lib/src/orgs/contact.dart").exists());
    assert!(!path.join("lib/src/orgs/status.dart").exists());
    assert!(!path.join("lib/src/orgs/filter.dart").exists());
    assert!(!path.join("lib/src/orgs/match.dart").exists());
    assert!(!path.join("lib/src/orgs/shared_type.dart").exists());

    let imports =
      read_to_string(path.join("lib").join("src").join("orgs").join("orgs.dart")).unwrap();

    assert_contains_part(
      &imports,
      "import '../accounts/accounts.dart' show Contact, Filter, Match, Reports, Status, StatusExtension;
import '../common/common.dart' show Arg, Error, Mixed, SharedType, VecWrapper;
import '../locations/locations.dart' show GDPR, Location;
",
    );

    build_lib(&path.to_path_buf(), &mut vec![]);
    run_dart(&path.to_path_buf(), vec!["pub", "add", "test"], false);
    run_dart(
      &path.to_path_buf(),
      vec!["test", "test/main_test.dart"],
      true,
    );
  }

  #[test]
  #[serial]
  fn test_class_enums() {
    let path = dart_example_path();

    // reference the example lib so it doesn't get optimized away
    example::load();

    Membrane::new()
      .with_c_style_enums(false)
      .package_destination_dir(&path)
      .using_lib("libexample")
      .create_pub_package()
      .write_api()
      .write_c_headers()
      .write_bindings();

    build_lib(&path.to_path_buf(), &mut vec![]);
    run_dart(&path.to_path_buf(), vec!["pub", "add", "test"], false);
    run_dart(
      &path.to_path_buf(),
      vec!["test", "test/enum_test.dart"],
      true,
    );
  }

  #[test]
  #[serial]
  fn base_project_loading_cdylib() {
    let path = dart_example_path();

    build_lib(&path.to_path_buf(), &mut vec![]);

    let lib = if cfg!(target_os = "macos") {
      "libexample.dylib"
    } else {
      "libexample.so"
    };

    Membrane::new_from_cdylib(&path.join(lib))
      .timeout(200)
      .package_destination_dir(&path)
      .using_lib("libexample")
      .create_pub_package()
      .write_api()
      .write_c_headers()
      .write_bindings();

    run_dart(&path.to_path_buf(), vec!["pub", "add", "test"], false);
    run_dart(
      &path.to_path_buf(),
      vec!["test", "test/main_test.dart"],
      true,
    );
  }

  // removes the build hook even if the test fails because a stale hook would
  // break the other tests which generate a pubspec without the hook dependencies
  struct HookCleanup(PathBuf);

  impl Drop for HookCleanup {
    fn drop(&mut self) {
      let _ = remove_dir_all(self.0.join("hook"));
    }
  }

  #[test]
  #[serial]
  fn native_assets_project() {
    let path = dart_example_path();
    let _cleanup = HookCleanup(path.clone());

    // reference the example lib so it doesn't get optimized away
    example::load();

    let mut dart_config = DartConfig::default();
    dart_config.native_assets("package:dart_example/src/ffi_bindings.dart");

    Membrane::new()
      .timeout(200)
      .package_destination_dir(&path)
      .using_lib("libexample")
      .dart_config(dart_config)
      .create_pub_package()
      .write_api()
      .write_c_headers()
      .write_bindings();

    let ffigen = read_to_string(path.join("ffigen.yaml")).unwrap();
    assert_contains_part(
      &ffigen,
      "ffi-native:
  asset-id: 'package:dart_example/src/ffi_bindings.dart'",
    );

    // ffigen generates top level @Native functions rather than a class that wraps a DynamicLibrary
    let bindings = read_to_string(path.join("lib/src/ffi_bindings.dart")).unwrap();
    assert!(bindings.contains("@ffi.DefaultAsset('package:dart_example/src/ffi_bindings.dart')"));
    assert!(bindings.contains("@ffi.Native<"));
    assert!(!bindings.contains("class NativeLibrary"));

    let loader = read_to_string(path.join("lib/src/membrane_loader_ffi.dart")).unwrap();
    assert!(!loader.contains("DynamicLibrary"));
    assert_contains_part(&loader, "symbol: 'store_dart_post_cobject',");
    assert_contains_part(
      &loader,
      "assetId: 'package:dart_example/src/ffi_bindings.dart',",
    );
    assert_contains_part(&loader, "void ensureLoaded() {");
    // a bundle built for the wrong platform logs the command that fixes it
    assert_contains_part(&loader, "'No asset with id'");
    assert_contains_part(&loader, "flutter build bundle --target-platform $target");

    // the call sites are the same as in the default mode but the library is imported as `_bindings`
    let api = read_to_string(path.join("lib/src").join("accounts_ffi.dart")).unwrap();
    assert!(api.contains("import './ffi_bindings.dart' as _bindings;"));
    assert!(!api.contains("loader.bindings"));
    assert_contains_part(&api, "loader.ensureLoaded();");
    assert_contains_part(&api, "_bindings.membrane_accounts_contact(");

    let pubspec = read_to_string(path.join("pubspec.yaml")).unwrap();
    assert!(pubspec.contains("  hooks: "));
    assert!(pubspec.contains("  code_assets: "));

    // the hook registers the library by name so that the system loader (and `LD_LIBRARY_PATH`) finds it
    let hook = read_to_string(path.join("hook/build.dart")).unwrap();
    assert_contains_part(
      &hook,
      "OS.linux || OS.android => DynamicLoadingSystem(Uri.file('libexample.so')),",
    );
    assert_contains_part(
      &hook,
      "OS.macOS => DynamicLoadingSystem(Uri.file('libexample.dylib')),",
    );
    assert_contains_part(&hook, "name: 'src/ffi_bindings.dart',");
    assert_contains_part(&hook, "package: input.packageName,");

    build_lib(&path.to_path_buf(), &mut vec![]);
    run_dart(
      &path.to_path_buf(),
      vec!["pub", "add", "--dev", "test"],
      false,
    );
    run_dart(
      &path.to_path_buf(),
      vec!["test", "test/main_test.dart"],
      true,
    );
  }

  #[test]
  #[serial]
  fn native_assets_id_must_use_the_package_name() {
    let path = dart_example_path();

    // reference the example lib so it doesn't get optimized away
    example::load();

    let mut dart_config = DartConfig::default();
    dart_config.native_assets("package:other_package/src/ffi_bindings.dart");

    let mut membrane = Membrane::new();
    membrane
      .package_destination_dir(&path)
      .using_lib("libexample")
      .dart_config(dart_config)
      .create_pub_package()
      .write_api();

    assert_eq!(
      membrane.drain_errors(),
      vec!["the native asset id `package:other_package/src/ffi_bindings.dart` must use the name of the generated package (`dart_example`) as its package"]
    );
  }

  fn dart_example_path() -> PathBuf {
    PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
      .join("..")
      .join("dart_example")
  }
}
