use sona::{protocol::request, session::Session};
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut session = Session::default();
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        if let Some(response) = request(&mut session, &line?) {
            writeln!(out, "{response}")?;
            out.flush()?;
        }
    }
    Ok(())
}
