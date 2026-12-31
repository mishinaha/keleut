//! examples/tsvstat.kel と同じ入力を集計する Rust 版。

use std::io::{self, BufRead, Write};
use std::process::ExitCode;

const USAGE: &str = "usage: tsvstat [-h | --help] < input.tsv";

#[derive(Default, Clone)]
struct Column {
    count: usize,
    shortest: usize,
    longest: usize,
    integers: usize,
    total: Option<i64>,
}

impl Column {
    fn add(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        let len = s.chars().count();
        if self.count == 0 || len < self.shortest {
            self.shortest = len;
        }
        self.longest = self.longest.max(len);
        self.count += 1;
        if let Ok(n) = s.parse::<i64>() {
            self.integers += 1;
            self.total = self.total.and_then(|sum| sum.checked_add(n));
        }
    }

    fn report(&self, out: &mut impl Write, name: &str, valid: usize) -> io::Result<()> {
        for c in name.chars() {
            match c {
                '\\' => write!(out, "\\\\")?,
                c if c.is_control() => write!(out, "\\x{:02X}", c as u32)?,
                _ => write!(out, "{c}")?,
            }
        }
        write!(out, "\t{}\t{}\t", valid - self.count, self.count)?;
        if self.count == 0 {
            return writeln!(out, "-\t-\t-\t-");
        }
        write!(
            out,
            "{}\t{}\t{}/{}\t",
            self.shortest, self.longest, self.integers, self.count
        )?;
        match self.total {
            None => writeln!(out, "overflow"),
            Some(_) if self.integers == 0 => writeln!(out, "-"),
            Some(n) => writeln!(out, "{n}"),
        }
    }
}

fn run() -> io::Result<u8> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let [s] = args.as_slice()
        && (s == "-h" || s == "--help")
    {
        writeln!(
            out,
            "{USAGE}\n標準入力の UTF-8 の TSV を読み、先頭行を列名として列ごとに集計します。"
        )?;
        out.flush()?;
        return Ok(0);
    }
    if !args.is_empty() {
        writeln!(io::stderr(), "{USAGE}")?;
        return Ok(64);
    }

    let mut input = io::stdin().lock();
    let mut buf = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut columns = Vec::new();
    let mut rows = 0;
    let mut malformed = 0;
    let mut first = None;
    for number in 1usize.. {
        buf.clear();
        match input.read_until(b'\n', &mut buf) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => {
                writeln!(io::stderr(), "tsvstat: {number} 行目で標準入力を読めません")?;
                return Ok(74);
            }
        }
        if buf.last() == Some(&b'\n') {
            buf.pop();
            if buf.last() == Some(&b'\r') {
                buf.pop();
            }
        }
        let line = match std::str::from_utf8(&buf) {
            Ok(s) => s,
            Err(e) => {
                writeln!(
                    io::stderr(),
                    "tsvstat: {number} 行目のバイト位置 {} で UTF-8 が不正です",
                    e.valid_up_to()
                )?;
                return Ok(65);
            }
        };
        if number == 1 {
            let line = line.strip_prefix('\u{feff}').unwrap_or(line);
            let line = line.strip_prefix("# ").unwrap_or(line);
            names = line.split('\t').map(str::to_owned).collect();
            columns = vec![
                Column {
                    total: Some(0),
                    ..Column::default()
                };
                names.len()
            ];
            continue;
        }
        rows += 1;
        let fields: Vec<_> = line.split('\t').collect();
        if fields.len() != names.len() {
            first.get_or_insert((number, fields.len()));
            malformed += 1;
            continue;
        }
        for (col, field) in columns.iter_mut().zip(fields) {
            col.add(field);
        }
    }
    writeln!(
        out,
        "Rows\t{rows}\nColumns\t{}\nMalformed rows\t{malformed}",
        names.len()
    )?;
    if let Some((number, width)) = first {
        writeln!(
            out,
            "First malformed line\t{number}\nFields on that line\t{width}"
        )?;
    }
    writeln!(
        out,
        "\nColumn\tEmpty\tNon-empty\tMin chars\tMax chars\tIntegers\tSum"
    )?;
    for (name, col) in names.iter().zip(&columns) {
        col.report(&mut out, name, rows - malformed)?;
    }
    out.flush()?;
    Ok(0)
}

fn main() -> ExitCode {
    ExitCode::from(run().unwrap_or(74))
}
