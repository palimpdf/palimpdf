//! Replace one text line and write the result — for trying text edits by hand.
//!
//! ```text
//! cargo run -p pdf-core --example edit_text -- in.pdf p0-txt0 "New text" out.pdf
//! ```

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, id, text, output] = args.as_slice() else {
        eprintln!("usage: edit_text <in.pdf> <element id> <new text> <out.pdf>");
        std::process::exit(2);
    };
    let doc = pdf_core::Document::open(std::fs::read(input).expect("cannot read input"))
        .expect("cannot open PDF");
    // All new text in the style of the line's first piece.
    let edit = pdf_core::Edit::EditText {
        element_id: id.clone(),
        spans: vec![pdf_core::EditSpan {
            text: text.clone(),
            style: 0,
        }],
    };
    match pdf_core::edit::apply(&doc, &[edit]) {
        Ok(bytes) => std::fs::write(output, bytes).expect("cannot write output"),
        Err(e) => {
            eprintln!("{}: {e}", e.code());
            std::process::exit(1);
        }
    }
}
