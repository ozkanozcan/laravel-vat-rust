//! Country-specific format and checksum rules.
//!
//! Each function receives the normalized number without its country prefix (upper-case letters
//! and digits only) and tells whether it is malformed or only fails its check digit.

use crate::country::Country;

/// Why a number was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reject {
    /// Wrong length, characters or structure.
    Format,
    /// Well-formed, but the check digit does not match.
    Checksum,
}

type Check = Result<(), Reject>;

/// Strip the country-specific decorations and pad numbers that are shortened in the wild.
pub(crate) fn normalize_body(country: Country, body: &str) -> String {
    let mut body = body.to_owned();

    match country {
        Country::Ch => {
            for suffix in ["MWST", "TVA", "IVA", "TPS"] {
                if let Some(stripped) = body.strip_suffix(suffix) {
                    body = stripped.to_owned();
                    break;
                }
            }
        }
        Country::No => {
            if let Some(stripped) = body.strip_suffix("MVA") {
                body = stripped.to_owned();
            }
        }
        Country::Be if body.len() == 9 && all_digits(&body) => body.insert(0, '0'),
        Country::El if body.len() == 8 && all_digits(&body) => body.insert(0, '0'),
        _ => {}
    }

    body
}

/// Run the rules of `country` on a normalized body.
pub(crate) fn check(country: Country, body: &str) -> Check {
    match country {
        Country::At => at(body),
        Country::Be => be(body),
        Country::Bg => bg(body),
        Country::Cy => cy(body),
        Country::Cz => cz(body),
        Country::De => de(body),
        Country::Dk => dk(body),
        Country::Ee => ee(body),
        Country::El => el(body),
        Country::Es => es(body),
        Country::Fi => fi(body),
        Country::Fr => fr(body),
        Country::Hr => hr(body),
        Country::Hu => hu(body),
        Country::Ie => ie(body),
        Country::It => it(body),
        Country::Lt => lt(body),
        Country::Lu => lu(body),
        Country::Lv => lv(body),
        Country::Mt => mt(body),
        Country::Nl => nl(body),
        Country::Pl => pl(body),
        Country::Pt => pt(body),
        Country::Ro => ro(body),
        Country::Se => se(body),
        Country::Si => si(body),
        Country::Sk => sk(body),
        Country::Gb | Country::Xi => gb(body),
        Country::Ch => ch(body),
        Country::No => no(body),
    }
}

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// The digits of `text`, or a format error when it holds anything else or has the wrong length.
fn digits(text: &str, lengths: &[usize]) -> Result<Vec<u32>, Reject> {
    if !lengths.contains(&text.len()) || !all_digits(text) {
        return Err(Reject::Format);
    }

    Ok(text.bytes().map(|byte| u32::from(byte - b'0')).collect())
}

fn weighted(digits: &[u32], weights: &[u32]) -> u32 {
    digits.iter().zip(weights).map(|(digit, weight)| digit * weight).sum()
}

fn expect(matches: bool) -> Check {
    if matches { Ok(()) } else { Err(Reject::Checksum) }
}

fn sum_of_digits(mut value: u32) -> u32 {
    let mut total = 0;

    while value > 0 {
        total += value % 10;
        value /= 10;
    }

    total
}

/// The Luhn check over all digits.
fn luhn(digits: &[u32]) -> bool {
    let total: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(index, digit)| {
            if index % 2 == 1 {
                sum_of_digits(digit * 2)
            } else {
                *digit
            }
        })
        .sum();

    total.is_multiple_of(10)
}

/// The check digit of ISO 7064 Mod 11,10 for the given digits (used by Germany and Croatia).
fn mod_11_10_check(digits: &[u32]) -> u32 {
    let mut product = 10;

    for digit in digits {
        let mut sum = (digit + product) % 10;

        if sum == 0 {
            sum = 10;
        }

        product = (sum * 2) % 11;
    }

    (11 - product) % 10
}

fn to_number(digits: &[u32]) -> u64 {
    digits
        .iter()
        .fold(0_u64, |number, digit| number * 10 + u64::from(*digit))
}

/// A plausible birth date in a `yymmdd` prefix, with the month offsets used by Czech and Slovak
/// numbers (`+50` for women, `+20` and `+70` when the sequence number is exhausted).
fn plausible_czech_birth_date(digits: &[u32]) -> bool {
    let month = digits[2] * 10 + digits[3];
    let day = digits[4] * 10 + digits[5];

    matches!(month, 1..=12 | 21..=32 | 51..=62 | 71..=82) && (1..=31).contains(&day)
}

