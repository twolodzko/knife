mod matcher;
mod parser;

use clap::Parser;
use matcher::Matcher;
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
    /// Join the output fields with the separator. The escaped unicode characters like \t are allowed.
    /// If in doubt, the separator would be used as-is.
    #[arg(
        short,
        long,
        value_name = "STRING",
        allow_hyphen_values = true,
        default_value = " "
    )]
    output_separator: String,

    /// Select those fields, for example, 1,3-5 means fields 1, 3, 4, and 5.
    #[arg(allow_hyphen_values = true)]
    fields: Matcher,

    /// Paths to the files to process, if not given, use Stdin.
    #[arg(trailing_var_arg(true))]
    file: Vec<PathBuf>,
}

type Reader = BufReader<Box<dyn Read>>;

#[inline]
fn process_lines(reader: Reader, out: &mut io::StdoutLock, matcher: &mut Matcher, sep: &str) {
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
            let chunks = line.split_whitespace();
            let fields = matcher.filter(chunks).join(sep);
            if let Err(err) = writeln!(out, "{}", fields) {
                eprintln!("{}", err)
            }
        })
}

fn main() {
    let args = Args::parse();
    let sep = unescape(&args.output_separator).unwrap_or(args.output_separator);

    let mut reader: Reader;
    let mut out = io::stdout().lock();
    let mut matcher = args.fields;

    if args.file.is_empty() {
        reader = BufReader::new(Box::new(io::stdin()));
        process_lines(reader, &mut out, &mut matcher, &sep);
    } else {
        for path in &args.file {
            reader = match File::open(path) {
                Ok(file) => BufReader::new(Box::new(file)),
                Err(msg) => {
                    eprintln!("{}", msg);
                    std::process::exit(1);
                }
            };
            process_lines(reader, &mut out, &mut matcher, &sep);
        }
    }
}
