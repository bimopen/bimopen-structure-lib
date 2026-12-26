// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The interface file and the passages of the two sides are written from the sources of `structure-norm-api`: this test writes them
//! again and compares. When the API changes it fails, and leaves the new files in the folder that it names.

use bimopen_structure_norm_api::NORM_API_VERSION;
use quote::ToTokens;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use syn::{
    Attribute, Expr, Fields, FnArg, GenericArgument, Item, ItemEnum, ItemStruct, ItemTrait, Lit, Meta, Pat, PathArguments, ReturnType, TraitItem, Type,
    TypeParamBound,
};

const HEAD: &str = "// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>\n// SPDX-License-Identifier: AGPL-3.0-or-later\n";
const WRITTEN: &str = "Written by tests/interface.rs of structure-norm-api from the sources of that crate: not to be changed by hand.";

/// Not of the API: what the host lends.
const MATH: &str = "\
/// The elementary functions of the host: a module that takes them from here has the same bits as the code compiled in.
interface math {
  exp: func(x: f64) -> f64;
  exp-minus-one: func(x: f64) -> f64;
  exp2: func(x: f64) -> f64;
  ln: func(x: f64) -> f64;
  ln-one-plus: func(x: f64) -> f64;
  log2: func(x: f64) -> f64;
  log10: func(x: f64) -> f64;
  sin: func(x: f64) -> f64;
  cos: func(x: f64) -> f64;
  tan: func(x: f64) -> f64;
  asin: func(x: f64) -> f64;
  acos: func(x: f64) -> f64;
  atan: func(x: f64) -> f64;
  sinh: func(x: f64) -> f64;
  cosh: func(x: f64) -> f64;
  tanh: func(x: f64) -> f64;
  cube-root: func(x: f64) -> f64;
  power: func(x: f64, y: f64) -> f64;
  atan2: func(x: f64, y: f64) -> f64;
  hypot: func(x: f64, y: f64) -> f64;
}
";

const KEYWORDS: [&str; 41] = [
    "as",
    "async",
    "bool",
    "borrow",
    "char",
    "constructor",
    "enum",
    "export",
    "f32",
    "f64",
    "flags",
    "from",
    "func",
    "future",
    "import",
    "include",
    "interface",
    "list",
    "option",
    "own",
    "package",
    "record",
    "resource",
    "result",
    "s16",
    "s32",
    "s64",
    "s8",
    "static",
    "stream",
    "string",
    "tuple",
    "type",
    "u16",
    "u32",
    "u64",
    "u8",
    "use",
    "variant",
    "with",
    "world",
];

/// `SteelTStub` and `steel_t_stub` are both `steel-t-stub`; a word cannot start with a digit.
fn kebab(name: &str) -> String {
    let letters: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (index, letter) in letters.iter().enumerate() {
        if *letter == '_' {
            if !letters[index + 1].is_ascii_digit() {
                out.push('-');
            }
            continue;
        }
        let before = index.checked_sub(1).map(|index| letters[index]);
        let last_of_many = letters.get(index + 1).is_some_and(|next| next.is_lowercase());
        if letter.is_uppercase() && before.is_some_and(|before| before != '_' && (!before.is_uppercase() || last_of_many)) {
            out.push('-');
        }
        out.extend(letter.to_lowercase());
    }
    out
}

/// A name in the interface file.
fn escaped(name: &str) -> String {
    let name = kebab(name);
    if KEYWORDS.contains(&name.as_str()) { format!("%{name}") } else { name }
}

/// The names that the bindings of both sides make from those of the interface file.
fn camel(name: &str) -> String {
    kebab(name).split('-').map(|word| word[..1].to_uppercase() + &word[1..]).collect()
}

fn snake(name: &str) -> String {
    let name = kebab(name).replace('-', "_");
    if syn::parse_str::<syn::Ident>(&name).is_ok() { name } else { name + "_" }
}