fn at(body: &str) -> Check {
    let rest = body.strip_prefix('U').ok_or(Reject::Format)?;
    let digits = digits(rest, &[8])?;
    let sum: u32 = digits[..7]
        .iter()
        .enumerate()
        .map(|(index, digit)| {
            if index % 2 == 1 {
                sum_of_digits(digit * 2)
            } else {
                *digit
            }
        })
        .sum();

    expect((10 - (sum + 4) % 10) % 10 == digits[7])
}

fn be(body: &str) -> Check {
    let digits = digits(body, &[10])?;

    if digits[0] > 1 {
        return Err(Reject::Format);
    }

    let base = to_number(&digits[..8]);
    let check = to_number(&digits[8..]);

    expect(97 - base % 97 == check)
}

fn bg(body: &str) -> Check {
    let digits = digits(body, &[9, 10])?;

    if digits.len() == 9 {
        let mut remainder = weighted(&digits[..8], &[1, 2, 3, 4, 5, 6, 7, 8]) % 11;

        if remainder == 10 {
            remainder = weighted(&digits[..8], &[3, 4, 5, 6, 7, 8, 9, 10]) % 11;

            if remainder == 10 {
                remainder = 0;
            }
        }

        return expect(remainder == digits[8]);
    }

    // Ten digits: personal number (EGN), foreigner number or other, each with its own weights.
    let egn = weighted(&digits[..9], &[2, 4, 8, 5, 10, 9, 7, 3, 6]) % 11 % 10 == digits[9];
    let foreigner = weighted(&digits[..9], &[21, 19, 17, 13, 11, 9, 7, 3, 1]) % 10 == digits[9];
    let other = {
        let remainder = 11 - weighted(&digits[..9], &[4, 3, 2, 7, 6, 5, 4, 3, 2]) % 11;

        remainder != 10 && remainder % 11 == digits[9]
    };

    expect(egn || foreigner || other)
}

fn cy(body: &str) -> Check {
    if body.len() != 9 {
        return Err(Reject::Format);
    }

    let (number, letter) = body.split_at(8);
    let digits = digits(number, &[8])?;

    if !letter.bytes().all(|byte| byte.is_ascii_uppercase()) || digits[0] * 10 + digits[1] == 12 {
        return Err(Reject::Format);
    }

    const ODD: [u32; 10] = [1, 0, 5, 7, 9, 13, 15, 17, 19, 21];

    let sum: u32 = digits
        .iter()
        .enumerate()
        .map(|(index, digit)| if index % 2 == 0 { ODD[*digit as usize] } else { *digit })
        .sum();
    let expected = char::from(b'A' + (sum % 26) as u8);

    expect(letter.starts_with(expected))
}

fn cz(body: &str) -> Check {
    let digits = digits(body, &[8, 9, 10])?;

    match digits.len() {
        8 => {
            if digits[0] == 9 {
                return Err(Reject::Format);
            }

            let sum = weighted(&digits[..7], &[8, 7, 6, 5, 4, 3, 2]);

            expect((11 - sum % 11) % 10 == digits[7])
        }
        9 if digits[0] == 6 => {
            let sum = weighted(&digits[1..8], &[8, 7, 6, 5, 4, 3, 2]);

            expect((8 - (10 - sum % 11) % 11) % 10 == digits[8])
        }
        9 => {
            // Birth numbers issued before 1954 carry no check digit.
            if digits[0] > 5 || !plausible_czech_birth_date(&digits) {
                return Err(Reject::Format);
            }

            Ok(())
        }
        _ => {
            if !plausible_czech_birth_date(&digits) {
                return Err(Reject::Format);
            }

            let check = to_number(&digits[..9]) % 11 % 10;

            expect(check == u64::from(digits[9]))
        }
    }
}

fn de(body: &str) -> Check {
    let digits = digits(body, &[9])?;

    if digits[0] == 0 {
        return Err(Reject::Format);
    }

    expect(mod_11_10_check(&digits[..8]) == digits[8])
}

fn dk(body: &str) -> Check {
    let digits = digits(body, &[8])?;

    if digits[0] == 0 {
        return Err(Reject::Format);
    }

    expect(weighted(&digits, &[2, 7, 6, 5, 4, 3, 2, 1]).is_multiple_of(11))
}

