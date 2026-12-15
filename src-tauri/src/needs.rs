//! libpiquito's versions as models.json's `needs` and core/piquito.h's
//! PIQUITO_VERSION write them, major.minor.patch. build.rs compares the two
//! to leave out of the app what its engine can't load (catalog). It reads
//! this file by its path, and the app compiles it only for its tests, which
//! hold the comparison to the cases libpiquito's tests/editioncheck holds
//! core/editions.c's to.

/// A version's numbers, any missing ones 0 ("0.9" is 0.9.0); None for
/// what isn't a version. Versions compare as these arrays do, number by
/// number, so 0.9.10 is after 0.9.8. A pre-release, a.b.c-beta.N or
/// a.b.c-rc.N, is its release, as libpiquito's core/model.c reads one
/// (version_of): main carries the formats its release is to ship with.
pub fn version(v: &str) -> Option<[u64; 3]> {
    let v = match v.split_once('-') {
        Some((v, pre)) if v.split('.').count() == 3 && !pre.is_empty() => v,
        Some(_) => return None,
        None => v,
    };
    let mut parts = [0; 3];
    for (n, p) in v.split('.').enumerate() {
        if n == parts.len() || p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        parts[n] = p.parse().ok()?;
    }
    Some(parts)
}

#[cfg(test)]
mod tests {
    use super::version;

    /// editioncheck's pairs: by number, not as text
    #[test]
    fn versions_compare_by_number() {
        let v = |s| version(s).unwrap();
        assert!(v("0.9.10") > v("0.9.8"));
        assert!(v("0.10.0") > v("0.9.6"));
        assert!(v("0.9.6") == v("0.9.6"));
        assert!(v("0.9.8") < v("0.9.10"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert!(v("0.9") == v("0.9.0"));
        assert!(v("99.0.0") > v("0.9.6"));
        // a pre-release is its release
        assert!(v("1.0.0-beta.1") == v("1.0.0"));
        assert!(v("1.0.0-rc.2") > v("0.9.9"));
    }

    #[test]
    fn what_isnt_a_version() {
        for s in [
            "", "0.9.", ".9", "0.9.6.1", "0.9.x", "v0.9.6", "+1.0.0", "0.9-rc.1", "0.9.6-",
        ] {
            assert_eq!(version(s), None, "{s:?}");
        }
    }
}
