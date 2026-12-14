//! Leaked passwords (mockup 77c): Have I Been Pwned's Pwned Passwords range search. Only the
//! first 5 hexadecimal characters of a password's SHA-1 leave the computer; the answer lists
//! every suffix known under that prefix (padded with zero counts), compared here.
//! API: <https://haveibeenpwned.com/API/v3#PwnedPasswords> (free, no key; CC BY 4.0).

/// The address asked for a prefix.
pub const RANGE: &str = "https://api.pwnedpasswords.com/range/";

/// A password's SHA-1 in upper-case hexadecimal, split as the range search wants it: the
/// 5 characters sent, the 35 kept.
pub fn split(password: &str) -> (String, String) {
    let hex = seamline_crypto::hex(&seamline_crypto::sha1(password.as_bytes())).to_uppercase();
    let (a, b) = hex.split_at(5);
    (a.to_owned(), b.to_owned())
}

/// How many times the suffix was seen, read from a range answer (`SUFFIX:COUNT` lines); 0 when
/// it is absent or only padding.
pub fn count_in(body: &str, suffix: &str) -> u64 {
    body.lines()
        .filter_map(|l| l.trim().split_once(':'))
        .find(|(s, _)| s.eq_ignore_ascii_case(suffix))
        .and_then(|(_, n)| n.trim().parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The example of Have I Been Pwned's documentation: "P@ssw0rd" is
    /// 21BD12DC183F740EE76F27B78EB39C8AD972A757.
    #[test]
    fn split_and_count() {
        let (p, s) = split("P@ssw0rd");
        assert_eq!(p, "21BD1");
        assert_eq!(s, "2DC183F740EE76F27B78EB39C8AD972A757");
        let body = "0018A45C4D1DEF81644B54AB7F969B88D65:1\r\n\
                    2DC183F740EE76F27B78EB39C8AD972A757:52579\r\n\
                    00D4F6E8FA6EECAD2A3AA415EEC418D38EC:0\r\n";
        assert_eq!(count_in(body, &s), 52579);
        assert_eq!(count_in(body, "00D4F6E8FA6EECAD2A3AA415EEC418D38EC"), 0);
        assert_eq!(count_in(body, "FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF"), 0);
    }
}