fn ee(body: &str) -> Check {
    let digits = digits(body, &[9])?;

    if digits[0] * 10 + digits[1] != 10 {
        return Err(Reject::Format);
    }

    let sum = weighted(&digits[..8], &[3, 7, 1, 3, 7, 1, 3, 7]);

    expect((10 - sum % 10) % 10 == digits[8])
}

fn el(body: &str) -> Check {
    let digits = digits(body, &[9])?;
    let sum = weighted(&digits[..8], &[256, 128, 64, 32, 16, 8, 4, 2]);

    expect(sum % 11 % 10 == digits[8])
}

fn es(body: &str) -> Check {
    const DNI_LETTERS: &[u8] = b"TRWAGMYFPDXBNJZSQVHLCKE";

    let bytes = body.as_bytes();

    if bytes.len() != 9 {
        return Err(Reject::Format);
    }

    let first = bytes[0];
    let last = bytes[8];
    let middle = &body[1..8];

    if first.is_ascii_digit() {
        // DNI: eight digits and a check letter.
        let number = digits(&body[..8], &[8])?;

        return expect(DNI_LETTERS[(to_number(&number) % 23) as usize] == last);
    }

    let middle = digits(middle, &[7])?;

    match first {
        b'X' | b'Y' | b'Z' => {
            // NIE: the leading letter stands for 0, 1 or 2.
            let prefix = u64::from(first - b'X');
            let number = prefix * 10_000_000 + to_number(&middle);

            expect(DNI_LETTERS[(number % 23) as usize] == last)
        }
        b'K' | b'L' | b'M' => expect(DNI_LETTERS[(to_number(&middle) % 23) as usize] == last),
        b'A'..=b'H' | b'J' | b'N' | b'P'..=b'S' | b'U' | b'V' | b'W' => {
            // CIF: legal entities. Even positions add up, odd positions are doubled.
            let even = middle[1] + middle[3] + middle[5];
            let odd: u32 = [middle[0], middle[2], middle[4], middle[6]]
                .iter()
                .map(|digit| sum_of_digits(digit * 2))
                .sum();
            let control = (10 - (even + odd) % 10) % 10;
            let digit = char::from(b'0' + control as u8);
            let letter = char::from(b"JABCDEFGHI"[control as usize]);
            let last = char::from(last);

            let accepted = match first {
                b'N' | b'P' | b'Q' | b'R' | b'S' | b'W' => last == letter,
                b'A' | b'B' | b'E' | b'H' => last == digit,
                _ => last == letter || last == digit,
            };

            expect(accepted)
        }
        _ => Err(Reject::Format),
    }
}

fn fi(body: &str) -> Check {
    let digits = digits(body, &[8])?;
    let remainder = weighted(&digits[..7], &[7, 9, 10, 5, 8, 4, 2]) % 11;

    if remainder == 1 {
        return Err(Reject::Checksum);
    }

    expect((11 - remainder) % 11 == digits[7])
}

fn fr(body: &str) -> Check {
    const ALPHABET: &str = "0123456789ABCDEFGHJKLMNPQRSTUVWXYZ";

    if body.len() != 11 {
        return Err(Reject::Format);
    }

    let siren = digits(&body[2..], &[9])?;
    let siren = i64::try_from(to_number(&siren)).map_err(|_| Reject::Format)?;
    let key = &body[..2];

    if key.bytes().all(|byte| byte.is_ascii_digit()) {
        let key: i64 = key.parse().map_err(|_| Reject::Format)?;

        return expect(key == (siren * 100 + 12) % 97);
    }

    let index = |character: char| ALPHABET.find(character).and_then(|index| i64::try_from(index).ok());
    let mut characters = key.chars();
    let (Some(first), Some(second)) = (characters.next(), characters.next()) else {
        return Err(Reject::Format);
    };
    let (Some(first_index), Some(second_index)) = (index(first), index(second)) else {
        return Err(Reject::Format);
    };

    let check = if first.is_ascii_digit() {
        first_index * 24 + second_index - 10
    } else {
        first_index * 34 + second_index - 100
    };

    expect(check >= 0 && (siren + 1 + check / 11) % 11 == check % 11)
}

fn hr(body: &str) -> Check {
    let digits = digits(body, &[11])?;

    expect(mod_11_10_check(&digits[..10]) == digits[10])
}

fn hu(body: &str) -> Check {
    let digits = digits(body, &[8])?;

    expect(weighted(&digits, &[9, 7, 3, 1, 9, 7, 3, 1]).is_multiple_of(10))
}

