//! Every format, from made-up files written here.
use rustyrag_core::{Page, Problem};
use rustyrag_ingest::{chunk, extract, supported};
use std::io::Write;
use std::path::{Path, PathBuf};

fn file(name: &str, bytes: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustyrag-ingest-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn read(name: &str, bytes: &[u8]) -> Result<Vec<Page>, Problem> {
    let path = file(name, bytes);
    let result = extract(&path);
    std::fs::remove_file(path).unwrap();
    result
}

fn zip(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, body) in entries {
        w.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(body.as_bytes()).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// Objects numbered from 1; object 1 is the catalog.
fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-1.5\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{body}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for o in offsets {
        out.extend(format!("{o:010} 00000 n \n").bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF",
            objects.len() + 1
        )
        .bytes(),
    );
    out
}

fn stream(dict: &str, body: &str) -> String {
    format!(
        "<< {dict} /Length {} >>\nstream\n{body}\nendstream",
        body.len()
    )
}

/// One page for every content stream; all share the font and the extra resources.
fn pdf_pages(contents: &[&str], resources: &str, extra: &[String]) -> Vec<u8> {
    let first_page = 4 + extra.len();
    let kids: Vec<String> = (0..contents.len())
        .map(|i| format!("{} 0 R", first_page + 2 * i))
        .collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> {resources} >> >>",
            kids.join(" "),
            contents.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
    ];
    objects.extend_from_slice(extra);
    for (i, content) in contents.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /Contents {} 0 R >>",
            first_page + 2 * i + 1
        ));
        objects.push(stream("", content));
    }
    pdf(&objects)
}

#[test]
fn pdf_pages_keep_their_numbers() {
    let pages = read(
        "a.pdf",
        &pdf_pages(
            &[
                "BT /F1 12 Tf 50 800 Td (Faktura cislo 7) Tj ET",
                "",
                "BT /F1 12 Tf 50 800 Td (Druha strana) Tj ET",
            ],
            "",
            &[],
        ),
    )
    .unwrap();
    assert_eq!(pages.len(), 2);
    assert_eq!((pages[0].number, pages[1].number), (Some(1), Some(3)));
    assert!(
        pages[0].text.contains("Faktura cislo 7"),
        "{:?}",
        pages[0].text
    );
    assert_eq!(chunk(&pages)[1].page, Some(3));
}

#[test]
fn scanned_pdf_has_no_text() {
    let image = stream("/Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceGray /BitsPerComponent 8", "abcd");
    let bytes = pdf_pages(
        &["q 500 0 0 700 0 0 cm /Im1 Do Q"],
        "/XObject << /Im1 4 0 R >>",
        &[image],
    );
    assert_eq!(read("scan.pdf", &bytes), Err(Problem::NoText));
}

#[test]
fn hostile_pdfs_do_not_crash() {
    // A form that draws itself.
    let form = stream("/Type /XObject /Subtype /Form /BBox [0 0 10 10]", "/Fm Do");
    let bytes = pdf_pages(&["/Fm Do"], "/XObject << /Fm 4 0 R >>", &[form]);
    assert!(matches!(
        read("loop.pdf", &bytes),
        Err(Problem::Unreadable(_))
    ));
    // A page tree in a circle.
    let circle = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /Parent 3 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R >>".into(),
    ]);
    assert!(matches!(
        read("circle.pdf", &circle),
        Err(Problem::Unreadable(_))
    ));
    // A font that is not there makes pdf-extract panic.
    let bad = pdf_pages(&["BT /Nope 12 Tf (x) Tj ET"], "", &[]);
    assert!(matches!(
        read("font.pdf", &bad),
        Err(Problem::Unreadable(_))
    ));
}

