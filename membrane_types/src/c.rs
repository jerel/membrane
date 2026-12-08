use crate::{rust::flatten_types, Input};

pub struct CHeaderTypes(Vec<String>);

impl std::convert::TryFrom<&Vec<Input>> for CHeaderTypes {
  type Error = syn::Error;

  fn try_from(inputs: &Vec<Input>) -> Result<Self, Self::Error> {
    let mut stream = vec![];

    for input in inputs {
      stream.push(format!(
        "{c_type}{variable}",
        c_type = c_type(
          &flatten_types(&input.ty, vec![])?
            .iter()
            .map(|x| x.as_str())
            .collect::<Vec<&str>>(),
          &input.ty
        )?,
        variable = header_name(&input.variable),
      ))
    }

    Ok(Self(stream))
  }
}

impl From<CHeaderTypes> for Vec<String> {
  fn from(types: CHeaderTypes) -> Self {
    types.0
  }
}

// Rust allows identifiers such as `auto` that are keywords in C and make the header unparsable.
// The parameter name in a header has no effect on the ABI so we can safely rename it.
const C_KEYWORDS: &[&str] = &[
  "auto", "bool", "break", "case", "char", "const", "continue", "default", "do", "double", "else",
  "enum", "extern", "float", "for", "goto", "if", "inline", "int", "long", "register", "restrict",
  "return", "short", "signed", "sizeof", "static", "struct", "switch", "typedef", "union",
  "unsigned", "void", "volatile", "while",
];

fn header_name(name: &str) -> String {
  if C_KEYWORDS.contains(&name) {
    format!("{name}_")
  } else {
    name.to_string()
  }
}

fn c_type(ty: &[&str], type_: &syn::Type) -> syn::Result<String> {
  let type_ = match ty[..] {
    ["String"] => "const char *",
    ["i64"] => "const int64_t ",
    ["f64"] => "const double ",
    ["bool"] => "const uint8_t ",
    ["Vec", ..] => "const uint8_t *",
    [serialized, ..] if serialized != "Option" => "const uint8_t *",
    ["Option", "String"] => "const char *",
    ["Option", "i64"] => "const int64_t *",
    ["Option", "f64"] => "const double *",
    ["Option", "bool"] => "const uint8_t *",
    ["Option", ..] => "const uint8_t *",
    _ => {
      return Err(syn::Error::new_spanned(
        type_,
        "not a supported argument type for Dart interop",
      ))
    }
  }
  .to_string();

  Ok(type_)
}

#[cfg(test)]
mod tests {
  use super::header_name;

  #[test]
  fn c_keywords_are_renamed_in_headers() {
    assert_eq!(header_name("auto"), "auto_");
    assert_eq!(header_name("char"), "char_");
    assert_eq!(header_name("bool"), "bool_");
    assert_eq!(header_name("target"), "target");
    assert_eq!(header_name("auto_mode"), "auto_mode");
  }
}