fn docs(attributes: &[Attribute], indent: &str) -> String {
    let mut out = String::new();
    for attribute in attributes.iter().filter(|attribute| attribute.path().is_ident("doc")) {
        if let Meta::NameValue(pair) = &attribute.meta
            && let Expr::Lit(literal) = &pair.value
            && let Lit::Str(text) = &literal.lit
        {
            out += &format!("{indent}///{}\n", text.value());
        }
    }
    out
}

fn code(kind: &impl ToTokens) -> String {
    kind.to_token_stream().to_string().replace(" < ", "<").replace(" >", ">").replace("& ", "&").replace(" ; ", "; ").replace(" , ", ", ")
}

/// `T` of `Name<T>`.
fn inside(kind: &Type, name: &str) -> Option<Type> {
    let Type::Path(path) = kind else { return None };
    let last = path.path.segments.last()?;
    let PathArguments::AngleBracketed(arguments) = &last.arguments else { return None };
    match arguments.args.first() {
        Some(GenericArgument::Type(inner)) if last.ident == name => Some(inner.clone()),
        _ => None,
    }
}

struct Api {
    structs: BTreeMap<String, ItemStruct>,
    enums: BTreeMap<String, ItemEnum>,
    /// In the order of `NormPlugin`.
    subjects: Vec<ItemTrait>,
}

impl Api {
    fn read(folder: &Path) -> Self {
        let (mut structs, mut enums, mut traits) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        for file in std::fs::read_dir(folder).expect("sources of the API") {
            let text = std::fs::read_to_string(file.expect("file").path()).expect("source");
            for item in syn::parse_file(&text).expect("Rust").items {
                match item {
                    Item::Struct(item) => drop(structs.insert(item.ident.to_string(), item)),
                    Item::Enum(item) => drop(enums.insert(item.ident.to_string(), item)),
                    Item::Trait(item) => drop(traits.insert(item.ident.to_string(), item)),
                    _ => {}
                }
            }
        }
        let plugin: ItemTrait = traits.remove("NormPlugin").expect("NormPlugin");
        let named = plugin.supertraits.iter().filter_map(|bound| if let TypeParamBound::Trait(bound) = bound { bound.path.get_ident() } else { None });
        let subjects = named.filter_map(|name| traits.remove(&name.to_string())).collect();
        Self { structs, enums, subjects }
    }
}

struct Function {
    name: String,
    docs: String,
    params: Vec<(String, Type)>,
    answer: Type,
    refuses: bool,
}

fn functions(subject: &ItemTrait) -> Vec<Function> {
    let read = |item: &TraitItem| {
        let TraitItem::Fn(function) = item else { panic!("{}: only functions cross the boundary", subject.ident) };
        let params = function.sig.inputs.iter().filter_map(|input| {
            let FnArg::Typed(input) = input else { return None };
            let Pat::Ident(name) = &*input.pat else { panic!("{}: a parameter without name", function.sig.ident) };
            Some((name.ident.to_string(), (*input.ty).clone()))
        });
        let ReturnType::Type(_, answer) = &function.sig.output else { panic!("{} answers nothing", function.sig.ident) };
        let inner = inside(answer, "Answer");
        let function = Function {
            name: function.sig.ident.to_string(),
            docs: docs(&function.attrs, "  "),
            params: params.collect(),
            refuses: inner.is_some(),
            answer: inner.unwrap_or_else(|| (**answer).clone()),
        };
        // Without a refusal a failure of the module could not be told: such answers are read once, when it is loaded.
        assert!(function.refuses || function.params.is_empty(), "{} cannot refuse: it takes no parameter", function.name);
        function
    };
    subject.items.iter().map(read).collect()
}

/// Whether a parameter is a reference that can be left out.
fn lent_or_none(kind: &Type) -> Option<Type> {
    inside(kind, "Option").filter(|inner| matches!(inner, Type::Reference(_)))
}

