//! Password generation, drawn from the OS random source.
//!
//! The character set matches `pass generate`: every ASCII letter and digit,
//! plus `[:punct:]` unless symbols are turned off. Unlike pass, a generated
//! password is guaranteed to contain at least one of each enabled class, so
//! sites with composition rules accept it.

pub const MIN_LENGTH: usize = 8;
pub const MAX_LENGTH: usize = 64;
pub const DEFAULT_LENGTH: usize = 24;

const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
const SYMBOLS: &str = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub length: usize,
    pub digits: bool,
    pub symbols: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            length: DEFAULT_LENGTH,
            digits: true,
            symbols: true,
        }
    }
}

pub fn generate(opts: Options) -> String {
    let length = opts.length.clamp(MIN_LENGTH, MAX_LENGTH);
    let mut classes: Vec<&[u8]> = vec![LOWER.as_bytes(), UPPER.as_bytes()];
    if opts.digits {
        classes.push(DIGITS.as_bytes());
    }
    if opts.symbols {
        classes.push(SYMBOLS.as_bytes());
    }
    let alphabet: Vec<u8> = classes.iter().flat_map(|c| c.iter().copied()).collect();

    loop {
        let pw: Vec<u8> = (0..length)
            .map(|_| alphabet[uniform(alphabet.len())])
            .collect();
        if classes
            .iter()
            .all(|class| pw.iter().any(|b| class.contains(b)))
        {
            return String::from_utf8(pw).expect("alphabet is ASCII");
        }
    }
}

/// A uniformly distributed index below `n`, by rejection sampling so there is
/// no modulo bias.
fn uniform(n: usize) -> usize {
    debug_assert!(n > 0 && n <= 256);
    let limit = 256 - (256 % n);
    loop {
        let mut byte = [0u8; 1];
        getrandom::fill(&mut byte).expect("the OS random source is available");
        if (byte[0] as usize) < limit {
            return byte[0] as usize % n;
        }
    }
}

/// What a character is, for colouring a password the way 1Password does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharClass {
    Letter,
    Digit,
    Symbol,
}

pub fn char_class(c: char) -> CharClass {
    if c.is_ascii_digit() {
        CharClass::Digit
    } else if c.is_alphabetic() {
        CharClass::Letter
    } else {
        CharClass::Symbol
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_length_and_classes() {
        for _ in 0..200 {
            let pw = generate(Options {
                length: 12,
                digits: true,
                symbols: true,
            });
            assert_eq!(pw.len(), 12);
            assert!(pw.chars().any(|c| c.is_ascii_digit()));
            assert!(pw.chars().any(|c| SYMBOLS.contains(c)));
            assert!(pw.chars().any(|c| c.is_ascii_lowercase()));
            assert!(pw.chars().any(|c| c.is_ascii_uppercase()));
        }
    }

    #[test]
    fn alnum_only_without_symbols() {
        for _ in 0..200 {
            let pw = generate(Options {
                length: 30,
                digits: false,
                symbols: false,
            });
            assert!(pw.chars().all(|c| c.is_ascii_alphabetic()));
        }
    }

    #[test]
    fn clamps_length() {
        assert_eq!(
            generate(Options {
                length: 2,
                ..Default::default()
            })
            .len(),
            MIN_LENGTH
        );
        assert_eq!(
            generate(Options {
                length: 999,
                ..Default::default()
            })
            .len(),
            MAX_LENGTH
        );
    }
}
