//! Reading a file line by line in a given encoding and collecting matching lines.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use omni_core::Matcher;
use serde::{Deserialize, Serialize};

/// Text encoding of the searched files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Encoding {
    /// Detect by byte order mark (UTF-8/UTF-16), else UTF-16LE if it looks like it, else UTF-8
    Auto,
    Utf8,
    Utf16le,
    Utf16be,
    /// ISO-8859-1 / Windows-1252 single byte text
    Latin1,
}

/// One matching line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub line: usize,
    pub text: String,
}

/// Matches of one file; `hits` holds at most `keep` lines, `count` counts all.
#[derive(Debug, Default)]
pub struct FileHits {
    pub count: usize,
    pub hits: Vec<Hit>,
    /// Position after the last complete line read (bookmark of the incremental mode).
    pub end: FilePos,
}

/// Bookmark of one file: where the next run continues.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilePos {
    /// Byte offset after the last complete line.
    pub offset: u64,
    /// Number of lines before `offset`.
    pub line: usize,
    /// Hash and length of the first bytes, to notice a file replaced under the same name.
    pub fp: u64,
    pub fp_len: u64,
}

/// Bytes hashed for the fingerprint.
const FINGERPRINT_BYTES: u64 = 1024;

/// FNV-1a hash of the first `len` bytes; `None` if the file is shorter.
fn fingerprint(path: &Path, len: u64) -> io::Result<Option<u64>> {
    let mut head = Vec::new();
    File::open(path)?.take(len).read_to_end(&mut head)?;
    if (head.len() as u64) < len {
        return Ok(None);
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in head {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    Ok(Some(hash))
}

/// How to search.
#[derive(Debug, Clone, Copy)]
pub struct Search<'a> {
    pub matchers: &'a [Matcher],
    pub encoding: Encoding,
    /// Keep at most this many hits.
    pub keep: usize,
    /// Continue here (incremental mode); a file that shrank or changed its first bytes is
    /// read from the start.
    pub resume: Option<&'a FilePos>,
    /// Incremental mode: a last line without line break is left for the next run.
    pub complete_lines_only: bool,
}

/// Searches `path` for lines matching any of the matchers.
pub fn search_file(path: &Path, how: Search<'_>) -> io::Result<FileHits> {
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut reader = BufReader::new(file);
    let (encoding, bom) = detect(&mut reader, how.encoding)?;

    let mut pos = bom;
    let mut no = 0;
    if let Some(r) = how.resume {
        let same = r.offset <= size && fingerprint(path, r.fp_len)? == Some(r.fp);
        if same && r.offset > pos {
            reader.seek(SeekFrom::Start(r.offset))?;
            pos = r.offset;
            no = r.line;
        }
    }

    let mut result = FileHits::default();
    let mut visit = |no: usize, line: &str| {
        if how.matchers.iter().any(|m| m.is_match(line)) {
            result.count += 1;
            if result.hits.len() < how.keep {
                result.hits.push(Hit {
                    line: no,
                    text: line.to_owned(),
                });
            }
        }
    };

    let mut end = pos;
    match encoding {
        Encoding::Utf8 | Encoding::Latin1 | Encoding::Auto => {
            let mut buf = Vec::new();
            loop {
                buf.clear();
                let n = reader.read_until(b'\n', &mut buf)?;
                if n == 0 {
                    break;
                }
                let complete = buf.ends_with(b"\n");
                if !complete && how.complete_lines_only {
                    break;
                }
                pos += n as u64;
                no += 1;
                let bytes = trim_eol(&buf);
                let line = if encoding == Encoding::Latin1 {
                    bytes.iter().map(|&b| char::from(b)).collect::<String>()
                } else {
                    String::from_utf8_lossy(bytes).into_owned()
                };
                visit(no, &line);
                if complete {
                    end = pos;
                }
            }
        }
        Encoding::Utf16le | Encoding::Utf16be => {
            let mut bytes = Vec::new();
            reader.read_to_end(&mut bytes)?;
            let (pairs, _odd) = bytes.as_chunks::<2>();
            let units: Vec<u16> = pairs
                .iter()
                .map(|&pair| {
                    if encoding == Encoding::Utf16le {
                        u16::from_le_bytes(pair)
                    } else {
                        u16::from_be_bytes(pair)
                    }
                })
                .collect();
            let mut start = 0;
            for (i, &u) in units.iter().enumerate() {
                if u == u16::from(b'\n') {
                    no += 1;
                    visit(no, &utf16_line(&units[start..i]));
                    start = i + 1;
                    end = pos + 2 * start as u64;
                }
            }
            if start < units.len() && !how.complete_lines_only {
                no += 1;
                visit(no, &utf16_line(&units[start..]));
            }
        }
    }

    let fp_len = end.min(FINGERPRINT_BYTES);
    result.end = FilePos {
        offset: end,
        // in incremental mode only complete lines were counted, so `no` ends at `end`
        line: no,
        fp: fingerprint(path, fp_len)?.unwrap_or(0),
        fp_len,
    };
    Ok(result)
}

/// One UTF-16 line without its line break.
fn utf16_line(units: &[u16]) -> String {
    let units = units.strip_suffix(&[u16::from(b'\r')]).unwrap_or(units);
    String::from_utf16_lossy(units)
}

/// Resolves `Auto` and skips a byte order mark if present; returns the BOM length.
fn detect(reader: &mut BufReader<File>, wanted: Encoding) -> io::Result<(Encoding, u64)> {
    let head = reader.fill_buf()?;
    let (found, bom) = match head {
        [0xEF, 0xBB, 0xBF, ..] => (Encoding::Utf8, 3),
        [0xFF, 0xFE, ..] => (Encoding::Utf16le, 2),
        [0xFE, 0xFF, ..] => (Encoding::Utf16be, 2),
        [a, 0, ..] if *a != 0 => (Encoding::Utf16le, 0),
        _ => (Encoding::Utf8, 0),
    };
    if wanted == Encoding::Auto {
        reader.consume(bom);
        return Ok((found, bom as u64));
    }
    // explicit encoding: still skip its own BOM
    if found == wanted && bom > 0 {
        reader.consume(bom);
        return Ok((wanted, bom as u64));
    }
    Ok((wanted, 0))
}

fn trim_eol(mut b: &[u8]) -> &[u8] {
    if let [rest @ .., b'\n'] = b {
        b = rest;
    }
    if let [rest @ .., b'\r'] = b {
        b = rest;
    }
    b
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use omni_core::MatchMode;

    fn tmp(bytes: &[u8]) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        std::io::Write::write_all(&mut f, bytes).unwrap();
        f
    }

    fn how(matchers: &[Matcher], encoding: Encoding, keep: usize) -> Search<'_> {
        Search {
            matchers,
            encoding,
            keep,
            resume: None,
            complete_lines_only: false,
        }
    }

    fn find(bytes: &[u8], enc: Encoding, pattern: &str) -> FileHits {
        let f = tmp(bytes);
        let m = Matcher::new(pattern, MatchMode::Substring, false).unwrap();
        search_file(f.path(), how(&[m], enc, 10)).unwrap()
    }

    fn utf16(text: &str, le: bool, bom: bool) -> Vec<u8> {
        let mut out = Vec::new();
        if bom {
            out.extend_from_slice(if le { &[0xFF, 0xFE] } else { &[0xFE, 0xFF] });
        }
        for u in text.encode_utf16() {
            out.extend_from_slice(&if le { u.to_le_bytes() } else { u.to_be_bytes() });
        }
        out
    }

    #[test]
    fn utf8_lines_and_numbers() {
        let r = find(
            b"ok\r\nFatal error\nall good\nfatal again",
            Encoding::Auto,
            "FATAL",
        );
        assert_eq!(r.count, 2);
        assert_eq!(
            r.hits[0],
            Hit {
                line: 2,
                text: "Fatal error".into()
            }
        );
        assert_eq!(r.hits[1].line, 4);
    }

    #[test]
    fn utf8_bom_and_invalid_bytes() {
        let r = find(
            b"\xEF\xBB\xBFStart\nbad \xFF byte Fehler\n",
            Encoding::Auto,
            "fehler",
        );
        assert_eq!(r.count, 1);
        assert_eq!(r.hits[0].text, "bad \u{FFFD} byte Fehler");
        let r = find(b"\xEF\xBB\xBFStart", Encoding::Auto, "start");
        assert_eq!(r.hits[0].text, "Start", "BOM must be removed");
    }

    #[test]
    fn utf16_detected() {
        let text = "Zeile 1\r\nGroßer Fehler\r\n";
        assert_eq!(
            find(&utf16(text, true, true), Encoding::Auto, "fehler").count,
            1
        );
        assert_eq!(
            find(&utf16(text, false, true), Encoding::Auto, "fehler").count,
            1
        );
        assert_eq!(
            find(&utf16(text, true, false), Encoding::Auto, "fehler").count,
            1
        );
        assert_eq!(
            find(&utf16(text, false, false), Encoding::Utf16be, "fehler").count,
            1
        );
        let r = find(&utf16(text, true, true), Encoding::Utf16le, "zeile");
        assert_eq!(r.hits[0].text, "Zeile 1");
    }

    #[test]
    fn latin1() {
        let r = find(b"Gr\xF6\xDFe: Fehler\n", Encoding::Latin1, "größe");
        assert_eq!(r.count, 1);
        assert_eq!(r.hits[0].text, "Größe: Fehler");
    }

    #[test]
    fn keep_limits_hits_not_count() {
        let f = tmp(b"x\nx\nx\n");
        let m = Matcher::new("x", MatchMode::Exact, false).unwrap();
        let r = search_file(f.path(), how(&[m], Encoding::Utf8, 2)).unwrap();
        assert_eq!(r.count, 3);
        assert_eq!(r.hits.len(), 2);
    }

    #[test]
    fn empty_file() {
        assert_eq!(find(b"", Encoding::Auto, "x").count, 0);
    }

    /// Incremental search of `f` from `pos`.
    fn resume(f: &tempfile::NamedTempFile, pos: Option<&FilePos>, enc: Encoding) -> FileHits {
        let m = Matcher::new("err", MatchMode::Substring, false).unwrap();
        let mut h = how(std::slice::from_ref(&m), enc, 10);
        h.resume = pos;
        h.complete_lines_only = true;
        search_file(f.path(), h).unwrap()
    }

    fn append(f: &tempfile::NamedTempFile, bytes: &[u8]) {
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(f.path())
            .unwrap();
        std::io::Write::write_all(&mut file, bytes).unwrap();
    }

    #[test]
    fn incremental_appends() {
        let f = tmp(b"err 1\nok\nerr 2 still being writ");
        let r = resume(&f, None, Encoding::Auto);
        assert_eq!(r.count, 1, "incomplete last line is left for later");
        assert_eq!(r.end.offset, 9);
        assert_eq!(r.end.line, 2);
        append(&f, b"ten\nerr 3\n");
        let r2 = resume(&f, Some(&r.end), Encoding::Auto);
        assert_eq!(r2.count, 2);
        assert_eq!(
            r2.hits.iter().map(|h| h.line).collect::<Vec<_>>(),
            [3, 4],
            "line numbers continue"
        );
        let r3 = resume(&f, Some(&r2.end), Encoding::Auto);
        assert_eq!(r3.count, 0);
        assert_eq!(r3.end, r2.end);
    }

    #[test]
    fn incremental_truncated_or_replaced() {
        let f = tmp(b"err 1\nerr 2\n");
        let r = resume(&f, None, Encoding::Auto);
        assert_eq!(r.count, 2);
        // truncated (copytruncate) and a new line written
        std::fs::write(f.path(), b"err x\n").unwrap();
        let r2 = resume(&f, Some(&r.end), Encoding::Auto);
        assert_eq!(r2.count, 1, "smaller than the bookmark: from the start");
        // replaced by another file that is already longer than the bookmark
        std::fs::write(f.path(), b"new file, err a\nerr b\nerr c\n").unwrap();
        let r3 = resume(&f, Some(&r2.end), Encoding::Auto);
        assert_eq!(r3.count, 3, "first bytes differ: from the start");
        assert_eq!(r3.hits[0].line, 1);
    }

    #[test]
    fn incremental_utf16_and_bom() {
        let f = tmp(&utf16("Start\r\nerr 1\r\nhalf", true, true));
        let r = resume(&f, None, Encoding::Auto);
        assert_eq!(r.count, 1);
        assert_eq!(r.end.offset, 2 + 2 * 14, "BOM + two lines incl. CRLF");
        append(&f, &utf16(" err 2\r\nerr 3\r\n", true, false));
        let r2 = resume(&f, Some(&r.end), Encoding::Auto);
        assert_eq!(r2.count, 2);
        assert_eq!(r2.hits[0].text, "half err 2");
        assert_eq!(r2.hits[0].line, 3);

        let g = tmp(b"\xEF\xBB\xBFerr\n");
        let r = resume(&g, None, Encoding::Auto);
        assert_eq!((r.count, r.end.offset), (1, 7));
        assert_eq!(resume(&g, Some(&r.end), Encoding::Auto).count, 0);
    }
}
