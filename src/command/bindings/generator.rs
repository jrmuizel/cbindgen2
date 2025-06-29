// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::fmt::Write;

use ra_ap_hir::{self as hir, Adt, ModuleDef, HasVisibility, HasAttrs, HasSource};
use ra_ap_ide::{self as ide};
use ra_ap_ide_db::documentation::HasDocs;
use ra_ap_syntax::AstNode;

use crate::{item::Item, tree::Tree};

use super::options::{Language, Options};

pub struct Generator<'a> {
    options: &'a Options,
    db: &'a ide::RootDatabase,
    edition: ide::Edition,
}

impl<'a> Generator<'a> {
    pub fn new(options: &'a Options, db: &'a ide::RootDatabase, edition: ide::Edition) -> Self {
        Self {
            options,
            db,
            edition,
        }
    }

    pub fn generate(&self, output: &mut String, tree: &Tree<Item>) -> anyhow::Result<()> {
        self.write_header(output)?;
        self.write_bindings(output, tree)?;
        self.write_footer(output)?;
        Ok(())
    }

    fn write_header(&self, output: &mut String) -> anyhow::Result<()> {
        writeln!(output, "/* Generated with cargo-modules bindings */")?;
        writeln!(output)?;

        if self.options.header_guard {
            let guard_name = self.get_header_guard_name();
            writeln!(output, "#ifndef {}", guard_name)?;
            writeln!(output, "#define {}", guard_name)?;
            writeln!(output)?;
        }

        match self.options.language {
            Language::C => {
                writeln!(output, "#include <stdint.h>")?;
                writeln!(output, "#include <stdbool.h>")?;
            }
            Language::Cxx => {
                writeln!(output, "#include <cstdint>")?;
                writeln!(output, "#include <cstdbool>")?;
                writeln!(output)?;
                writeln!(output, "extern \"C\" {{")?;
            }
        }

        writeln!(output)?;
        Ok(())
    }

    fn write_footer(&self, output: &mut String) -> anyhow::Result<()> {
        match self.options.language {
            Language::C => {}
            Language::Cxx => {
                writeln!(output, "}} // extern \"C\"")?;
                writeln!(output)?;
            }
        }

        if self.options.header_guard {
            let guard_name = self.get_header_guard_name();
            writeln!(output, "#endif /* {} */", guard_name)?;
        }

        Ok(())
    }

    fn get_header_guard_name(&self) -> String {
        if let Some(ref name) = self.options.guard_name {
            name.clone()
        } else {
            "CARGO_MODULES_BINDINGS_H".to_string()
        }
    }

    fn write_bindings(&self, output: &mut String, tree: &Tree<Item>) -> anyhow::Result<()> {
        self.process_item(output, tree)?;
        Ok(())
    }

    fn process_item(&self, output: &mut String, tree: &Tree<Item>) -> anyhow::Result<()> {
        let item = &tree.node;
        
        match &item.hir {
            ModuleDef::Function(func) => {
                if self.should_include_function(func) {
                    self.write_function_declaration(output, func)?;
                }
            }
            ModuleDef::Adt(adt) => {
                if self.should_include_adt(adt) {
                    self.write_adt_declaration(output, adt)?;
                }
            }
            ModuleDef::Static(static_def) => {
                if self.should_include_static(static_def) {
                    self.write_static_declaration(output, static_def)?;
                }
            }
            _ => {}
        }

        // Process child items
        for child in &tree.subtrees {
            self.process_item(output, child)?;
        }

        Ok(())
    }

    fn should_include_function(&self, func: &hir::Function) -> bool {
        if self.options.extern_only {
            // Check if function has extern "C" linkage or is #[no_mangle]
            self.has_extern_c_abi(func) || self.has_no_mangle_attr(func)
        } else {
            // Include all public functions
            func.visibility(self.db) == hir::Visibility::Public
        }
    }

    fn should_include_adt(&self, adt: &hir::Adt) -> bool {
        if self.options.extern_only {
            // Check if ADT has #[repr(C)] or is otherwise C-compatible
            self.has_repr_c_attr(adt)
        } else {
            // Include all public ADTs
            adt.visibility(self.db) == hir::Visibility::Public
        }
    }

