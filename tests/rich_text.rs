use app::support::rich_text::{clean, preview};

#[test]
fn the_formatting_of_the_editor_is_kept() {
    let html = concat!(
        "<h2>Part one</h2><h3>The letter</h3>",
        "<p>She <strong>ran</strong>, <em>fast</em>, <u>far</u> and <s>alone</s>.<br>No one followed.</p>",
        "<blockquote><p>Come home.</p></blockquote>",
        "<ul><li><p>bread</p></li></ul><ol><li><p>first</p></li></ol>",
        "<hr>",
    );

    assert_eq!(clean(html), html);
}

#[test]
fn scripts_and_styles_are_removed_with_their_content() {
    assert_eq!(
        clean("<p>Before</p><script>alert(1)</script><style>p { color: red }</style><p>After</p>"),
        "<p>Before</p><p>After</p>",
    );
}

#[test]
fn attributes_are_removed() {
    assert_eq!(
        clean(r#"<p onclick="alert(1)" style="color: red" class="big" id="first">Text</p>"#),
        "<p>Text</p>",
    );
}

#[test]
fn other_tags_are_removed_but_their_text_stays() {
    assert_eq!(
        clean(r#"<h1>Title</h1><div><span>Text</span> <img src="https://example.com/a.png"></div>"#),
        "TitleText ",
    );
}

#[test]
fn links_to_websites_and_email_addresses_are_kept() {
    assert_eq!(
        clean(r#"<a href="https://example.com/book" target="_blank" rel="author">my site</a>"#),
        r#"<a href="https://example.com/book" rel="noopener noreferrer nofollow">my site</a>"#,
    );
    assert_eq!(
        clean(r#"<a href="mailto:ada@example.com">write me</a>"#),
        r#"<a href="mailto:ada@example.com" rel="noopener noreferrer nofollow">write me</a>"#,
    );
}

#[test]
fn links_that_run_code_or_stay_on_the_site_lose_their_address() {
    assert_eq!(
        clean(r#"<a href="javascript:alert(1)">click</a>"#),
        r#"<a rel="noopener noreferrer nofollow">click</a>"#,
    );
    assert_eq!(
        clean(r#"<a href="/logout">click</a>"#),
        r#"<a rel="noopener noreferrer nofollow">click</a>"#,
    );
}

#[test]
fn a_preview_holds_the_first_words_without_formatting() {
    let twenty_words = concat!(
        "<h2>Part one</h2><p>She <strong>ran</strong>, fast &amp; far.</p>",
        "<p>No one followed her past the last house of the village that night.</p>",
    );

    assert_eq!(preview(twenty_words), "Part one She ran,");
    assert_eq!(preview(&twenty_words.repeat(2)), "Part one She ran, fast &amp; far. No");
}

#[test]
fn a_preview_gives_away_little_of_a_short_text_and_stops_in_a_long_one() {
    assert_eq!(preview(""), "");
    assert_eq!(preview("<p>Four words, no more.</p>"), "");
    assert_eq!(preview(&"<p>word</p>".repeat(1000)).split(' ').count(), 80);
}