/// The type of a parameter without its reference.
fn owned(kind: &Type) -> String {
    if let Some(inner) = lent_or_none(kind) {
        return format!("Option<{}>", owned(&inner));
    }
    match kind {
        Type::Reference(reference) => match &*reference.elem {
            Type::Slice(slice) => format!("Vec<{}>", code(&slice.elem)),
            inner if code(inner) == "str" => "String".into(),
            inner => code(inner),
        },
        _ => code(kind),
    }
}

/// The two passages of a type: `out` makes the one of the bindings and `back` that of the API.
fn passages(api: &str, bound: &str, out: &str, back: &str) -> String {
    [(api, bound, out), (bound, api, back)]
        .map(|(from, to, body)| format!("impl To<{to}> for {from} {{\n    fn to(self) -> {to} {{\n{body}    }}\n}}\n"))
        .join("\n")
}

struct Writer<'a> {
    api: &'a Api,
    /// Types met so far, each with its text in the interface file and its passages.
    types: BTreeMap<String, [String; 2]>,
}

impl Writer<'_> {
    /// A type in the interface file and in the bindings.
    fn cross(&mut self, kind: &Type) -> [String; 2] {
        for (name, container) in [("Vec", "list"), ("Option", "option")] {
            if let Some(inner) = inside(kind, name) {
                let [wit, bound] = self.cross(&inner);
                return [format!("{container}<{wit}>"), format!("{name}<{bound}>")];
            }
        }
        if let Some(inner) = inside(kind, "Ruled") {
            return self.ruled(&inner);
        }
        let mut tuple = |kinds: Vec<&Type>| {
            let (wit, bound): (Vec<String>, Vec<String>) = kinds.into_iter().map(|kind| self.cross(kind).into()).unzip();
            [format!("tuple<{}>", wit.join(", ")), format!("({})", bound.join(", "))]
        };
        match kind {
            Type::Reference(reference) => self.cross(&reference.elem),
            Type::Slice(slice) => {
                let [wit, bound] = self.cross(&slice.elem);
                [format!("list<{wit}>"), format!("Vec<{bound}>")]
            }
            Type::Array(array) => {
                let Expr::Lit(syn::ExprLit { lit: Lit::Int(count), .. }) = &array.len else { panic!("length of {}", code(kind)) };
                tuple(vec![&*array.elem; count.base10_parse().expect("length")])
            }
            Type::Tuple(all) => tuple(all.elems.iter().collect()),
            Type::Path(_) => match code(kind).as_str() {
                name @ ("f64" | "bool" | "u8" | "u32" | "u64") => [name.into(), name.into()],
                "i32" => ["s32".into(), "i32".into()],
                "usize" => ["u64".into(), "u64".into()],
                "String" | "str" => ["string".into(), "String".into()],
                name => {
                    self.define(name);
                    [escaped(name), format!("wit::{}", camel(name))]
                }
            },
            _ => panic!("{} cannot cross the boundary", code(kind)),
        }
    }

    fn ruled(&mut self, inner: &Type) -> [String; 2] {
        let [of, _] = self.cross(inner);
        self.define("Clause");
        assert!(of.chars().all(|letter| letter.is_alphanumeric() || letter == '-'), "a name for the ruled {of}");
        let name = format!("ruled-{of}");
        let bound = format!("wit::{}", camel(&name));
        let text = format!("  /// A value and the clause that gives it.\n  record {name} {{\n    value: {of},\n    clause: clause,\n  }}\n");
        let body = |target: &str| format!("        {target} {{ value: self.value.to(), clause: self.clause.to() }}\n");
        self.types.insert(name.clone(), [text, passages(&format!("Ruled<{}>", code(inner)), &bound, &body(&bound), &body("Ruled"))]);
        [name, bound]
    }

    fn define(&mut self, name: &str) {
        if self.types.contains_key(name) {
            return;
        }
        let written = match (self.api.structs.get(name), self.api.enums.get(name)) {
            (Some(item), _) => self.record(item),
            (_, Some(item)) => self.cases(item),
            _ => panic!("{name} is not of the API: it cannot cross the boundary"),
        };
        self.types.insert(name.into(), written);
    }

    /// A record of the interface file, and the names of its fields.
    fn fields(&mut self, name: &str, about: &[Attribute], fields: &Fields) -> (String, Vec<String>) {
        let mut text = format!("{}  record {} {{\n", docs(about, "  "), escaped(name));
        let mut names = Vec::new();
        for field in fields {
            let ident = field.ident.as_ref().expect("a field with a name").to_string();
            text += &format!("{}    {}: {},\n", docs(&field.attrs, "    "), escaped(&ident), self.cross(&field.ty)[0]);
            names.push(ident);
        }
        (text + "  }\n", names)
    }

    fn record(&mut self, item: &ItemStruct) -> [String; 2] {
        let name = item.ident.to_string();
        assert!(item.generics.params.is_empty(), "{name}: only plain types cross the boundary");
        // An id: a text with a type of its own.
        if let Fields::Unnamed(fields) = &item.fields {
            assert!(fields.unnamed.len() == 1 && code(&fields.unnamed[0].ty) == "String", "{name} is not an id");
            let text = format!("{}  type {} = string;\n", docs(&item.attrs, "  "), escaped(&name));
            return [text, passages(&name, "String", "        self.as_str().into()\n", "        self.as_str().into()\n")];
        }
        let (text, names) = self.fields(&name, &item.attrs, &item.fields);
        let bound = format!("wit::{}", camel(&name));
        let body = |target: &str, fields: Vec<String>| format!("        {target} {{\n            {},\n        }}\n", fields.join(",\n            "));
        let out = body(&bound, names.iter().map(|field| format!("{}: self.{field}.to()", snake(field))).collect());
        let back = body(&name, names.iter().map(|field| format!("{field}: self.{}.to()", snake(field))).collect());
        [text, passages(&name, &bound, &out, &back)]
    }

    fn cases(&mut self, item: &ItemEnum) -> [String; 2] {
        let name = item.ident.to_string();
        let bound = format!("wit::{}", camel(&name));
        let plain = item.variants.iter().all(|case| matches!(case.fields, Fields::Unit));
        let mut records = String::new();
        let mut text = format!("{}  {} {} {{\n", docs(&item.attrs, "  "), if plain { "enum" } else { "variant" }, escaped(&name));
        let (mut out, mut back) = (String::new(), String::new());
        for case in &item.variants {
            let ident = case.ident.to_string();
            let (short, case_name) = (camel(&ident), escaped(&ident));
            text += &docs(&case.attrs, "    ");
            match &case.fields {
                Fields::Unit => {
                    text += &format!("    {case_name},\n");
                    out += &format!("            {name}::{ident} => {bound}::{short},\n");
                    back += &format!("            {bound}::{short} => {name}::{ident},\n");
                }
                Fields::Unnamed(fields) => {
                    assert_eq!(fields.unnamed.len(), 1, "{name}::{ident}: one value at most");
                    text += &format!("    {case_name}({}),\n", self.cross(&fields.unnamed[0].ty)[0]);
                    out += &format!("            {name}::{ident}(value) => {bound}::{short}(value.to()),\n");
                    back += &format!("            {bound}::{short}(value) => {name}::{ident}(value.to()),\n");
                }
                Fields::Named(_) => {
                    let whole = format!("{name}{ident}");
                    let (record, names) = self.fields(&whole, &[], &case.fields);
                    records += &(record + "\n");
                    text += &format!("    {case_name}({}),\n", escaped(&whole));
                    let to: Vec<String> = names.iter().map(|field| format!("{}: {field}.to()", snake(field))).collect();
                    let from: Vec<String> = names.iter().map(|field| format!("{field}: value.{}.to()", snake(field))).collect();
                    let whole = format!("wit::{} {{ {} }}", camel(&whole), to.join(", "));
                    out += &format!("            {name}::{ident} {{ {} }} => {bound}::{short}({whole}),\n", names.join(", "));
                    back += &format!("            {bound}::{short}(value) => {name}::{ident} {{ {} }},\n", from.join(", "));
                }
            }
        }
        let body = |cases: String| format!("        match self {{\n{cases}        }}\n");
        [records + &text + "  }\n", passages(&name, &bound, &body(out), &body(back))]
    }
}

