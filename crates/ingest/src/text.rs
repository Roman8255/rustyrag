use rustyrag_core::Problem;

/// Bytes of a text file as a string: UTF-8, UTF-16, else Windows-1250.
pub fn decode(bytes: &[u8]) -> Result<String, Problem> {
    use encoding_rs::{UTF_16BE, UTF_16LE, UTF_8, WINDOWS_1250};
    let encoding = match bytes {
        [0xEF, 0xBB, 0xBF, ..] => UTF_8,
        [0xFF, 0xFE, ..] => UTF_16LE,
        [0xFE, 0xFF, ..] => UTF_16BE,
        // UTF-16 without a mark: every other byte of plain letters is zero.
        _ => {
            let head = &bytes[..bytes.len().min(4096)];
            let zeros = |odd: usize| {
                head.iter()
                    .skip(odd)
                    .step_by(2)
                    .filter(|&&b| b == 0)
                    .count()
            };
            let (even, odd) = (zeros(0), zeros(1));
            if odd > head.len() / 8 && even * 4 < odd {
                UTF_16LE
            } else if even > head.len() / 8 && odd * 4 < even {
                UTF_16BE
            } else if even + odd > 0 {
                return Err(Problem::Unreadable("this is not a text file".into()));
            } else if std::str::from_utf8(bytes).is_ok() {
                UTF_8
            } else {
                WINDOWS_1250
            }
        }
    };
    Ok(encoding.decode(bytes).0.into_owned())
}

/// Unix line ends, no control characters, no trailing blanks, at most one empty line in a row.
pub fn clean(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(text.len());
    let mut blank = false;
    for line in text.split('\n') {
        let line: String = line
            .chars()
            .map(|c| if c == '\t' || c == '\u{a0}' { ' ' } else { c })
            .filter(|&c| !c.is_control() && c != '\u{ad}' && c != '\u{feff}')
            .collect();
        let line = line.trim_end();
        if line.is_empty() {
            blank = !out.is_empty();
            continue;
        }
        if !out.is_empty() {
            out.push_str(if blank { "\n\n" } else { "\n" });
        }
        blank = false;
        out.push_str(line);
    }
    out
}
