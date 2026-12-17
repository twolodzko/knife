mod filter;
mod parser;
mod split;

use clap::Parser;
use filter::Filter;
use split::Split;
use std::{
    fs::File,
    io::{self, BufRead, BufReader, BufWriter, Read, StdoutLock, Write},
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
type Writer<'a> = BufWriter<StdoutLock<'a>>;

fn process_lines(
    reader: &mut Reader,
    writer: &mut Writer,
    filter: &mut Filter,
    sep: &str,
    delim: &Split,
) {
    let mut buffer = String::new();
    let mut line = String::new();

    loop {
        line.clear();
        buffer.clear();

        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(err) => {
                eprintln!("{}", err);
                continue;
            }
        }
        if line.ends_with('\n') {
            line.pop();
            if line.ends_with('\r') {
                line.pop();
            }
        }

        line_extract(filter, &line, &mut buffer, sep, delim);

        if let Err(err) = writeln!(writer, "{}", buffer) {
            eprintln!("{}", err);
        }
    }
}

fn line_extract(filter: &mut Filter, line: &str, buffer: &mut String, sep: &str, delim: &Split) {
    use Split::*;
    macro_rules! collect {
        ($iter:expr) => {
            if let Some(first) = $iter.next() {
                buffer.push_str(first);
                for s in $iter {
                    buffer.push_str(sep);
                    buffer.push_str(s);
                }
            }
        };
    }
    match delim {
        Chars => {
            let mut iter = filter.filter(line.chars());
            if let Some(first) = iter.next() {
                buffer.push(first);
                for c in iter {
                    buffer.push_str(sep);
                    buffer.push(c);
                }
            }
        }
        Spaces => {
            let mut iter = filter.filter(line.split_whitespace());
            collect!(iter)
        }
        Delim(d) => {
            let mut iter = filter.filter(line.split(d));
            collect!(iter)
        }
    }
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
    let mut writer = BufWriter::new(io::stdout().lock());
    let mut filter = args.fields;

    if args.file.is_empty() {
        reader = BufReader::new(Box::new(io::stdin()));
        process_lines(&mut reader, &mut writer, &mut filter, &sep, &delim);
    } else {
        for path in &args.file {
            reader = match File::open(path) {
                Ok(file) => BufReader::new(Box::new(file)),
                Err(msg) => {
                    eprintln!("{}", msg);
                    std::process::exit(1);
                }
            };
            process_lines(&mut reader, &mut writer, &mut filter, &sep, &delim);
        }
    }
}
