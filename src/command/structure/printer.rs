// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Printer for displaying module structure as a tree.

use std::fmt;

use hir::db::HirDatabase;
use ra_ap_hir::{self as hir, Adt, HasSource, ModuleDef, Type};
use ra_ap_ide::Edition;
use ra_ap_ide_db::base_db::SourceDatabase;

use yansi::Paint as _;

use crate::{analyzer, item::ItemVisibility, tree::Tree};

use super::{
    Node,
    options::{Options, SortBy},
    theme::styles,
};

#[derive(Debug)]
struct Twig {
    is_last: bool,
}

pub struct Printer<'a> {
    #[allow(dead_code)]
    options: &'a Options,
    db: &'a dyn HirDatabase,
    edition: Edition,
}

impl<'a> Printer<'a> {
    pub fn new(options: &'a Options, db: &'a dyn HirDatabase, edition: Edition) -> Self {
        Self {
            options,
            db,
            edition,
        }
    }

    pub fn fmt(&self, f: &mut dyn fmt::Write, tree: &Tree<Node>) -> Result<(), anyhow::Error> {
        let mut twigs: Vec<Twig> = vec![Twig { is_last: true }];
        self.fmt_tree(f, tree, &mut twigs)
    }

    fn fmt_tree(
        &self,
        f: &mut dyn fmt::Write,
        tree: &Tree<Node>,
        twigs: &mut Vec<Twig>,
    ) -> Result<(), anyhow::Error> {
        self.fmt_branch(f, &twigs[..])?;
        self.fmt_subtree(f, tree)?;
        writeln!(f)?;

        let mut subtrees = tree.subtrees.clone();

        // Sort the children by name for easier visual scanning of output:
        subtrees
            .sort_by_cached_key(|tree: &Tree<Node>| tree.node.display_name(self.db, self.edition));

        // The default sorting functions in Rust are stable, so we can use it to re-sort,
        // resulting in a list that's sorted prioritizing whatever we re-sort by.

        // Re-sort the children by name, visibility or kind, for easier visual scanning of output:
        match self.options.sort_by {
            SortBy::Name => {
                subtrees.sort_by_cached_key(|tree| tree.node.display_name(self.db, self.edition));
            }
            SortBy::Visibility => {
                subtrees.sort_by_cached_key(|tree| tree.node.visibility(self.db, self.edition));
            }
            SortBy::Kind => {
                subtrees.sort_by_cached_key(|tree| tree.node.kind_ordering(self.db, self.edition));
            }
        }

        if self.options.sort_reversed {
            subtrees.reverse();
        }

        let count = subtrees.len();
        for (pos, tree) in subtrees.into_iter().enumerate() {
            let is_last = pos + 1 == count;
            twigs.push(Twig { is_last });
            self.fmt_tree(f, &tree, twigs)?;
            twigs.pop();
        }

        Ok(())
    }


    fn to_c_type(&self, ty: &Type) -> String {
        dbg!(&ty);
        if let Some(builtin_ty) = ty.as_builtin() {
            return builtin_ty.name().as_str().to_string();
        }
        if let Some(adt) = ty.as_adt() {
            // Handle generic ADTs (like Option<T>, Vec<T>, etc.)
            let type_params = ty.type_arguments().collect::<Vec<_>>();
            if !type_params.is_empty() {
                let base_name = if let Some(module_name) = adt.module(self.db).name(self.db) {
                    format!("{}::{}", module_name.as_str(), adt.name(self.db).as_str())
                } else {
                    format!("{}", adt.name(self.db).as_str())
                };
                let param_strings: Vec<String> = type_params.iter()
                    .map(|param| self.to_c_type(param))
                    .collect();
                return format!("{}<{}>", base_name, param_strings.join(", "));
            } else {;
                // return fully qualified name if the modulename exists
                if let Some(module_name) = adt.module(self.db).name(self.db) {
                    let file_id = adt.source(self.db).unwrap().file_id.original_file(self.db).file_id(self.db);
                    let source_root_id = self.db.file_source_root(file_id).source_root_id(self.db);
                    let source_root = self.db.source_root(source_root_id).source_root(self.db);
    
                    // Step 3: Get the path for the file from the source root
                    let path = source_root.path_for_file(&file_id).cloned();

                    return format!("{}[{},{:?}]::{}", module_name.as_str(), adt.module(self.db).krate().display_name(self.db).unwrap().crate_name().as_str(), path, adt.name(self.db).as_str());
                }
                return format!("{}", adt.name(self.db).as_str());
            }
        }
        if let Some((ref_ty, _)) = ty.as_reference() {
            return format!("&{}", self.to_c_type(&ref_ty));
        }

        if ty.is_unknown() {
            panic!("Unknown type: {:?}", ty);
        }
        panic!("Unhandled type: {:?}", ty);
    }

