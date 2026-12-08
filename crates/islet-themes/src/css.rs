//! Finding the `url(…)` references in a theme's stylesheet, so they can
//! be pointed at the files they name.

/// Calls `resolve` with the address in every `url(…)` of `css` and puts
/// its answer in place of the address: `Some` replaces it, `None` keeps
/// the reference as it was. Comments and quoted strings are skipped, so
/// a `url(` inside them is left alone, and so is a reference whose
/// address holds an escape, since its meaning would need unescaping.
///
/// # Errors
///
/// Stops at the first error from `resolve` and returns it.
pub fn rewrite_urls<E>(
    css: &str,
    mut resolve: impl FnMut(&str) -> Result<Option<String>, E>,
) -> Result<String, E> {
    let bytes = css.as_bytes();
    let mut out = String::with_capacity(css.len());
    // Start of the text not copied to `out` yet.
    let mut copied = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i = css[i + 2..]
                    .find("*/")
                    .map_or(bytes.len(), |end| i + 2 + end + 2);
            }
            quote @ (b'"' | b'\'') => i = skip_string(bytes, i + 1, quote),
            b'u' | b'U' if starts_url(bytes, i) => {
                let Some(found) = read_url(css, i + 4) else {
                    i += 4;
                    continue;
                };
                if let Some(address) = resolve(found.address)? {
                    out.push_str(&css[copied..i]);
                    out.push_str("url(\"");
                    out.push_str(&address);
                    out.push_str("\")");
                    copied = found.end;
                }
                i = found.end;
            }
            _ => i += 1,
        }
    }
    out.push_str(&css[copied..]);
    Ok(out)
}

/// Whether `url(` starts at `i` as a function of its own, not as the end
/// of a longer name like `my-url(`.
fn starts_url(bytes: &[u8], i: usize) -> bool {
    let ident = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b >= 0x80;
    bytes.len() >= i + 4
        && bytes[i..i + 4].eq_ignore_ascii_case(b"url(")
        && (i == 0 || !ident(bytes[i - 1]))
}

/// The index just past the string that opened with `quote` before
/// `start`. Strings end at their closing quote or, if unclosed, at the
/// end of the line.
fn skip_string(bytes: &[u8], start: usize, quote: u8) -> usize {
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'\n' => return i,
            b if b == quote => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// A `url(…)` reference.
struct Url<'a> {
    address: &'a str,
    /// Index just past its closing parenthesis.
    end: usize,
}

/// Reads the reference whose address starts at `start`, just after
/// `url(`, or `None` if it is not one this can rewrite.
fn read_url(css: &str, start: usize) -> Option<Url<'_>> {
    let rest = &css[start..];
    let inner = rest.trim_start();
    let offset = start + (rest.len() - inner.len());
    let (address, after) = match inner.as_bytes().first()? {
        &quote @ (b'"' | b'\'') => {
            let close = inner[1..].find(char::from(quote))?;
            (&inner[1..=close], offset + close + 2)
        }
        _ => {
            let close = inner.find(')')?;
            (inner[..close].trim_end(), offset + close)
        }
    };
    let tail = &css[after..];
    let end = after + (tail.len() - tail.trim_start().len());
    if css.as_bytes().get(end) != Some(&b')') {
        return None;
    }
    let plain = !address.is_empty()
        && !address
            .bytes()
            .any(|b| matches!(b, b'\\' | b'"' | b'\'' | b'(' | b'\n') || b.is_ascii_whitespace());
    plain.then_some(Url {
        address,
        end: end + 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `css` with every address the test resolves written in capitals,
    /// and the addresses seen.
    fn shout(css: &str) -> (String, Vec<String>) {
        let mut seen = Vec::new();
        let out = rewrite_urls::<()>(css, |address| {
            seen.push(address.to_owned());
            Ok(Some(address.to_uppercase()))
        })
        .expect("rewrite");
        (out, seen)
    }

    #[test]
    fn rewrites_every_form_of_url() {
        let (out, seen) = shout(
            ".a { background: url(a.png) } .b { background: url( 'b.png' ) } \
             .c { background: URL(\"c.png\") }",
        );
        assert_eq!(
            out,
            ".a { background: url(\"A.PNG\") } .b { background: url(\"B.PNG\") } \
             .c { background: url(\"C.PNG\") }"
        );
        assert_eq!(seen, ["a.png", "b.png", "c.png"]);
    }

    #[test]
    fn keeps_what_it_is_told_to_keep() {
        let css = "a { b: url(x.png), url(y.png) }";
        let out = rewrite_urls::<()>(css, |address| {
            Ok((address == "y.png").then(|| "z.png".to_owned()))
        })
        .expect("rewrite");
        assert_eq!(out, "a { b: url(x.png), url(\"z.png\") }");
    }

    #[test]
    fn skips_comments_strings_and_other_functions() {
        let css = "/* url(a.png) */ a::after { content: \"url(b.png)\" } \
                   b { c: my-url(c.png); d: 'it\\'s url(d.png)' } é url(e.png)";
        let (out, seen) = shout(css);
        assert_eq!(seen, ["e.png"]);
        assert!(out.ends_with("é url(\"E.PNG\")"));
        assert!(out.starts_with("/* url(a.png) */"));
    }

    #[test]
    fn leaves_what_it_cannot_read() {
        for css in [
            "a { b: url(a b.png) }",
            "a { b: url(\"a\\\".png\") }",
            "a { b: url(a\\(.png) }",
            "a { b: url() }",
            "a { b: url(\"a.png\" x) }",
            "a { b: url(a.png",
            "a { b: url(\"a.png",
            "/* url(a.png)",
            "a { content: \"url(a.png)",
        ] {
            let (out, seen) = shout(css);
            assert_eq!(out, css, "{css:?}");
            assert!(seen.is_empty(), "{css:?}");
        }
    }

    #[test]
    fn stops_at_the_first_error() {
        let mut calls = 0;
        let result = rewrite_urls(".a { b: url(a.png) } .c { d: url(e.png) }", |_| {
            calls += 1;
            Err("missing")
        });
        assert_eq!(result, Err("missing"));
        assert_eq!(calls, 1);
    }
}
