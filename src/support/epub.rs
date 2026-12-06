use std::io::{Cursor, Write};

use laravel::time::{Dates, Timestamp};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::support::rich_text;

/// A book to write as an EPUB file, which e-readers and reading apps open.
pub struct Epub<'a> {
    /// What tells this book apart from every other book, such as its address.
    pub identifier: &'a str,
    pub title: &'a str,
    pub author: &'a str,
    /// The language of the text as a code, such as `en` or `nl`.
    pub language: &'a str,
    pub modified: Timestamp,
    /// A JPEG image.
    pub cover: Option<&'a [u8]>,
    pub chapters: Vec<Section<'a>>,
}

/// A chapter of a book, with its text as the HTML of the editor.
pub struct Section<'a> {
    pub title: &'a str,
    pub body: &'a str,
}

const CONTAINER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/package.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>
"#;

const STYLE: &str = "\
body { margin: 0 5%; line-height: 1.5; }
h1, h2, h3 { line-height: 1.2; }
h1 { margin: 2em 0 1.5em; text-align: center; }
blockquote { margin: 1em 1.5em; }
hr { width: 30%; margin: 2em auto; }
.cover { margin: 0; text-align: center; }
.cover img { max-width: 100%; max-height: 100%; }
.title-page { margin-top: 30%; text-align: center; }
.title-page p { font-size: 1.2em; }
";

impl Epub<'_> {
    /// The EPUB file: a zip archive with a page for every chapter, a table of contents
    /// and a list of everything in it.
    pub fn write(&self) -> laravel::Result<Vec<u8>> {
        let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
        let packed = SimpleFileOptions::default();

        // A reader recognises an EPUB by this first file, which is not compressed.
        archive.start_file("mimetype", packed.compression_method(CompressionMethod::Stored))?;
        archive.write_all(b"application/epub+zip")?;

        let mut add = |name: &str, content: &[u8]| -> laravel::Result<()> {
            archive.start_file(name, packed)?;

            Ok(archive.write_all(content)?)
        };

        add("META-INF/container.xml", CONTAINER.as_bytes())?;
        add("OEBPS/package.opf", self.package().as_bytes())?;
        add("OEBPS/nav.xhtml", self.contents().as_bytes())?;
        add("OEBPS/toc.ncx", self.ncx().as_bytes())?;
        add("OEBPS/style.css", STYLE.as_bytes())?;

        if let Some(cover) = self.cover {
            add("OEBPS/cover.jpg", cover)?;
            add("OEBPS/cover.xhtml", self.cover_page().as_bytes())?;
        }

        add("OEBPS/title.xhtml", self.title_page().as_bytes())?;

        for (number, chapter) in (1..).zip(&self.chapters) {
            add(
                &format!("OEBPS/{}", file_of(number)),
                self.chapter_page(chapter).as_bytes(),
            )?;
        }

        Ok(archive.finish()?.into_inner())
    }

    /// The list of every file in the book and the order to read them in.
    fn package(&self) -> String {
        let mut cover = "";
        let mut items = String::new();
        let mut order = String::new();

        if self.cover.is_some() {
            // Older readers find the cover through this line.
            cover = "
    <meta name=\"cover\" content=\"cover-image\"/>";
            items.push_str(concat!(
                r#"    <item id="cover-image" href="cover.jpg" media-type="image/jpeg" properties="cover-image"/>"#,
                "
",
                r#"    <item id="cover" href="cover.xhtml" media-type="application/xhtml+xml"/>"#,
                "
",
            ));
            order.push_str(
                "    <itemref idref=\"cover\"/>
",
            );
        }

        items.push_str(
            "    <item id=\"title\" href=\"title.xhtml\" media-type=\"application/xhtml+xml\"/>
",
        );
        order.push_str(
            "    <itemref idref=\"title\"/>
",
        );

        for number in 1..=self.chapters.len() {
            items.push_str(&format!(
                "    <item id=\"chapter-{number}\" href=\"{}\" media-type=\"application/xhtml+xml\"/>
",
                file_of(number),
            ));
            order.push_str(&format!(
                "    <itemref idref=\"chapter-{number}\"/>
"
            ));
        }

        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="book-id" xml:lang="{language}">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="book-id">{identifier}</dc:identifier>
    <dc:title>{title}</dc:title>
    <dc:creator>{author}</dc:creator>
    <dc:language>{language}</dc:language>
    <meta property="dcterms:modified">{modified}</meta>{cover}
  </metadata>
  <manifest>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
    <item id="style" href="style.css" media-type="text/css"/>
{items}  </manifest>
  <spine toc="ncx">
{order}  </spine>
</package>
"#,
            language = text(self.language),
            identifier = text(self.identifier),
            title = text(self.title),
            author = text(self.author),
            modified = self.modified.format("%Y-%m-%dT%H:%M:%SZ"),
        )
    }

    /// The table of contents.
    fn contents(&self) -> String {
        let mut entries = String::new();

        for (number, chapter) in (1..).zip(&self.chapters) {
            entries.push_str(&format!(
                "      <li><a href=\"{}\">{}</a></li>\n",
                file_of(number),
                text(chapter.title),
            ));
        }

        self.page(
            "Contents",
            &format!("<nav epub:type=\"toc\">\n    <h1>Contents</h1>\n    <ol>\n{entries}    </ol>\n  </nav>"),
        )
    }

    /// The table of contents in the form that readers from before EPUB 3 look for.
    fn ncx(&self) -> String {
        let mut points = String::new();

        for (number, chapter) in (1..).zip(&self.chapters) {
            points.push_str(&format!(
                concat!(
                    "    <navPoint id=\"chapter-{number}\" playOrder=\"{number}\">\n",
                    "      <navLabel><text>{title}</text></navLabel>\n",
                    "      <content src=\"{file}\"/>\n",
                    "    </navPoint>\n",
                ),
                number = number,
                title = text(chapter.title),
                file = file_of(number),
            ));
        }

        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1" xml:lang="{language}">
  <head>
    <meta name="dtb:uid" content="{identifier}"/>
  </head>
  <docTitle><text>{title}</text></docTitle>
  <navMap>
{points}  </navMap>
</ncx>
"#,
            language = text(self.language),
            identifier = text(self.identifier),
            title = text(self.title),
        )
    }

    fn cover_page(&self) -> String {
        self.page(
            self.title,
            "<section epub:type=\"cover\" class=\"cover\">\n    <img src=\"cover.jpg\" alt=\"Cover\"/>\n  </section>",
        )
    }

    fn title_page(&self) -> String {
        self.page(
            self.title,
            &format!(
                "<section epub:type=\"titlepage\" class=\"title-page\">\n    <h1>{}</h1>\n    <p>{}</p>\n  </section>",
                text(self.title),
                text(self.author),
            ),
        )
    }

    fn chapter_page(&self, chapter: &Section) -> String {
        self.page(
            chapter.title,
            &format!(
                "<section epub:type=\"chapter\">\n    <h1>{}</h1>\n{}\n  </section>",
                text(chapter.title),
                xhtml(chapter.body),
            ),
        )
    }

    fn page(&self, title: &str, body: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" xml:lang="{language}" lang="{language}">
<head>
  <meta charset="utf-8"/>
  <title>{title}</title>
  <link rel="stylesheet" type="text/css" href="style.css"/>
</head>
<body>
  {body}
</body>
</html>
"#,
            language = text(self.language),
            title = text(title),
        )
    }
}

