use proc_macro::TokenStream;

mod builtin_theme;

#[proc_macro]
/// Generates enum definitions and impl blocks for a theme, automatically registering files in the appropriate folder.
///
/// Input is of the form `<enum name> : <folder path>`, with the path being relative to the workspace root.
pub fn make_themes(input: TokenStream) -> TokenStream {
    builtin_theme::build(input)
}
