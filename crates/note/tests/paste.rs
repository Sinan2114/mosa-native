use note::from_html;

fn pasted(html: &str) -> String {
    from_html(html).unwrap_or_else(|| "nothing".into())
}

#[test]
fn a_web_page_keeps_its_formats() {
    let page = "<html><body>\r\n<!--StartFragment--><h2>Title</h2><p>A <b>bold </b>and <i>it</i> \
        <a href=\"https://a.com/x\">link</a><br>next *x*</p><ul><li>one<ul><li>two</li></ul></li>\
        <li><p>three</p></li></ul><ol><li>x</li><li>y</li></ol><!--EndFragment--></body></html>";
    let written = "## Title\n\nA **bold** and *it* [link](https://a.com/x)\nnext \\*x\\*\n\n\
        - one\n  - two\n- three\n\n1. x\n2. y";
    assert_eq!(pasted(page), written);
    let blocks = "<blockquote><p>q</p><p>r</p></blockquote><pre><code class=\"language-js\">\
        let a = 1;\n\n\n  b</code></pre><hr><p>x <code>a</code> <s>old</s></p>";
    let written = "> q\n>\n> r\n\n```js\nlet a = 1;\n\n\n  b\n```\n\n---\n\nx `a` ~~old~~";
    assert_eq!(pasted(blocks), written);
}

#[test]
fn a_shared_document_keeps_its_formats() {
    let document = "<b style=\"font-weight:normal;\" id=\"docs-internal-guid-1\"><p dir=\"ltr\">\
        <span style=\"font-weight:700\">Bold</span><span style=\"font-weight:700;font-style:italic\"> \
        both</span><span style=\"font-weight:400\"> plain </span>\
        <span style=\"text-decoration:line-through\">old</span></p><br /><ul><li dir=\"ltr\"><p>\
        <span>uno</span></p></li><li><p><span>dos</span></p></li></ul></b>\
        <br class=\"Apple-interchange-newline\">";
    assert_eq!(
        pasted(document),
        "**Bold *both*** plain ~~old~~\n\n- uno\n- dos"
    );
}

#[test]
fn tasks_and_tables_keep_their_shape() {
    let list = "<ul><li><input type=\"checkbox\" checked> done</li>\
        <li><input type=\"checkbox\"> later</li></ul>";
    assert_eq!(pasted(list), "- [x] done\n- [ ] later");
    let mosa = "<ul data-type=\"taskList\"><li data-checked=\"true\"><label>\
        <input type=\"checkbox\" checked=\"checked\"><span></span></label><div><p>one</p></div></li>\
        <li data-checked=\"false\"><label><input type=\"checkbox\"></label><div><p>two</p></div></li></ul>";
    assert_eq!(pasted(mosa), "- [x] one\n- [ ] two");
    let table = "<table><tr><td>a</td><td>b|c</td></tr><tr><td>1<br>2</td><td><b>3</b></td></tr>\
        <tr><td>4</td></tr></table>";
    let written = "| a | b\\|c |\n| --- | --- |\n| 1 2 | **3** |\n| 4 |  |";
    assert_eq!(pasted(table), written);
}

#[test]
fn only_the_colors_of_mosa_are_kept() {
    let colors = "<p><span data-color=\"#F52929\" style=\"color: #F52929\">red</span> and \
        <mark data-color=\"#FFCE26\">marked</mark>, <span style=\"color: rgb(1,2,3)\">page</span></p>";
    let written = "<span style=\"color:#F52929\">red</span> and \
        <mark style=\"background:#FFCE26\">marked</mark>, page";
    assert_eq!(pasted(colors), written);
}

#[test]
fn only_links_that_open_are_kept() {
    let links = "<p><a href=\"https://a.com/?x=1&amp;y=(2)\" title=\"T\">a</a> \
        <a href=\"#note\">b</a> <a href=\"javascript:alert(1)\">c</a> <a href=\"./Menu\">d</a></p>";
    assert_eq!(
        pasted(links),
        "[a](https://a.com/?x=1&y=%282%29) b c [d](./Menu)"
    );
}

#[test]
fn what_has_no_format_is_left_to_the_plain_text() {
    for html in [
        "",
        "<p>one</p><p>two</p>",
        "<span style=\"color: red\">x</span>",
        "<p><img src=\"a.png\"><a href=\"https://a\"><img src=\"b\"></a>text</p><p>&nbsp;</p>",
        "<div style=\"font-family: Consolas, monospace;white-space: pre;\"><div>\
         <span style=\"font-weight: bold;\">**x**</span></div></div>",
    ] {
        assert_eq!(from_html(html), None, "{html}");
    }
    let hostile = "<b>".repeat(3000) + "x";
    let _ = from_html(&hostile);
}
