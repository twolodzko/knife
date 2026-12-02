mod filter;
mod parser;
mod split;

use clap::Parser;
use filter::Filter;
use split::Split;
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Write},
    path::PathBuf,
};
use unescaper::unescape;

const DETAILS: &str = color_print::cstr!(
    "<u><s>Details:</s></u>

The <<FIELDS>> are specified using a pattern language where N stands for for N-th field (starting at 1), \
-N for all the fields up to N-th (inclusive), N- for all the fields starting from N-th (inclusive), \
N-M for a closed range, and comma-separated list for a combination of the patterns. \
It is also possible to use : instead of - for defining ranges.

The extracted fields are printed in the order they appeared in the input. If no fields were extracted, nothing is \
printed.");

/// Like the cut command, but delimits fields with whitespaces.
#[derive(Parser, Debug)]
#[command(after_long_help = DETAILS)]
struct Args {
    /// Split the inputs using a custom delimiter instead of whitespaces. The escaped unicode characters like \t are allowed.
    /// If in doubt, the delimiter would be used as-is.
    #[arg(
        short = 'd',
        long,
        value_name = "STRING",
        allow_hyphen_values = true,
        default_value = None
    )]
    input_delimiter: Option<String>,

    /// Instead of using the delimiter, split inputs into characters.
    #[arg(short, long, conflicts_with = "input_delimiter")]
    characters: bool,

    /// Join the output fields with the separator. The escaped unicode characters like \t are allowed.
    /// If in doubt, the separator would be used as-is. If not provided, uses the same value as input delimiter.
    #[arg(
        short,
        long,
        value_name = "STRING",
        allow_hyphen_values = true,
        default_value = None
    )]
    output_separator: Option<String>,

    /// Select those fields, for example, 1,3-5 means fields 1, 3, 4, and 5.
    #[arg(allow_hyphen_values = true)]
    fields: Filter,

    /// Paths to the files to process, if not given, use Stdin.
    #[arg(trailing_var_arg(true))]
    file: Vec<PathBuf>,
}

type Reader = BufReader<Box<dyn Read>>;

#[inline]
fn process_lines(
    reader: Reader,
    out: &mut io::StdoutLock,
    filter: &mut Filter,
    sep: &str,
    delim: &Split,
) {
    reader
        .lines()
        .filter_map(|line| {
            match line {
                Ok(line) => Some(line),
                Err(err) => {
                    // print errors to stderr and carry on
                    eprintln!("{}", err);
                    None
                }
            }
        })
        .for_each(|ref line| {
            use Split::*;
            let fields = match delim {
                Chars => {
                    let fields = filter.filter(line.chars());
                    if sep.is_empty() {
                        fields.collect()
                    } else {
                        let mut s = fields
                            .fold(String::new(), |mut acc, c| {
                                acc.push(c);
                                acc.push_str(sep);
                                acc
                            })
                            .to_string();
                        if !s.is_empty() {
                            s.truncate(s.len() - sep.len());
                        }
                        s
                    }
                }
                Spaces => iter_join(filter.filter(line.split_whitespace()), sep),
                Delim(d) => iter_join(filter.filter(line.split(d)), sep),
            };
            if let Err(err) = writeln!(out, "{}", fields) {
                eprintln!("{}", err)
            }
        })
}

fn main() {
    let args = Args::parse();

    let delim = if args.characters {
        Split::Chars
    } else {
        Split::from(args.input_delimiter)
    };
    let sep = if let Some(sep) = args.output_separator {
        unescape(&sep).unwrap_or(sep)
    } else {
        delim.to_string()
    };

    let mut reader: Reader;
    let mut out = io::stdout().lock();
    let mut filter = args.fields;

    if args.file.is_empty() {
        reader = BufReader::new(Box::new(io::stdin()));
        process_lines(reader, &mut out, &mut filter, &sep, &delim);
    } else {
        for path in &args.file {
            reader = match File::open(path) {
                Ok(file) => BufReader::new(Box::new(file)),
                Err(msg) => {
                    eprintln!("{}", msg);
                    std::process::exit(1);
                }
            };
            process_lines(reader, &mut out, &mut filter, &sep, &delim);
        }
    }
}

fn iter_join<'a>(iter: impl Iterator<Item = &'a str>, sep: &str) -> String {
    let mut s = iter
        .fold(String::new(), |mut acc, s| {
            acc.push_str(s);
            acc.push_str(sep);
            acc
        })
        .to_string();
    if !s.is_empty() {
        s.truncate(s.len() - sep.len());
    }
    s
}
