// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::fs;

use ra_ap_hir::{self as hir};
use ra_ap_ide::{self as ide};

use clap::Parser;
use tracing::trace;

use crate::{analyzer::LoadOptions, tree::TreeBuilder};

use super::{generator::Generator, options::Options};

#[derive(Parser, Clone, PartialEq, Eq, Debug)]
pub struct Command {
    #[command(flatten)]
    pub options: Options,
}

impl Command {
    pub fn new(options: Options) -> Self {
        Self { options }
    }

    pub(crate) fn sanitize(&mut self) {}

    #[doc(hidden)]
    pub fn run(
        self,
        krate: hir::Crate,
        db: &ide::RootDatabase,
        edition: ide::Edition,
    ) -> anyhow::Result<()> {
        trace!("Building tree for bindings analysis...");

        let builder = TreeBuilder::new(db, krate);
        let tree = builder.build()?;

        trace!("Generating C/C++ bindings...");

        let mut output = String::new();

        let generator = Generator::new(&self.options, db, edition);
        generator.generate(&mut output, &tree)?;

        match &self.options.output {
            Some(path) => {
                trace!("Writing bindings to file: {}", path);
                fs::write(path, output)?;
                println!("Bindings written to: {}", path);
            }
            None => {
                print!("{output}");
            }
        }

        Ok(())
    }

    pub fn load_options(&self) -> LoadOptions {
        LoadOptions {
            cfg_test: self.options.cfg_test,
            sysroot: true,
        }
    }
} 