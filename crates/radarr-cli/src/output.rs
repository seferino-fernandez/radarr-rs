//! Writing command results: formats, views, receipts and the printers.

mod cell;
mod emit;
mod formats;
mod out;
mod print;
mod receipt;
mod view;

pub(crate) use emit::{Outcome, emit};
pub(crate) use formats::Formats;
pub(crate) use out::{OutputFormat, StdoutError};
pub(crate) use print::TableWidth;
use print::{paging_footer, print_csv, print_json, print_line, print_raw, print_table};
