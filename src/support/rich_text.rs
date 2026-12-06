use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use ammonia::{Builder, UrlRelative};

static CLEANER: LazyLock<Builder<'static>> = LazyLock::new(|| {
    let mut cleaner = Builder::empty();

    cleaner
        .tags(HashSet::from([
            "p",
            "br",
            "strong",
            "em",
            "u",
            "s",
            "h2",
            "h3",
            "blockquote",
            "ul",
            "ol",
            "li",
            "hr",
            "a",
        ]))
        .tag_attributes(HashMap::from([("a", HashSet::from(["href"]))]))
        .generic_attributes(HashSet::new())
        .url_schemes(HashSet::from(["http", "https", "mailto"]))
        .url_relative(UrlRelative::Deny)
        .link_rel(Some("noopener noreferrer nofollow"));

    cleaner
});

/// Reduce HTML from the editor to the formatting a writer may use.
///
/// The editor runs in the writer's browser, so what it sends cannot be
/// trusted. Everything outside the list above is removed, and text inside
/// removed formatting is kept.
pub fn clean(html: &str) -> String {
    CLEANER.clean(html).to_string()
}

/// The first words of a text without any formatting, for a reader who
/// cannot open the text itself. It gives away at most a fifth of the text.
///
/// The result is still HTML: characters such as `&` stay escaped.
pub fn preview(html: &str) -> String {
    const LONGEST: usize = 80;

    // Without a space, the last word of a paragraph would run into the first word of the next.
    let spaced = ["</p>", "</h2>", "</h3>", "</li>", "<br>"]
        .iter()
        .fold(html.to_string(), |html, tag| html.replace(tag, " "));
    let text = Builder::empty().clean(&spaced).to_string();

    let words: Vec<_> = text.split_whitespace().collect();

    words[..LONGEST.min(words.len() / 5)].join(" ")
}
