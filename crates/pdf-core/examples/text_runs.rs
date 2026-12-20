//! Print every text run of a PDF — handy when a file renders text in odd places.
//!
//! ```text
//! cargo run -p pdf-core --example text_runs -- path/to/file.pdf
//! ```
//!
//! Prints document *content* to your terminal: use it only on your own files.

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: text_runs <file.pdf>");
    let bytes = std::fs::read(&path).expect("cannot read file");
    let doc = pdf_core::Document::open(bytes).expect("cannot open PDF");
    for page in 0..doc.page_count() {
        println!("--- page {page}");
        for run in pdf_core::extract::page_text_runs(&doc, page).expect("cannot read page") {
            println!(
                "#{:<4} {:<6} {:>8.2} {:>8.2} → {:>8.2} {:>8.2}  {:>5.1}pt  {:?}",
                run.op_index,
                run.font.unwrap_or_default(),
                run.x,
                run.y,
                run.end_x,
                run.end_y,
                run.size,
                run.text
            );
        }
    }
}
