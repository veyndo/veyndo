//! Minimal paginated PDF serializer with WinAnsi Helvetica; snapshot retains complete Unicode originals.
pub fn render(lines: &[String]) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        vec![],
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    ];
    let wrapped = lines
        .iter()
        .flat_map(|s| s.split('\n').flat_map(wrapped))
        .collect::<Vec<_>>();
    let chunks = wrapped.chunks(42).collect::<Vec<_>>();
    let mut pages = vec![];
    for chunk in chunks {
        let page = objects.len() + 1;
        pages.push(format!("{page} 0 R"));
        let content = page + 1;
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {content} 0 R >>").into_bytes());
        let mut stream = b"BT /F1 11 Tf 48 790 Td 17 TL
"
        .to_vec();
        for line in chunk {
            stream.push(b'(');
            for ch in line.chars() {
                let byte = winansi(ch);
                if b"()\\".contains(&byte) {
                    stream.push(b'\\');
                }
                stream.push(byte);
            }
            stream.extend_from_slice(
                b") Tj T*
",
            );
        }
        stream.extend_from_slice(
            b"ET
",
        );
        let mut body = format!(
            "<< /Length {} >>
stream
",
            stream.len()
        )
        .into_bytes();
        body.extend(stream);
        body.extend_from_slice(b"endstream");
        objects.push(body);
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        pages.join(" "),
        pages.len()
    )
    .into_bytes();
    let mut pdf = b"%PDF-1.4
"
    .to_vec();
    let mut offsets = vec![0];
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend(
            format!(
                "{} 0 obj
",
                i + 1
            )
            .as_bytes(),
        );
        pdf.extend(obj);
        pdf.extend_from_slice(
            b"
endobj
",
        );
    }
    let xref = pdf.len();
    pdf.extend(
        format!(
            "xref
0 {}
0000000000 65535 f 
",
            offsets.len()
        )
        .as_bytes(),
    );
    for n in offsets.iter().skip(1) {
        pdf.extend(
            format!(
                "{n:010} 00000 n 
"
            )
            .as_bytes(),
        );
    }
    pdf.extend(
        format!(
            "trailer
<< /Size {} /Root 1 0 R >>
startxref
{xref}
%%EOF
",
            offsets.len()
        )
        .as_bytes(),
    );
    pdf
}

/// A line in rows of at most 90 characters, broken between words and kept in its indentation; a longer word is cut.
fn wrapped(line: &str) -> Vec<String> {
    const WIDTH: usize = 90;
    let indent: String = line.chars().take_while(|ch| *ch == ' ').take(8).collect();
    let mut rows = Vec::new();
    let mut rest: Vec<char> = line.chars().collect();
    while rest.len() > WIDTH {
        let space = rest[..=WIDTH].iter().rposition(|ch| *ch == ' ');
        let end = space.filter(|at| *at > indent.len()).unwrap_or(WIDTH);
        rows.push(rest[..end].iter().collect());
        let next = rest[end..].iter().skip_while(|ch| **ch == ' ');
        rest = indent.chars().chain(next.copied()).collect();
    }
    rows.push(rest.into_iter().collect());
    rows
}

// PDF WinAnsi uses Windows-1252, not Unicode code points, in the 0x80–0x9f range.
// Undefined controls and characters outside this font's repertoire stay explicit fallbacks.
fn winansi(ch: char) -> u8 {
    const SPECIAL: &str = "€\0‚ƒ„…†‡ˆ‰Š‹Œ\0Ž\0\0‘’“”•–—˜™š›œ\0žŸ";
    match ch {
        '\u{20}'..='\u{7e}' | '\u{a0}'..='\u{ff}' => ch as u8,
        '\0' => b'?',
        // French groups its digits with a narrow no-break space.
        '\u{202f}' => 0xa0,
        _ => SPECIAL
            .chars()
            .position(|value| value == ch)
            .map_or(b'?', |index| 0x80 + index as u8),
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn winansi_punctuation_round_trips_in_receipt() {
        let original = "Rechnung – Möbel — „Größe“: 129,00 € • l’été … œ Œ Š š Ž ž Ÿ ™";
        let pdf = super::render(&[original.into()]);
        let text = pdf_extract::extract_text_from_mem(&pdf).unwrap();
        assert!(text.contains(original), "Extracted receipt: {text:?}");
    }

    #[test]
    fn a_long_line_breaks_between_its_words() {
        let tariff = "  39,00 € im Monat, 200 Espressi inklusive. Danach 0,19 € je Espresso. Nie mehr als 1.234,00 € im Monat.";
        let rows = super::wrapped(tariff);
        assert_eq!(rows.len(), 2);
        assert!(
            rows.iter()
                .all(|row| row.starts_with("  ") && row.chars().count() <= 90)
        );
        let words = |text: &str| {
            text.split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        assert_eq!(words(&rows.join(" ")), words(tariff));
        assert_eq!(super::wrapped(""), [""]);
        assert_eq!(super::wrapped(&"x".repeat(200)).len(), 3);
        let french = super::render(&["12\u{202f}500 kWh".into()]);
        let text = pdf_extract::extract_text_from_mem(&french).unwrap();
        assert!(
            text.contains("12\u{a0}500 kWh") || text.contains("12 500 kWh"),
            "{text:?}"
        );
    }

    #[test]
    fn valid_document() {
        let pdf = super::render(&vec!["Rechnung (Test) München".into(); 85]);
        let text = pdf_extract::extract_text_from_mem(&pdf).unwrap();
        assert!(text.contains("Rechnung"));
        assert!(text.contains("München"));
    }
}
