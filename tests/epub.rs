use std::io::{Cursor, Read};

use app::support::epub::{Epub, Section, xhtml};
use laravel::time::Timestamp;
use xmlparser::{ElementEnd, Token, Tokenizer};
use zip::{CompressionMethod, ZipArchive};

fn book<'a>(cover: Option<&'a [u8]>, chapters: Vec<Section<'a>>) -> Epub<'a> {
    Epub {
        identifier: "https://example.com/stories/the-lighthouse/books/1",
        title: "The Lighthouse & the Sea",
        author: "A. \"Keeper\" Writer",
        language: "en",
        modified: "2026-12-07T10:30:00Z".parse::<Timestamp>().expect("a moment"),
        cover,
        chapters,
    }
}

fn two_chapters() -> Vec<Section<'static>> {
    vec![
        Section {
            title: "Arrival",
            body: "<p>The boat left him on the rock.</p>",
        },
        Section {
            title: "The lamp <at> night",
            body: "<h2>Night</h2><p>The lamp turned.<br>It kept turning.</p><hr><p>Dawn&nbsp;came.</p>",
        },
    ]
}

fn open(epub: &Epub) -> ZipArchive<Cursor<Vec<u8>>> {
    ZipArchive::new(Cursor::new(epub.write().expect("an epub"))).expect("a zip archive")
}

fn names(archive: &ZipArchive<Cursor<Vec<u8>>>) -> Vec<String> {
    archive
        .file_names()
        .map(|name| name.expect("a name").into_owned())
        .collect()
}

fn file(archive: &mut ZipArchive<Cursor<Vec<u8>>>, name: &str) -> String {
    let mut text = String::new();
    archive
        .by_name(name)
        .unwrap_or_else(|_| panic!("{name} is not in the book"))
        .read_to_string(&mut text)
        .expect("text");

    text
}

/// Fails unless every element is closed in the order it was opened, as XML asks.
#[track_caller]
fn assert_well_formed(name: &str, xml: &str) {
    let mut open = Vec::new();

    for token in Tokenizer::from(xml) {
        match token.unwrap_or_else(|error| panic!("{name} is not XML: {error}\n\n{xml}")) {
            Token::ElementStart { local, .. } => open.push(local.as_str()),
            Token::ElementEnd {
                end: ElementEnd::Empty, ..
            } => {
                open.pop();
            }
            Token::ElementEnd {
                end: ElementEnd::Close(_, local),
                ..
            } => assert_eq!(
                open.pop(),
                Some(local.as_str()),
                "{name} closes the wrong element\n\n{xml}"
            ),
            _ => {}
        }
    }

    assert!(open.is_empty(), "{name} leaves {open:?} open\n\n{xml}");
    assert!(
        !xml.contains("&nbsp;"),
        "{name} uses a name that XML does not know\n\n{xml}"
    );
}

#[test]
fn an_epub_begins_with_its_type_uncompressed() {
    let bytes = book(None, two_chapters()).write().expect("an epub");

    // An e-reader looks for the type at a fixed place, right after the name of the first file.
    assert_eq!(&bytes[..4], b"PK\x03\x04");
    assert_eq!(&bytes[28..30], [0, 0], "the first file has extra fields");
    assert_eq!(&bytes[30..58], b"mimetypeapplication/epub+zip");

    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("a zip archive");
    let first = archive.by_index(0).expect("a first file");

    assert_eq!(first.name().expect("a name"), "mimetype");
    assert_eq!(first.compression(), CompressionMethod::Stored);
}

#[test]
fn an_epub_holds_a_page_for_every_chapter_in_reading_order() {
    let mut archive = open(&book(None, two_chapters()));

    assert_eq!(
        names(&archive),
        [
            "mimetype",
            "META-INF/container.xml",
            "OEBPS/package.opf",
            "OEBPS/nav.xhtml",
            "OEBPS/toc.ncx",
            "OEBPS/style.css",
            "OEBPS/title.xhtml",
            "OEBPS/chapter-001.xhtml",
            "OEBPS/chapter-002.xhtml",
        ]
    );

    let package = file(&mut archive, "OEBPS/package.opf");

    for line in [
        r#"<dc:identifier id="book-id">https://example.com/stories/the-lighthouse/books/1</dc:identifier>"#,
        "<dc:title>The Lighthouse &amp; the Sea</dc:title>",
        "<dc:creator>A. &quot;Keeper&quot; Writer</dc:creator>",
        "<dc:language>en</dc:language>",
        r#"<meta property="dcterms:modified">2026-12-07T10:30:00Z</meta>"#,
        r#"<item id="chapter-2" href="chapter-002.xhtml" media-type="application/xhtml+xml"/>"#,
    ] {
        assert!(package.contains(line), "{line} is not in\n\n{package}");
    }

    let order: Vec<&str> = package
        .lines()
        .filter(|line| line.contains("<itemref"))
        .map(str::trim)
        .collect();

    assert_eq!(
        order,
        [
            r#"<itemref idref="title"/>"#,
            r#"<itemref idref="chapter-1"/>"#,
            r#"<itemref idref="chapter-2"/>"#,
        ]
    );
    assert!(
        !package.contains("cover"),
        "a book without a cover names one\n\n{package}"
    );

    let title = file(&mut archive, "OEBPS/title.xhtml");

    assert!(title.contains("<h1>The Lighthouse &amp; the Sea</h1>"));
    assert!(title.contains("<p>A. &quot;Keeper&quot; Writer</p>"));
}

