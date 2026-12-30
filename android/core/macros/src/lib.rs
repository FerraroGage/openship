//! `#[tauri::command]` and `generate_handler!` for the phone. A command can then be called with its name and JSON.
use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{parse::Parser, parse_macro_input, punctuated::Punctuated, FnArg, ItemFn, Pat, Path, ReturnType, Token, Type};

/// The screens write `itemId` for `item_id`, as Tauri has it.
fn camel(name: &str) -> String {
    let mut out = String::new();
    let mut up = false;
    for c in name.trim_start_matches('_').chars() {
        match c {
            '_' => up = true,
            c if up => {
                out.extend(c.to_uppercase());
                up = false;
            }
            c => out.push(c),
        }
    }
    out
}

fn last(t: &Type) -> String {
    match t {
        Type::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()).unwrap_or_default(),
        _ => String::new(),
    }
}

#[proc_macro_attribute]
pub fn command(_: TokenStream, item: TokenStream) -> TokenStream {
    let f = parse_macro_input!(item as ItemFn);
    let (name, call) = (&f.sig.ident, format_ident!("__call_{}", f.sig.ident));
    let args = f.sig.inputs.iter().map(|a| {
        let FnArg::Typed(a) = a else { panic!("a command has no self") };
        let Pat::Ident(n) = &*a.pat else { panic!("a command's argument needs a name") };
        match last(&a.ty).as_str() {
            "AppHandle" => quote!(app.clone()),
            "St" | "State" => quote!(::tauri::Manager::state(app)),
            _ => {
                let key = camel(&n.ident.to_string());
                quote!(::tauri::arg(args, #key)?)
            }
        }
    });
    let fails = matches!(&f.sig.output, ReturnType::Type(_, t) if matches!(last(t).as_str(), "Out" | "Result"));
    let end = if fails { quote!(::tauri::json(out?)) } else { quote!(::tauri::json(out)) };
    quote! {
        #f
        #[doc(hidden)]
        #[allow(clippy::let_unit_value, unused_variables)]
        pub(crate) fn #call(app: &::tauri::AppHandle, args: &::tauri::Value) -> ::std::result::Result<::tauri::Value, String> {
            let out = #name(#(#args),*);
            #end
        }
    }
    .into()
}

#[proc_macro]
pub fn generate_handler(all: TokenStream) -> TokenStream {
    let all = Punctuated::<Path, Token![,]>::parse_terminated.parse(all).expect("a list of commands");
    // Written in a macro of its own, so that a command is looked for where the list stands.
    let arms = all.iter().map(|p| {
        let mut to = p.clone();
        let l = to.segments.last_mut().unwrap();
        let name = l.ident.to_string();
        l.ident = format_ident!("__call_{}", l.ident);
        quote!(#name => Some(#to(app, args)))
    });
    quote! {
        |app: &::tauri::AppHandle, name: &str, args: &::tauri::Value| -> Option<::std::result::Result<::tauri::Value, String>> {
            match name { #(#arms,)* _ => None }
        }
    }
    .into()
}
