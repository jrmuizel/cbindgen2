// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use clap::Parser;
use ra_ap_hir::db::HirDatabase;
use ra_ap_ide::RootDatabase;

use crate::{
    analyzer::{LoadOptions, load_workspace},
    options::{GeneralOptions, ProjectOptions},
};

use self::{
    structure::command::Command as StructureCommand,
    bindings::command::Command as BindingsCommand,
    expand::command::Command as ExpandCommand,
};

pub mod structure;
pub mod bindings;
pub mod expand;

#[derive(Parser, Clone, PartialEq, Eq, Debug)]
#[command(
    name = "cargo-modules",
    bin_name = "cargo-modules",
    about = "Visualize/analyze a crate's internal structure."
)]
pub enum Command {
    #[command(
        name = "structure",
        about = "Prints a crate's hierarchical structure as a tree."
    )]
    Structure(StructureCommand),
    #[command(
        name = "bindings",
        about = "Generates C/C++ bindings for the crate's public API."
    )]
    Bindings(BindingsCommand),
    #[command(
        name = "expand",
        about = "Prints the macro-expanded syntax tree for a Rust source file."
    )]
    Expand(ExpandCommand),
}

impl Command {
    pub(crate) fn sanitize(&mut self) {
        match self {
            Self::Structure(command) => command.sanitize(),
            Self::Bindings(command) => command.sanitize(),
            Self::Expand(command) => command.sanitize(),
        }
    }

    pub fn run(self) -> Result<(), anyhow::Error> {
        // Expand operates on a single file without workspace loading.
        if let Self::Expand(command) = self {
            return command.run();
        }

        let general_options = self.general_options();
        let project_options = self.project_options();
        let load_options = self.load_options();

        let (krate, host, _vfs, edition) =
            load_workspace(general_options, project_options, &load_options)?;
        let db: &RootDatabase = host.raw_database();
        let hir_db: &dyn HirDatabase = db;

        ra_ap_hir::attach_db(hir_db, || match self {
            Self::Structure(command) => command.run(krate, db, edition),
            Self::Bindings(command) => command.run(krate, db, edition),
            Self::Expand(_) => unreachable!(),
        })
    }

    fn general_options(&self) -> &GeneralOptions {
        match self {
            Self::Structure(command) => &command.options.general,
            Self::Bindings(command) => &command.options.general,
            Self::Expand(_) => unreachable!(),
        }
    }

    #[allow(dead_code)]
    fn project_options(&self) -> &ProjectOptions {
        match self {
            Self::Structure(command) => &command.options.project,
            Self::Bindings(command) => &command.options.project,
            Self::Expand(_) => unreachable!(),
        }
    }

    #[allow(dead_code)]
    fn load_options(&self) -> LoadOptions {
        match self {
            Self::Structure(command) => command.load_options(),
            Self::Bindings(command) => command.load_options(),
            Self::Expand(_) => unreachable!(),
        }
    }
}
