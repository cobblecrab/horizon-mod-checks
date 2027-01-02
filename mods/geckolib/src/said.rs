//! What GeckoLib writes in the game's log. Not with `eprintln!`: that stops the whole game when nobody reads its messages any more.
macro_rules! say {
    ($($text:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), "[geckolib] {}", format_args!($($text)*));
    }};
}
pub(crate) use say;