    fn fmt_subtree(&self, f: &mut dyn fmt::Write, tree: &Tree<Node>) -> fmt::Result {
        self.fmt_tree_kind(f, tree)?;
        write!(f, " ")?;
        self.fmt_tree_name(f, tree)?;

        if analyzer::moduledef_is_crate(tree.node.hir, self.db) {
            return Ok(());
        }
        match tree.node.hir {
            ModuleDef::Function(fun) => {
                let ret = self.to_c_type(&fun.ret_type(self.db));
                let params = fun.params_without_self(self.db);
                let params = params.iter().map(|p| format!("{} {}", self.to_c_type(p.ty()), p.name(self.db).unwrap().as_str())).collect::<Vec<_>>();
                let params = params.join(", ");
                let _ = write!(f, "{:?} {}({})", ret, fun.name(self.db).as_str(), params);
            }
            ModuleDef::Adt(adt) => {
                match adt {
                    Adt::Struct(s) => {
                        let fields = s.fields(self.db);

                        // write out the repr of the struct if it exists
                        if let Some(repr) = s.repr(self.db) {
                            let _ = writeln!(f, "{:?}", repr);
                        }

                        let fields = fields.iter().map(|f| format!("{} {}", self.to_c_type(&f.ty(self.db)), f.name(self.db).as_str(), )).collect::<Vec<_>>();
                        let _ = writeln!(f, "struct {}{{{}}}", s.name(self.db).as_str(), fields.join(", "));
                    } 
                    Adt::Enum(_e) => {
                        // Handle enum formatting if needed
                    }
                    Adt::Union(_u) => {
                        // Handle union formatting if needed
                    }
                }
            }
            _ => {}
        }

        self.fmt_tree_colon(f, tree)?;
        write!(f, " ")?;
        self.fmt_tree_visibility(f, tree)?;

        if !tree.node.attrs(self.db, self.edition).is_empty() {
            write!(f, " ")?;
            self.fmt_tree_attrs(f, tree)?;
        }

        Ok(())
    }

    fn fmt_tree_kind(&self, f: &mut dyn fmt::Write, tree: &Tree<Node>) -> fmt::Result {
        let styles = styles();
        let kind_style = styles.kind;

        let display_name = tree.node.kind_display_name(self.db, self.edition);
        let kind = display_name.paint(kind_style);

        write!(f, "{kind}")?;

        Ok(())
    }

    fn fmt_tree_colon(&self, f: &mut dyn fmt::Write, _tree: &Tree<Node>) -> fmt::Result {
        let styles = styles();
        let colon_style = styles.colon;

        let colon = ":".paint(colon_style);
        write!(f, "{colon}")?;

        Ok(())
    }

    fn fmt_tree_visibility(&self, f: &mut dyn fmt::Write, tree: &Tree<Node>) -> fmt::Result {
        let styles = styles();

        let visibility_styles = styles.visibility;
        let visibility_style = match &tree.node.visibility(self.db, self.edition) {
            ItemVisibility::Crate => visibility_styles.pub_crate,
            ItemVisibility::Module(_) => visibility_styles.pub_module,
            ItemVisibility::Private => visibility_styles.pub_private,
            ItemVisibility::Public => visibility_styles.pub_global,
            ItemVisibility::Super => visibility_styles.pub_super,
        };

        write!(
            f,
            "{}",
            tree.node
                .visibility(self.db, self.edition)
                .paint(visibility_style)
        )?;

        Ok(())
    }

    fn fmt_tree_name(&self, f: &mut dyn fmt::Write, tree: &Tree<Node>) -> fmt::Result {
        let styles = styles();

        let name_style = styles.name;

        write!(
            f,
            "{}",
            tree.node
                .display_name(self.db, self.edition)
                .paint(name_style)
        )?;

        Ok(())
    }

    fn fmt_tree_attrs(&self, f: &mut dyn fmt::Write, tree: &Tree<Node>) -> fmt::Result {
        let styles = styles();
        let attr_chrome_style = styles.attr_chrome;
        let attr_style = styles.attr;

        let mut is_first = true;

        if let Some(test_attr) = &tree.node.attrs(self.db, self.edition).test {
            let prefix = "#[".paint(attr_chrome_style);
            let cfg = test_attr.paint(attr_style);
            let suffix = "]".paint(attr_chrome_style);

            write!(f, "{prefix}{cfg}{suffix}")?;

            is_first = false;
        }

        for cfg in &tree.node.attrs(self.db, self.edition).cfgs[..] {
            if !is_first {
                write!(f, ", ")?;
            }

            let prefix = "#[cfg(".paint(attr_chrome_style);
            let cfg = cfg.paint(attr_style);
            let suffix = ")]".paint(attr_chrome_style);

            write!(f, "{prefix}{cfg}{suffix}")?;

            is_first = false;
        }

        Ok(())
    }

    fn fmt_branch(&self, f: &mut dyn fmt::Write, twigs: &[Twig]) -> fmt::Result {
        let styles = styles();
        let branch_style = styles.branch;

        let prefix = self.branch_prefix(twigs);
        write!(f, "{}", prefix.paint(branch_style))
    }

    /// Print a branch's prefix:
    fn branch_prefix(&self, twigs: &[Twig]) -> String {
        fn trunk_str(_is_last: bool) -> &'static str {
            ""
        }

        fn branch_str(is_last: bool) -> &'static str {
            if is_last { "    " } else { "│   " }
        }

        fn leaf_str(is_last: bool) -> &'static str {
            if is_last { "└── " } else { "├── " }
        }

        let mut string = String::new();

        // First level is crate level, we need to skip it when
        // printing. But we cannot easily drop the first value.
        match twigs {
            [trunk, branches @ .., leaf] => {
                string.push_str(trunk_str(trunk.is_last));
                for branch in branches {
                    string.push_str(branch_str(branch.is_last));
                }
                string.push_str(leaf_str(leaf.is_last));
            }
            [trunk] => {
                string.push_str(trunk_str(trunk.is_last));
            }
            [] => {}
        }

        string
    }
}
