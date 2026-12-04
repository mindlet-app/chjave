//! Making passwords, and saying how strong they are.
//!
//! Strength is counted in bits of entropy: each bit doubles the number of
//! passwords an attacker has to try. For a generated password it is exact:
//! 20 characters drawn among 94 make 20 × log2(94) ≈ 131 bits.

const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
const SYMBOLS: &str = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";
/// Characters that are easy to confuse when read or typed.
const LOOKALIKES: &str = "0Oo1lI|";

/// What kind of password to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recipe {
    /// Letters, and optionally digits and symbols.
    Random {
        length: u32,
        digits: bool,
        symbols: bool,
        avoid_lookalikes: bool,
    },
    /// Digits only, for a door code or a card.
    Pin { length: u32 },
}

impl Default for Recipe {
    fn default() -> Self {
        Recipe::Random {
            length: 20,
            digits: true,
            symbols: true,
            avoid_lookalikes: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Generated {
    pub password: String,
    pub entropy_bits: f64,
}

/// A four-step scale, as shown by the strength meter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strength {
    Weak,
    Fair,
    Strong,
    VeryStrong,
}

/// Makes a password from the system's secure random source.
pub fn generate(recipe: &Recipe) -> Generated {
    let (length, groups) = match recipe {
        Recipe::Random {
            length,
            digits,
            symbols,
            avoid_lookalikes,
        } => {
            let mut groups = vec![LOWER, UPPER];
            if *digits {
                groups.push(DIGITS);
            }
            if *symbols {
                groups.push(SYMBOLS);
            }
            let groups: Vec<Vec<char>> = groups
                .into_iter()
                .map(|group| {
                    group
                        .chars()
                        .filter(|c| !avoid_lookalikes || !LOOKALIKES.contains(*c))
                        .collect()
                })
                .collect();
            (*length, groups)
        }
        Recipe::Pin { length } => (*length, vec![DIGITS.chars().collect()]),
    };

    let alphabet: Vec<char> = groups.iter().flatten().copied().collect();
    let length = length.clamp(1, 256) as usize;

    // Draw again until every group is present, when there is room for it:
    // sites often insist on "one digit, one symbol".
    let password = loop {
        let candidate: String = (0..length)
            .map(|_| alphabet[below(alphabet.len())])
            .collect();
        let complete = groups
            .iter()
            .all(|group| candidate.chars().any(|c| group.contains(&c)));
        if complete || length < groups.len() {
            break candidate;
        }
    };

    Generated {
        entropy_bits: length as f64 * (alphabet.len() as f64).log2(),
        password,
    }
}

/// A rough guess for a password someone typed: its length times the size of
/// the character families it uses. It cannot see a dictionary word, so it
/// is generous. Only generated passwords have an exact figure.
pub fn estimate_entropy(password: &str) -> f64 {
    let mut alphabet = 0;
    for (family, size) in [(LOWER, 26), (UPPER, 26), (DIGITS, 10), (SYMBOLS, 32)] {
        if password.chars().any(|c| family.contains(c)) {
            alphabet += size;
        }
    }
    if !password.is_ascii() {
        alphabet += 64;
    }
    let length = password.chars().count();
    if alphabet == 0 || length == 0 {
        return 0.0;
    }
    length as f64 * (alphabet as f64).log2()
}

pub fn strength(entropy_bits: f64) -> Strength {
    match entropy_bits {
        bits if bits < 40.0 => Strength::Weak,
        bits if bits < 64.0 => Strength::Fair,
        bits if bits < 100.0 => Strength::Strong,
        _ => Strength::VeryStrong,
    }
}

/// A random number from 0 to `limit - 1`, each equally likely.
///
/// Taking a random 32-bit number modulo `limit` would favour small values
/// slightly. So numbers that fall in the uneven tail are thrown away.
fn below(limit: usize) -> usize {
    let limit = limit as u32;
    let even_zone = u32::MAX - u32::MAX % limit;
    loop {
        let number = getrandom::u32().expect("the system has a random source");
        if number < even_zone {
            return (number % limit) as usize;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_length_and_the_families_asked_for() {
        let generated = generate(&Recipe::default());
        assert_eq!(generated.password.chars().count(), 20);
        assert!(generated.password.chars().any(|c| DIGITS.contains(c)));
        assert!(generated.password.chars().any(|c| SYMBOLS.contains(c)));
        assert!(generated.password.chars().any(|c| LOWER.contains(c)));
        assert!(generated.password.chars().any(|c| UPPER.contains(c)));
        // 20 characters among 94.
        assert_eq!(generated.entropy_bits.round(), 131.0);
        assert_eq!(strength(generated.entropy_bits), Strength::VeryStrong);
    }

    #[test]
    fn leaves_out_what_was_not_asked_for() {
        let generated = generate(&Recipe::Random {
            length: 64,
            digits: false,
            symbols: false,
            avoid_lookalikes: true,
        });
        assert!(generated.password.chars().all(|c| c.is_ascii_alphabetic()));
        assert!(!generated.password.chars().any(|c| LOOKALIKES.contains(c)));
    }

    #[test]
    fn a_pin_is_only_digits() {
        let generated = generate(&Recipe::Pin { length: 6 });
        assert_eq!(generated.password.len(), 6);
        assert!(generated.password.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(strength(generated.entropy_bits), Strength::Weak);
    }

    #[test]
    fn two_passwords_differ() {
        assert_ne!(
            generate(&Recipe::default()).password,
            generate(&Recipe::default()).password
        );
    }

    #[test]
    fn estimates_a_typed_password() {
        assert_eq!(estimate_entropy(""), 0.0);
        assert!(estimate_entropy("hunter2") < 40.0);
        assert!(estimate_entropy("correct horse battery staple") > 100.0);
    }
}