fn ie(body: &str) -> Check {
    const LETTERS: &[u8] = b"WABCDEFGHIJKLMNOPQRSTUV";
    const SECOND_LETTERS: &[u8] = b"WABCDEFGHI";

    let bytes = body.as_bytes();

    // Old style: a digit, a letter or `+`/`*`, five digits and a letter. Rewritten to the new style.
    let converted;
    let bytes = if bytes.len() == 8
        && bytes[0].is_ascii_digit()
        && (bytes[1].is_ascii_uppercase() || bytes[1] == b'+' || bytes[1] == b'*')
        && bytes[2..7].iter().all(u8::is_ascii_digit)
        && bytes[7].is_ascii_uppercase()
    {
        let mut rewritten = vec![b'0'];

        rewritten.extend_from_slice(&bytes[2..7]);
        rewritten.push(bytes[0]);
        rewritten.push(bytes[7]);
        converted = rewritten;

        converted.as_slice()
    } else {
        bytes
    };

    if !(bytes.len() == 8 || bytes.len() == 9)
        || !bytes[..7].iter().all(u8::is_ascii_digit)
        || !bytes[7].is_ascii_uppercase()
    {
        return Err(Reject::Format);
    }

    let mut sum: u32 = bytes[..7]
        .iter()
        .zip([8_u32, 7, 6, 5, 4, 3, 2])
        .map(|(byte, weight)| u32::from(byte - b'0') * weight)
        .sum();

    if bytes.len() == 9 {
        let position = SECOND_LETTERS
            .iter()
            .position(|letter| *letter == bytes[8])
            .ok_or(Reject::Format)?;

        sum += 9 * position as u32;
    }

    expect(LETTERS[(sum % 23) as usize] == bytes[7])
}

fn it(body: &str) -> Check {
    let digits = digits(body, &[11])?;
    let province = digits[7] * 100 + digits[8] * 10 + digits[9];

    if digits[..7].iter().all(|digit| *digit == 0) || !(matches!(province, 1..=100 | 120 | 121 | 888 | 999)) {
        return Err(Reject::Format);
    }

    expect(luhn(&digits))
}

fn lt(body: &str) -> Check {
    let digits = digits(body, &[9, 12])?;
    let (first, second): (&[u32], &[u32]) = if digits.len() == 9 {
        if digits[7] != 1 {
            return Err(Reject::Format);
        }

        (&[1, 2, 3, 4, 5, 6, 7, 8], &[3, 4, 5, 6, 7, 8, 9, 1])
    } else {
        if digits[10] != 1 {
            return Err(Reject::Format);
        }

        (&[1, 2, 3, 4, 5, 6, 7, 8, 9, 1, 2], &[3, 4, 5, 6, 7, 8, 9, 1, 2, 3, 4])
    };
    let last = digits.len() - 1;
    let mut remainder = weighted(&digits[..last], first) % 11;

    if remainder == 10 {
        remainder = weighted(&digits[..last], second) % 11 % 10;
    }

    expect(remainder == digits[last])
}

fn lu(body: &str) -> Check {
    let digits = digits(body, &[8])?;

    expect(to_number(&digits[..6]) % 89 == to_number(&digits[6..]))
}

fn lv(body: &str) -> Check {
    let digits = digits(body, &[11])?;

    if digits[0] > 3 {
        return expect(weighted(&digits, &[9, 1, 4, 8, 3, 10, 2, 5, 7, 6, 1]) % 11 == 3);
    }

    // Natural person. Numbers starting with 32 are the newer ones without a birth date.
    if digits[0] == 3 && digits[1] == 2 {
        return Ok(());
    }

    let day = digits[0] * 10 + digits[1];
    let month = digits[2] * 10 + digits[3];

    if (1..=31).contains(&day) && (1..=12).contains(&month) {
        Ok(())
    } else {
        Err(Reject::Format)
    }
}

fn mt(body: &str) -> Check {
    let digits = digits(body, &[8])?;

    if digits[0] == 0 {
        return Err(Reject::Format);
    }

    let sum = weighted(&digits[..6], &[3, 4, 6, 7, 8, 9]);

    expect(37 - sum % 37 == to_number(&digits[6..]) as u32)
}