#[test]
fn docx_keeps_order_tables_and_diacritics() {
    let body = r#"<?xml version="1.0"?><w:document xmlns:w="w" xmlns:mc="mc"><w:body>
        <w:p><w:r><w:t>Zmluva o </w:t></w:r><w:r><w:t xml:space="preserve">dielo &amp; údržbe &#353;</w:t></w:r></w:p>
        <w:tbl><w:tr><w:tc><w:p><w:r><w:t>Položka</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Cena</w:t></w:r></w:p></w:tc></w:tr>
               <w:tr><w:tc><w:p><w:r><w:t>Ťažná sila</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>12,50 €</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
        <w:p><w:r><mc:AlternateContent><mc:Choice><w:t>Koniec</w:t></mc:Choice><mc:Fallback><w:t>Koniec</w:t></mc:Fallback></mc:AlternateContent></w:r></w:p>
        </w:body></w:document>"#;
    let pages = read("z.docx", &zip(&[("word/document.xml", body)])).unwrap();
    assert_eq!(
        pages[0].text,
        "Zmluva o dielo & údržbe š\n\nPoložka | Cena\nŤažná sila | 12,50 €\n\nKoniec"
    );
    assert_eq!(pages[0].number, None);
}

fn xlsx(sheet: &str) -> Vec<u8> {
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    zip(&[
        (
            "_rels/.rels",
            &format!(
                r#"<Relationships><Relationship Id="rId1" Type="{rel}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
            ),
        ),
        (
            "xl/workbook.xml",
            &format!(
                r#"<workbook xmlns:r="{rel}"><sheets><sheet name="Mzdy 2025" sheetId="1" r:id="rId1"/></sheets></workbook>"#
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels",
            &format!(
                r#"<Relationships><Relationship Id="rId1" Type="{rel}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{rel}/styles" Target="styles.xml"/></Relationships>"#
            ),
        ),
        (
            "xl/styles.xml",
            r#"<styleSheet><cellXfs><xf numFmtId="0"/><xf numFmtId="14"/></cellXfs></styleSheet>"#,
        ),
        ("xl/worksheets/sheet1.xml", sheet),
    ])
}

fn text_cell(at: &str, value: &str) -> String {
    format!(r#"<c r="{at}" t="inlineStr"><is><t>{value}</t></is></c>"#)
}

#[test]
fn xlsx_rows_carry_column_names() {
    let sheet = format!(
        r#"<worksheet><sheetData><row r="1">{}</row><row r="3">{}{}{}</row><row r="4">{}<c r="B4"><v>0.30000000000000004</v></c><c r="C4" s="1"><v>45721</v></c></row>
        <row r="1048576"><c r="XFD1048576"><v>9</v></c></row></sheetData></worksheet>"#,
        text_cell("A1", "Prehľad miezd"),
        text_cell("A3", "Meno"),
        text_cell("B3", "Suma"),
        text_cell("C3", "Dátum"),
        text_cell("A4", "Žofia Vzorová"),
    );
    let pages = read("m.xlsx", &xlsx(&sheet)).unwrap();
    assert_eq!(pages[0].label.as_deref(), Some("Mzdy 2025"));
    assert_eq!(
        pages[0].text,
        "Prehľad miezd\nMeno: Žofia Vzorová; Suma: 0.3; Dátum: 5.3.2025\n9"
    );
}

#[test]
fn ods_rows_carry_column_names() {
    let cell = |v: &str| {
        format!(
            r#"<table:table-cell office:value-type="string"><text:p>{v}</text:p></table:table-cell>"#
        )
    };
    let content = format!(
        r#"<office:document-content xmlns:office="o" xmlns:table="t" xmlns:text="x"><office:body><office:spreadsheet><table:table table:name="Sklad">
        <table:table-row>{}{}</table:table-row><table:table-row>{}<table:table-cell office:value-type="float" office:value="4"><text:p>4</text:p></table:table-cell></table:table-row>
        </table:table></office:spreadsheet></office:body></office:document-content>"#,
        cell("Tovar"),
        cell("Kusy"),
        cell("Skrutky"),
    );
    let ods = zip(&[
        ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
        ("content.xml", &content),
        ("META-INF/manifest.xml", "<manifest:manifest/>"),
    ]);
    let pages = read("s.ods", &ods).unwrap();
    assert_eq!(
        (pages[0].label.as_deref(), pages[0].text.as_str()),
        (Some("Sklad"), "Tovar: Skrutky; Kusy: 4")
    );
}

#[test]
fn csv_detects_delimiter_and_quotes() {
    let want = "Názov: Papier, biely; Cena: 3,50; Poznámka: \"A4\" hrubý";
    let semicolon = "Názov;Cena;Poznámka\r\nPapier, biely;3,50;\"\"\"A4\"\" hrubý\"\r\n";
    let comma = "Názov,Cena,Poznámka\n\"Papier, biely\",\"3,50\",\"\"\"A4\"\"\nhrubý\"\n";
    let tab = "Názov\tCena\tPoznámka\nPapier, biely\t3,50\t\"\"\"A4\"\" hrubý\"\n";
    for (name, text) in [("a.csv", semicolon), ("b.csv", comma), ("c.csv", tab)] {
        assert_eq!(read(name, text.as_bytes()).unwrap()[0].text, want, "{name}");
    }
}

#[test]
fn text_encodings() {
    let text = "Účtovná závierka: ľščťžýáíé ŽŠČ ôäňďĺŕ";
    let windows = encoding_rs::WINDOWS_1250.encode(text).0.into_owned();
    let mut bom = vec![0xEF, 0xBB, 0xBF];
    bom.extend(text.bytes());
    let mut le = vec![0xFF, 0xFE];
    le.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    let be: Vec<u8> = std::iter::once(0xFEFF)
        .chain(text.encode_utf16())
        .flat_map(u16::to_be_bytes)
        .collect();
    for bytes in [text.as_bytes(), &windows, &bom, &le, &be] {
        assert_eq!(read("t.txt", bytes).unwrap()[0].text, text);
    }
    assert_eq!(
        read("n.MD", b"# Nadpis\r\n\r\n\r\n\r\ntext").unwrap()[0].text,
        "# Nadpis\n\ntext"
    );
}

#[test]
fn problems() {
    assert_eq!(
        extract(Path::new("/no/such/file.pdf")),
        Err(Problem::Missing)
    );
    assert_eq!(read("a.exe", b"x"), Err(Problem::Unsupported));
    assert!(supported(Path::new("A.XLSX")) && !supported(Path::new("a")));
    assert_eq!(read("e.txt", b""), Err(Problem::NoText));
    assert_eq!(
        read("e.docx", &zip(&[("word/document.xml", "<w:document/>")])),
        Err(Problem::NoText)
    );
    assert!(matches!(
        read("bin.txt", &[0, 0, 0, 0, 1, 2]),
        Err(Problem::Unreadable(_))
    ));
}

#[test]
fn damaged_files_never_panic() {
    let samples = [
        ("pdf", pdf_pages(&["BT /F1 12 Tf (ahoj) Tj ET"], "", &[])),
        (
            "docx",
            zip(&[("word/document.xml", "<w:p><w:t>ahoj</w:t></w:p>")]),
        ),
        (
            "xlsx",
            xlsx("<worksheet><sheetData><row><c><v>1</v></c></row></sheetData></worksheet>"),
        ),
        ("ods", zip(&[("content.xml", "<a/>")])),
        (
            "xls",
            vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, 0, 0, 0, 0],
        ),
        ("csv", b"a;\"b\n;;\"".to_vec()),
    ];
    for (ext, good) in samples {
        let name = format!("d.{ext}");
        if ext != "csv" {
            for junk in [&b"not this kind of file"[..], b"", &good[..good.len() / 2]] {
                let result = read(&name, junk);
                // A PDF cut in half may still be readable.
                assert!(result.is_err() || ext == "pdf", "{name}: {result:?}");
            }
        }
        // Flipped and removed bytes: any answer will do, as long as one comes back.
        for i in (0..good.len()).step_by(7) {
            let mut bad = good.clone();
            bad[i] ^= 0x55;
            let _ = read(&name, &bad);
            bad.remove(i);
            let _ = read(&name, &bad);
        }
    }
}

#[test]
fn zip_bomb_is_refused() {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    w.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    let block = vec![b' '; 1 << 20];
    for _ in 0..301 {
        w.write_all(&block).unwrap();
    }
    let bytes = w.finish().unwrap().into_inner();
    assert!(matches!(
        read("bomb.docx", &bytes),
        Err(Problem::Unreadable(_))
    ));
}