    fn should_include_static(&self, static_def: &hir::Static) -> bool {
        if self.options.extern_only {
            // Check if static has extern linkage or is #[no_mangle]
            self.has_extern_static(static_def) || self.has_no_mangle_static_attr(static_def)
        } else {
            // Include all public statics
            static_def.visibility(self.db) == hir::Visibility::Public
        }
    }

    fn write_function_declaration(&self, output: &mut String, func: &hir::Function) -> anyhow::Result<()> {
        if self.options.with_docs {
            if let Some(docs) = func.docs(self.db) {
                for line in docs.as_str().lines() {
                    writeln!(output, "/* {} */", line)?;
                }
            }
        }

        let name = func.name(self.db);
        let return_type = self.convert_type_to_c(&func.ret_type(self.db));
        
        write!(output, "{} {}(", return_type, name.as_str())?;
        
        let params = func.assoc_fn_params(self.db);
        if params.is_empty() {
            write!(output, "void")?;
        } else {
            for (i, param) in params.iter().enumerate() {
                if i > 0 {
                    write!(output, ", ")?;
                }
                let param_type = self.convert_type_to_c(&param.ty());
                let param_name = if let Some(name) = param.name(self.db) {
                    name.as_str().to_string()
                } else {
                    format!("arg{}", i)
                };
                write!(output, "{} {}", param_type, param_name)?;
            }
        }
        
        writeln!(output, ");")?;
        writeln!(output)?;
        Ok(())
    }

    fn write_adt_declaration(&self, output: &mut String, adt: &hir::Adt) -> anyhow::Result<()> {
        match adt {
            Adt::Struct(s) => self.write_struct_declaration(output, s),
            Adt::Enum(e) => self.write_enum_declaration(output, e),
            Adt::Union(u) => self.write_union_declaration(output, u),
        }
    }

    fn write_struct_declaration(&self, output: &mut String, struct_def: &hir::Struct) -> anyhow::Result<()> {
        if self.options.with_docs {
            if let Some(docs) = struct_def.docs(self.db) {
                for line in docs.as_str().lines() {
                    writeln!(output, "/* {} */", line)?;
                }
            }
        }

        let name = struct_def.name(self.db);
        writeln!(output, "typedef struct {} {{", name.as_str())?;
        
        let fields = struct_def.fields(self.db);
        for field in fields {
            let field_name = field.name(self.db);
            let field_type = self.convert_type_to_c(&field.ty(self.db));
            writeln!(output, "    {} {};", field_type, field_name.as_str())?;
        }
        
        writeln!(output, "}} {};", name.as_str())?;
        writeln!(output)?;
        Ok(())
    }

    fn write_enum_declaration(&self, output: &mut String, enum_def: &hir::Enum) -> anyhow::Result<()> {
        if self.options.with_docs {
            if let Some(docs) = enum_def.docs(self.db) {
                for line in docs.as_str().lines() {
                    writeln!(output, "/* {} */", line)?;
                }
            }
        }

        let name = enum_def.name(self.db);
        writeln!(output, "typedef enum {} {{", name.as_str())?;
        
        let variants = enum_def.variants(self.db);
        for (i, variant) in variants.iter().enumerate() {
            let variant_name = variant.name(self.db);
            write!(output, "    {}__{}", name.as_str().to_uppercase(), variant_name.as_str().to_uppercase())?;
            if i < variants.len() - 1 {
                write!(output, ",")?;
            }
            writeln!(output)?;
        }
        
        writeln!(output, "}} {};", name.as_str())?;
        writeln!(output)?;
        Ok(())
    }

    fn write_union_declaration(&self, output: &mut String, union_def: &hir::Union) -> anyhow::Result<()> {
        if self.options.with_docs {
            if let Some(docs) = union_def.docs(self.db) {
                for line in docs.as_str().lines() {
                    writeln!(output, "/* {} */", line)?;
                }
            }
        }

        let name = union_def.name(self.db);
        writeln!(output, "typedef union {} {{", name.as_str())?;
        
        let fields = union_def.fields(self.db);
        for field in fields {
            let field_name = field.name(self.db);
            let field_type = self.convert_type_to_c(&field.ty(self.db));
            writeln!(output, "    {} {};", field_type, field_name.as_str())?;
        }
        
        writeln!(output, "}} {};", name.as_str())?;
        writeln!(output)?;
        Ok(())
    }

