//! Read an explicitly supplied NOCA event export from stdin, emit only the
//! bounded count-only receipt to stdout. No NOCA program is launched.
use james_lab::noca_audit::{MAX_PAGE_BYTES, summarize};
use std::io::{self, Read};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut raw = Vec::new();
    io::stdin()
        .take(MAX_PAGE_BYTES as u64 + 1)
        .read_to_end(&mut raw)?;
    let result = summarize(&raw)?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
