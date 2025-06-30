use std::path::{Path, PathBuf};

use heck::ToUpperCamelCase;
use proc_macro::TokenStream;
use quote::{quote, quote_spanned};
use serde::Deserialize;
use syn::{parse::Parse, parse_macro_input, Ident, LitStr, Token, TypePath};

/// arguments for the theme generator macro
pub struct ThemeArgs {
    name: TypePath,
    path: LitStr,
}

impl Parse for ThemeArgs {
    fn parse(input: syn::parse::ParseStream) -> syn::Result<Self> {
        let name = input.parse()?;
        input.parse::<Token![:]>()?;
        let path = input.parse()?;
        Ok(Self { name, path })
    }
}

/// dummy struct to check for valid toml theme files
#[derive(Debug, Deserialize)]
struct ThemeInfo {
    name: String,
}

/// scans the given folder for toml files with a "name" key
fn get_themes(path: &Path) -> Vec<(String, PathBuf)> {
    let files = std::fs::read_dir(path).ok();
    if let Some(contents) = files {
        contents
            .filter_map(|entry| {
                let theme_path = PathBuf::from(entry.ok()?.path().canonicalize().ok()?);
                let theme: ThemeInfo =
                    toml::from_str(&std::fs::read_to_string(&theme_path).ok()?).ok()?;
                Some((theme.name, theme_path))
            })
            .collect()
    } else {
        Vec::new()
    }
}

/// actual implementation of [super::make_themes]
pub fn build(input: TokenStream) -> TokenStream {
    let ThemeArgs { name, path } = parse_macro_input!(input as ThemeArgs);

    let mut dir = project_root::get_project_root().unwrap();
    dir.extend(PathBuf::from(path.value()).iter());
    let themes = get_themes(&dir);
    let num = themes.len();

    let names = themes.iter().map(|(name, _)| name).collect::<Vec<_>>();
    let paths = themes
        .iter()
        .map(|(_, path)| path.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let variant_tok = names
        .iter()
        .map(|name| Ident::new(&name.to_upper_camel_case(), path.span()))
        .collect::<Vec<_>>();
    let indices = (0..names.len()).collect::<Vec<_>>();

    let struct_def = quote! {
        #[derive(Debug, Clone, Copy, Serialize, Deserialize)]
        pub enum #name {
            #( #variant_tok, )*
        }
    };

    let num_impl = quote_spanned! { path.span() =>
        fn num_options() -> usize {
            #num
        }
    };

    let to_idx_impl = quote_spanned! { path.span() =>
        fn to_idx(&self) -> usize {
            match self {
                #(Self::#variant_tok => #indices,)*
            }
        }
    };

    let from_idx_impl = quote_spanned! { path.span() =>
        fn from_idx(idx: usize) -> Self {
            match idx {
                #(#indices => Self::#variant_tok,)*
                _ => unreachable!(),
            }
        }
    };

    let to_str_impl = quote_spanned! { path.span() =>
        fn name(&self) -> &'static str {
            match self {
                #(Self::#variant_tok => #names,)*
            }
        }
    };

    let data_impl = quote_spanned! { path.span() =>
        fn data(&self) -> &'static str {
            match self {
                #(Self::#variant_tok => include_str!(#paths),)*
            }
        }
    };

    let trait_impl = quote! {
        impl BuiltinTheme for #name {
            #num_impl
            #to_idx_impl
            #from_idx_impl
            #to_str_impl
            #data_impl
        }
    };

    quote! {
        #struct_def
        #trait_impl
    }
    .into()
}
