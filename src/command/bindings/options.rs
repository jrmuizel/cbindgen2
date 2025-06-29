// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::{fmt::Display, str::FromStr};

use clap::Parser;

use crate::options::{GeneralOptions, ProjectOptions};

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Language {
    C,
    Cxx,
}

impl FromStr for Language {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "c" | "C" => Ok(Self::C),
            "cxx" | "c++" | "cpp" | "C++" | "CPP" => Ok(Self::Cxx),
            _ => Err("Unrecognized language"),
        }
    }
}

impl Display for Language {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::C => "c",
            Self::Cxx => "cxx",
        })
    }
}

#[derive(Parser, Clone, PartialEq, Eq, Debug)]
#[group(id = "GenerateBindingsOptions")]
pub struct Options {
    #[command(flatten)]
    pub general: GeneralOptions,

    #[command(flatten)]
    pub project: ProjectOptions,

    /// The target language to generate bindings for
    /// (c or cxx).
    #[arg(long = "lang", default_value = "c")]
    pub language: Language,

    /// Output file path for the generated header.
    /// If not specified, outputs to stdout.
    #[arg(long = "output", short = 'o')]
    pub output: Option<String>,

    /// Include header guard in the generated header
    #[arg(long = "header-guard")]
    pub header_guard: bool,

    /// Custom header guard name (requires --header-guard)
    #[arg(long = "guard-name")]
    pub guard_name: Option<String>,

    /// Include documentation comments in the generated header
    #[arg(long = "with-docs")]
    pub with_docs: bool,

    /// Generate bindings only for items with #[no_mangle] or extern "C"
    #[arg(long = "extern-only")]
    pub extern_only: bool,

    /// Analyze with `#[cfg(test)]` enabled (i.e as if built via `cargo test`).
    #[arg(long = "cfg-test")]
    pub cfg_test: bool,
} 