    fn write_static_declaration(&self, output: &mut String, static_def: &hir::Static) -> anyhow::Result<()> {
        if self.options.with_docs {
            if let Some(docs) = static_def.docs(self.db) {
                for line in docs.as_str().lines() {
                    writeln!(output, "/* {} */", line)?;
                }
            }
        }

        let name = static_def.name(self.db);
        let static_type = self.convert_type_to_c(&static_def.ty(self.db));
        
        writeln!(output, "extern {} {};", static_type, name.as_str())?;
        writeln!(output)?;
        Ok(())
    }

    fn convert_type_to_c(&self, ty: &hir::Type) -> String {
        if let Some(builtin) = ty.as_builtin() {
            match builtin.name().as_str() {
                "i8" => "int8_t".to_string(),
                "i16" => "int16_t".to_string(),
                "i32" => "int32_t".to_string(),
                "i64" => "int64_t".to_string(),
                "i128" => "int64_t".to_string(), // C doesn't have 128-bit ints
                "isize" => "intptr_t".to_string(),
                "u8" => "uint8_t".to_string(),
                "u16" => "uint16_t".to_string(),
                "u32" => "uint32_t".to_string(),
                "u64" => "uint64_t".to_string(),
                "u128" => "uint64_t".to_string(), // C doesn't have 128-bit ints
                "usize" => "uintptr_t".to_string(),
                "f32" => "float".to_string(),
                "f64" => "double".to_string(),
                "bool" => "bool".to_string(),
                "char" => "uint32_t".to_string(), // Rust char is Unicode
                "()" => "void".to_string(),
                _ => "void*".to_string(),
            }
        } else if let Some(adt) = ty.as_adt() {
            adt.name(self.db).as_str().to_string()
        } else if let Some((inner_ty, _mutability)) = ty.as_reference() {
            format!("{}*", self.convert_type_to_c(&inner_ty))
        } else if ty.is_raw_ptr() {
            "void*".to_string()
        } else {
            "void*".to_string()
        }
    }

    // Helper methods to check attributes
    fn has_extern_c_abi(&self, func: &hir::Function) -> bool {
        // Check if the function has extern "C" ABI by looking at its source
        // This is more complex and would require analyzing the function's declaration
        // For now, we check if it's in an extern block or has extern linkage
        // This is a simplified implementation that may not catch all cases
        if let Some(source) = func.source(self.db) {
            let node = source.value.syntax();
            // Look for extern "C" in the function signature or containing extern block
            let text = node.to_string();
            text.contains("extern \"C\"") || text.contains("extern\"C\"")
        } else {
            false
        }
    }

    fn has_no_mangle_attr(&self, func: &hir::Function) -> bool {
        let attrs = func.attrs(self.db);
        let no_mangle_key = hir::Symbol::intern("no_mangle");
        attrs.by_key(no_mangle_key).exists()
    }

    fn has_repr_c_attr(&self, adt: &hir::Adt) -> bool {
        let attrs = adt.attrs(self.db);
        let repr_key = hir::Symbol::intern("repr");
        
        // Check if any repr attribute contains "C"
        // This is a simplified check - a complete implementation would parse the repr attribute value
        for attr in attrs.by_key(repr_key).attrs() {
            if let Some(tt) = attr.token_tree_value() {
                let text = tt.to_string();
                if text.contains("C") {
                    return true;
                }
            }
        }
        false
    }

    fn has_extern_static(&self, static_def: &hir::Static) -> bool {
        // Check if the static has extern linkage by looking at its source
        if let Some(source) = static_def.source(self.db) {
            let node = source.value.syntax();
            let text = node.to_string();
            text.contains("extern")
        } else {
            false
        }
    }

    fn has_no_mangle_static_attr(&self, static_def: &hir::Static) -> bool {
        let attrs = static_def.attrs(self.db);
        let no_mangle_key = hir::Symbol::intern("no_mangle");
        attrs.by_key(no_mangle_key).exists()
    }
} 