#[test]
fn an_epub_has_a_table_of_contents_for_new_and_old_readers() {
    let mut archive = open(&book(None, two_chapters()));
    let contents = file(&mut archive, "OEBPS/nav.xhtml");
    let older = file(&mut archive, "OEBPS/toc.ncx");

    assert!(contents.contains(r#"<nav epub:type="toc">"#));
    assert!(contents.contains(r#"<li><a href="chapter-001.xhtml">Arrival</a></li>"#));
    assert!(contents.contains(r#"<li><a href="chapter-002.xhtml">The lamp &lt;at&gt; night</a></li>"#));

    assert!(older.contains(r#"<meta name="dtb:uid" content="https://example.com/stories/the-lighthouse/books/1"/>"#));
    assert!(older.contains(r#"<navPoint id="chapter-2" playOrder="2">"#));
    assert!(older.contains("<navLabel><text>The lamp &lt;at&gt; night</text></navLabel>"));
    assert!(older.contains(r#"<content src="chapter-002.xhtml"/>"#));
}

#[test]
fn an_epub_with_a_cover_opens_with_it() {
    let mut archive = open(&book(Some(b"a jpeg image"), two_chapters()));
    let mut image = Vec::new();
    archive
        .by_name("OEBPS/cover.jpg")
        .expect("a cover")
        .read_to_end(&mut image)
        .expect("bytes");

    assert_eq!(image, b"a jpeg image");
    assert!(file(&mut archive, "OEBPS/cover.xhtml").contains(r#"<img src="cover.jpg" alt="Cover"/>"#));

    let package = file(&mut archive, "OEBPS/package.opf");

    assert!(package.contains(r#"<meta name="cover" content="cover-image"/>"#));
    assert!(
        package
            .contains(r#"<item id="cover-image" href="cover.jpg" media-type="image/jpeg" properties="cover-image"/>"#)
    );

    let first = package.lines().find(|line| line.contains("<itemref")).map(str::trim);

    assert_eq!(first, Some(r#"<itemref idref="cover"/>"#));
}

#[test]
fn a_chapter_is_a_page_with_its_title_and_its_text() {
    let mut archive = open(&book(None, two_chapters()));
    let page = file(&mut archive, "OEBPS/chapter-002.xhtml");

    assert!(page.contains(r#"xml:lang="en" lang="en""#));
    assert!(page.contains("<title>The lamp &lt;at&gt; night</title>"));
    assert!(page.contains("<h1>The lamp &lt;at&gt; night</h1>"));
    assert!(
        page.contains("<h2>Night</h2><p>The lamp turned.<br/>It kept turning.</p><hr/><p>Dawn&#160;came.</p>"),
        "{page}"
    );
}

#[test]
fn the_text_of_the_editor_becomes_xhtml() {
    assert_eq!(
        xhtml("<p>One<br>two</p><hr><p>three</p>"),
        "<p>One<br/>two</p><hr/><p>three</p>"
    );
    assert_eq!(
        xhtml("<p>Wind&nbsp;came, salt &amp; cold.</p>"),
        "<p>Wind&#160;came, salt &amp; cold.</p>"
    );
    assert_eq!(xhtml("<p>5 &lt; 7 &gt; 3</p>"), "<p>5 &lt; 7 &gt; 3</p>");
    assert_eq!(
        xhtml("<p>Before</p><script>alert(1)</script><p onclick=\"x()\">After</p>"),
        "<p>Before</p><p>After</p>"
    );
    assert_eq!(
        xhtml("<p><a href=\"https://example.com/?a=1&b=<2>\">A \"link\"</a></p>"),
        concat!(
            "<p><a href=\"https://example.com/?a=1&amp;b=&lt;2&gt;\" rel=\"noopener noreferrer nofollow\">",
            "A \"link\"</a></p>",
        )
    );
}

#[test]
fn every_page_of_an_epub_is_well_formed() {
    let chapters = vec![
        Section {
            title: "Salt & \"storm\" <one>",
            body: concat!(
                "<h2>Night</h2><h3>Later</h3><p>She <strong>ran</strong>, <em>fast</em>, <u>far</u> and <s>alone</s>.",
                "<br>No one followed.</p><blockquote><p>Come home.</p></blockquote>",
                "<ul><li><p>bread</p></li></ul><ol><li><p>first</p></li></ol><hr>",
                "<p>Wind&nbsp;came. 5 < 7 & 7 > 5. Caf\u{e9}, na\u{ef}ve, \u{65e5}\u{672c}.</p>",
                "<p><a href=\"https://example.com/?a=1&b=<2>&c='3'\">A link</a></p>",
                "<p>Never closed<br><img src=x onerror=alert(1)>",
            ),
        },
        Section {
            title: "Empty",
            body: "",
        },
    ];
    let mut archive = open(&book(Some(b"a jpeg image"), chapters));

    for name in names(&archive) {
        if name.ends_with(".xhtml") || name.ends_with(".opf") || name.ends_with(".ncx") || name.ends_with(".xml") {
            let xml = file(&mut archive, &name);

            assert_well_formed(&name, &xml);
        }
    }
}