struct Files {
    wit: String,
    passages: String,
    module: String,
    host: String,
}

fn write(api: &Api) -> Files {
    let mut writer = Writer { api, types: BTreeMap::new() };
    writer.define("Refusal");
    writer.define("NormDescriptor");
    let mut interfaces = String::new();
    let mut world = String::new();
    let mut module = String::new();
    // Of the host: the functions of an instance, their finding, the answers read once, and the rules.
    let [mut kept, mut found, mut lists, mut reads, mut calls, mut silent, mut rules] = [const { String::new() }; 7];
    let mut subjects = Vec::new();
    for subject in &api.subjects {
        let name = subject.ident.to_string();
        let (interface, field) = (kebab(&name), snake(&name));
        let mut text = String::new();
        let [mut guest, mut typed, mut loads, mut rule] = [const { String::new() }; 4];
        for function in functions(subject) {
            let ident = &function.name;
            let [answer, bound] = writer.cross(&function.answer);
            let crossed: Vec<(&str, &Type, [String; 2])> = function.params.iter().map(|(name, kind)| (name.as_str(), kind, writer.cross(kind))).collect();
            let list = |text: &dyn Fn(&(&str, &Type, [String; 2])) -> String| crossed.iter().map(text).collect::<Vec<_>>().join(", ");
            let tuple = |inside: String| if crossed.len() == 1 { format!("({inside},)") } else { format!("({inside})") };
            let (answer, bound) =
                if function.refuses { (format!("result<{answer}, refusal>"), format!("Result<{bound}, wit::Refusal>")) } else { (answer, bound) };
            text +=
                &format!("\n{}  {}: func({}) -> {answer};\n", function.docs, escaped(ident), list(&|(name, _, [wit, _])| format!("{}: {wit}", escaped(name))));

            guest += &format!("\n    fn {}({}) -> {bound} {{\n", snake(ident), list(&|(name, _, [_, bound])| format!("{}: {bound}", snake(name))));
            for (name, kind, _) in &crossed {
                guest += &format!("        let {name}: {} = {}.to();\n", owned(kind), snake(name));
            }
            let given = list(&|(name, kind, _)| match kind {
                Type::Reference(_) => format!("&{name}"),
                _ if lent_or_none(kind).is_some() => format!("{name}.as_ref()"),
                _ => name.to_string(),
            });
            guest += &format!("        N::default().{ident}({given}).to()\n    }}\n");

            typed += &format!("    {ident}: TypedFunc<{}, ({bound},)>,\n", tuple(list(&|(_, _, [_, bound])| bound.clone())));
            loads += &format!("            {ident}: exports.function(interface, \"{}\")?,\n", kebab(ident));
            let api_answer = code(&function.answer);
            if function.refuses {
                let takes: String = function.params.iter().map(|(name, kind)| format!(", {name}: {}", code(kind))).collect();
                let sent = tuple(list(&|(name, kind, _)| match kind {
                    Type::Reference(reference) if matches!(*reference.elem, Type::Slice(_)) => format!("{name}.to_vec().to()"),
                    Type::Reference(_) => format!("{name}.to_owned().to()"),
                    _ if lent_or_none(kind).is_some() => format!("{name}.cloned().to()"),
                    _ => format!("{name}.to()"),
                }));
                rule += &format!(
                    "\n    fn {ident}(&self{takes}) -> Answer<{api_answer}> {{\n        \
                     let answer = self.ask(|calls| calls.{field}.as_ref().map(|calls| &calls.{ident}), {sent});\n        \
                     answer.unwrap_or_else(|| Silent.{ident}({}))\n    }}\n",
                    list(&|(name, _, _)| name.to_string())
                );
            } else {
                lists += &format!("    {ident}: {api_answer},\n");
                reads += &format!(
                    "            {ident}: match &calls.{field} {{\n                Some(calls) => read(&calls.{ident}, store)?.to(),\n                \
                     None => Silent.{ident}(),\n            }},\n"
                );
                let copy = if api_answer == "bool" { "" } else { ".clone()" };
                rule += &format!("\n    fn {ident}(&self) -> {api_answer} {{\n        self.lists.{ident}{copy}\n    }}\n");
            }
        }
        module += &format!("\nimpl<N: NormPlugin + Default> subjects::{field}::Guest for Module<N> {{{guest}}}\n");
        kept += &format!("    {field}: Option<{name}Calls>,\n");
        found += &format!("            {field}: exports.interface(\"{interface}\").map(|found| {name}Calls::find(exports, &found)).transpose()?,\n");
        silent += &format!("impl {name} for Silent {{}}\n");
        calls += &format!(
            "\nstruct {name}Calls {{\n{typed}}}\n\nimpl {name}Calls {{\n    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {{\n        \
             Ok(Self {{\n{loads}        }})\n    }}\n}}\n"
        );
        rules += &format!("\nimpl {name} for LoadedNorm {{{rule}}}\n");
        world += &format!("  export {interface};\n");
        subjects.push((docs(&subject.attrs, ""), interface, text));
    }

    let defined = writer.types.values().flat_map(|[text, _]| text.lines()).filter_map(|line| {
        let mut words = line.strip_prefix("  ")?.split(' ');
        ["record", "enum", "variant", "type"].contains(&words.next()?).then(|| words.next())?
    });
    let defined: Vec<&str> = defined.collect();
    for (about, interface, text) in &subjects {
        let is_word = |letter: char| letter.is_alphanumeric() || "-%".contains(letter);
        let (mut used, mut lines) = (Vec::new(), String::new());
        let functions: Vec<&str> = text.lines().filter_map(|line| Some(line.split_once(": func(")?.0.trim())).collect();
        for line in text.split_inclusive('\n') {
            let Some((name, signature)) = line.split_once(": func(") else {
                lines += line;
                continue;
            };
            lines += &format!("{name}: func(");
            let mut rest = signature;
            while !rest.is_empty() {
                let end = rest.find(|letter| !is_word(letter)).unwrap_or(rest.len()).max(1);
                let (word, after) = rest.split_at(end);
                // The name of a parameter is followed by a colon.
                if defined.contains(&word) && !after.starts_with(':') {
                    // A function and a type of one name cannot be together in an interface.
                    let clash = functions.contains(&word);
                    used.push(if clash { format!("{word} as {word}-data") } else { word.to_owned() });
                    lines += word;
                    lines += if clash { "-data" } else { "" };
                } else {
                    lines += word;
                }
                rest = after;
            }
        }
        used.sort();
        used.dedup();
        interfaces += &format!("\n{about}interface {interface} {{\n  use types.{{{}}};\n{lines}}}\n", used.join(", "));
    }
    let types: Vec<&str> = writer.types.values().map(|[text, _]| text.as_str()).collect();
    let crossings: Vec<&str> = writer.types.values().map(|[_, text]| text.as_str()).collect();
    let head = |uses: &str| format!("{HEAD}//! {WRITTEN}\n\n{uses}\n");
    Files {
        wit: format!(
            "{HEAD}// {WRITTEN}\npackage bimopen:structure-norm@{NORM_API_VERSION}.0.0;\n\n/// Plain data.\ninterface types {{\n{}}}\n\n\
             /// Which code it is.\ninterface code {{\n  use types.{{norm-descriptor}};\n\n  descriptor: func() -> norm-descriptor;\n}}\n\n{MATH}{interfaces}\n\
             /// A code of practice. A module can leave a subject out: the host refuses it as not covered.\nworld norm {{\n  import math;\n\n  export code;\n{world}}}\n",
            types.join("\n")
        ),
        passages: head("use super::{To, wit};\nuse bimopen_structure_norm_api::*;\n") + &crossings.join("\n"),
        module: head("use super::exports::bimopen::structure_norm as subjects;\nuse super::{Module, To, wit};\nuse bimopen_structure_norm_api::*;\n")
            + "impl<N: NormPlugin + Default> subjects::code::Guest for Module<N> {\n    fn descriptor() -> wit::NormDescriptor {\n        N::default().descriptor().to()\n    }\n}\n"
            + &module,
        host: head(
            "use super::{Exports, Instance, LoadedNorm, To, read, wit};\nuse bimopen_structure_norm_api::*;\nuse wasmtime::component::{ComponentExportIndex, TypedFunc};\n",
        ) + &format!(
            "/// Answers for the subjects that a module leaves out.\nstruct Silent;\n\n{silent}\n\
                 /// The functions of an instance, by subject.\npub struct Calls {{\n    pub descriptor: TypedFunc<(), (wit::NormDescriptor,)>,\n{kept}}}\n\n\
                 impl Calls {{\n    pub fn find(exports: &mut Exports<'_>) -> wasmtime::Result<Self> {{\n        \
                 let code = exports.interface(\"code\").ok_or_else(|| wasmtime::Error::msg(\"it does not say which code it is\"))?;\n        \
                 let descriptor = exports.function(&code, \"descriptor\")?;\n        Ok(Self {{\n            descriptor,\n{found}        }})\n    }}\n}}\n{calls}\n\
                 /// What is asked once, when the module is loaded.\npub struct Lists {{\n{lists}}}\n\n\
                 impl Lists {{\n    pub fn read(Instance {{ calls, store }}: &mut Instance) -> wasmtime::Result<Self> {{\n        Ok(Self {{\n{reads}        }})\n    }}\n}}\n{rules}"
        ),
    }
}