/// Whether this is a code for a language as e-readers know them, such as `en`, `nl` or `pt-BR`.
pub fn is_language(code: &str) -> bool {
    let mut parts = code.split('-');
    let letters = |part: &str| part.chars().all(|character| character.is_ascii_alphabetic());
    let letters_and_digits = |part: &str| part.chars().all(|character| character.is_ascii_alphanumeric());

    parts
        .next()
        .is_some_and(|language| matches!(language.len(), 2 | 3) && letters(language))
        && parts.all(|part| matches!(part.len(), 1..=8) && letters_and_digits(part))
}

fn file_of(chapter: usize) -> String {
    format!("chapter-{chapter:03}.xhtml")
}

/// Text as it is written inside XML.
fn text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The HTML of the editor as XHTML, which is what an EPUB holds.
///
/// The cleaner writes HTML in one fixed way, which is nearly XHTML already. What is
/// left: a line break and a rule have to be closed, a non-breaking space has no name
/// in XML, and the signs for less and greater cannot stand inside an address.
pub fn xhtml(html: &str) -> String {
    let html = rich_text::clean(html).replace("&nbsp;", "&#160;");
    let mut xhtml = String::with_capacity(html.len());
    let mut tag: Option<usize> = None;
    let mut quoted = false;

    for character in html.chars() {
        match (character, tag, quoted) {
            ('<', None, _) => tag = Some(xhtml.len()),
            ('"', Some(_), _) => quoted = !quoted,
            ('<', Some(_), true) => {
                xhtml.push_str("&lt;");
                continue;
            }
            ('>', Some(_), true) => {
                xhtml.push_str("&gt;");
                continue;
            }
            ('>', Some(start), false) => {
                if matches!(&xhtml[start..], "<br" | "<hr") {
                    xhtml.push('/');
                }
                tag = None;
            }
            _ => {}
        }

        xhtml.push(character);
    }

    xhtml
}