fn nl(body: &str) -> Check {
    let bytes = body.as_bytes();

    if bytes.len() != 12 || bytes[9] != b'B' || !bytes[10..].iter().all(u8::is_ascii_digit) {
        return Err(Reject::Format);
    }

    let digits = digits(&body[..9], &[9])?;

    if &body[10..] == "00" || digits[..8].iter().all(|digit| *digit == 0) {
        return Err(Reject::Format);
    }

    let sum = weighted(&digits[..8], &[9, 8, 7, 6, 5, 4, 3, 2]);

    if sum % 11 == digits[8] {
        return Ok(());
    }

    // Since 2020 sole proprietors get numbers that pass a mod 97 test over `NL` + the number.
    let mut remainder = 0_u32;

    for character in format!("NL{body}").chars() {
        let value = character.to_digit(36).ok_or(Reject::Format)?;

        remainder = if value >= 10 {
            (remainder * 100 + value) % 97
        } else {
            (remainder * 10 + value) % 97
        };
    }

    expect(remainder == 1)
}

fn pl(body: &str) -> Check {
    let digits = digits(body, &[10])?;
    let remainder = weighted(&digits[..9], &[6, 5, 7, 2, 3, 4, 5, 6, 7]) % 11;

    expect(remainder != 10 && remainder == digits[9])
}

fn pt(body: &str) -> Check {
    let digits = digits(body, &[9])?;

    if digits[0] == 0 {
        return Err(Reject::Format);
    }

    let check = match 11 - weighted(&digits[..8], &[9, 8, 7, 6, 5, 4, 3, 2]) % 11 {
        10 | 11 => 0,
        other => other,
    };

    expect(check == digits[8])
}

fn ro(body: &str) -> Check {
    if !(2..=10).contains(&body.len()) || !all_digits(body) {
        return Err(Reject::Format);
    }

    let padded = format!("{body:0>10}");
    let digits = digits(&padded, &[10])?;

    if digits[0] == 0 && body.len() == 10 {
        return Err(Reject::Format);
    }

    let sum = weighted(&digits[..9], &[7, 5, 3, 2, 1, 7, 5, 3, 2]);

    expect(sum * 10 % 11 % 10 == digits[9])
}

fn se(body: &str) -> Check {
    let digits = digits(body, &[12])?;

    if digits[10] != 0 || digits[11] != 1 {
        return Err(Reject::Format);
    }

    expect(luhn(&digits[..10]))
}

fn si(body: &str) -> Check {
    let digits = digits(body, &[8])?;

    if digits[0] == 0 {
        return Err(Reject::Format);
    }

    let check = match 11 - weighted(&digits[..7], &[8, 7, 6, 5, 4, 3, 2]) % 11 {
        10 => 0,
        11 => return Err(Reject::Checksum),
        other => other,
    };

    expect(check == digits[7])
}

fn sk(body: &str) -> Check {
    let digits = digits(body, &[10])?;

    if digits[0] == 0 || !matches!(digits[2], 2 | 3 | 4 | 7 | 8 | 9) {
        return Err(Reject::Format);
    }

    expect(to_number(&digits).is_multiple_of(11))
}

fn gb(body: &str) -> Check {
    // Government departments (GD000-GD499) and health authorities (HA500-HA999).
    if let Some(rest) = body.strip_prefix("GD") {
        let digits = digits(rest, &[3])?;

        return if to_number(&digits) < 500 {
            Ok(())
        } else {
            Err(Reject::Format)
        };
    }

    if let Some(rest) = body.strip_prefix("HA") {
        let digits = digits(rest, &[3])?;

        return if to_number(&digits) >= 500 {
            Ok(())
        } else {
            Err(Reject::Format)
        };
    }

    // Nine digits, or twelve for a branch trader (the last three digits are not checked).
    let digits = digits(body, &[9, 12])?;
    let total = weighted(&digits[..7], &[8, 7, 6, 5, 4, 3, 2]) + (digits[7] * 10 + digits[8]);

    expect(total.is_multiple_of(97) || (total + 55).is_multiple_of(97))
}

fn ch(body: &str) -> Check {
    let digits = digits(body, &[9])?;

    let check = match 11 - weighted(&digits[..8], &[5, 4, 3, 2, 7, 6, 5, 4]) % 11 {
        10 => return Err(Reject::Checksum),
        11 => 0,
        other => other,
    };

    expect(check == digits[8])
}

fn no(body: &str) -> Check {
    let digits = digits(body, &[9])?;

    let check = match 11 - weighted(&digits[..8], &[3, 2, 7, 6, 5, 4, 3, 2]) % 11 {
        10 => return Err(Reject::Checksum),
        11 => 0,
        other => other,
    };

    expect(check == digits[8])
}