/// The files under a folder that say, at their top, to be written by this test.
fn written(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("folder") {
        let path = entry.expect("entry").path();
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if path.is_dir() {
            if name != "target" && !name.starts_with('.') {
                written(&path, found);
            }
        } else if std::fs::read_to_string(&path).is_ok_and(|text| text.lines().take(5).any(|line| line.ends_with(WRITTEN))) {
            found.push(path.canonicalize().expect("path"));
        }
    }
}

#[test]
fn the_interface_file_is_that_of_the_api() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files = write(&Api::read(&root.join("src")));
    let fresh = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("interface");
    let mut old = Vec::new();
    let mut strays = Vec::new();
    written(&root.join("../.."), &mut strays);
    let all = [
        ("../structure-norm-module/wit/norm.wit", files.wit),
        ("../structure-norm-module/src/passages.rs", files.passages),
        ("../structure-norm-module/src/subjects.rs", files.module),
        ("../structure-norm-host/src/subjects.rs", files.host),
    ];
    for (path, text) in all {
        strays.retain(|stray| Some(stray) != root.join(path).canonicalize().ok().as_ref());
        if std::fs::read_to_string(root.join(path)).ok().as_deref() != Some(text.as_str()) {
            let copy = fresh.join(path.replace("../", ""));
            std::fs::create_dir_all(copy.parent().expect("folder")).expect("folder");
            std::fs::write(copy, text).expect("new file");
            old.push(path);
        }
    }
    assert!(old.is_empty(), "{old:?} are not those of the API: the new ones are in {}", fresh.display());
    assert!(strays.is_empty(), "written files out of their place: {strays:?}");
}
