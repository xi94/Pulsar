//! The servers an account can be on.

/// A server, by the code that is saved and the name that is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Region {
    /// The saved code, such as `EUW`.
    pub(crate) code: &'static str,

    /// The name shown in lists, such as `Europe West (EUW)`.
    pub(crate) label: &'static str,
}

const fn region(code: &'static str, label: &'static str) -> Region {
    Region { code, label }
}

/// Every region, in the order lists show them.
pub(crate) const REGIONS: [Region; 15] = [
    region("NA", "North America (NA)"),
    region("EUW", "Europe West (EUW)"),
    region("EUNE", "Europe Nordic & East (EUNE)"),
    region("KR", "Korea (KR)"),
    region("JP", "Japan (JP)"),
    region("BR", "Brazil (BR)"),
    region("LAN", "Latin America North (LAN)"),
    region("LAS", "Latin America South (LAS)"),
    region("OCE", "Oceania (OCE)"),
    region("TR", "Turkiye (TR)"),
    region("RU", "Russia (RU)"),
    region("ME", "Middle East (ME)"),
    region("SEA", "Southeast Asia (SEA)"),
    region("TW", "Taiwan (TW)"),
    region("VN", "Vietnam (VN)"),
];

/// Servers that Riot merged into Southeast Asia.
const MERGED_INTO_SEA: [&str; 3] = ["PH", "SG", "TH"];

/// The code `code` goes by today. Codes this version does not know come back unchanged.
pub(crate) fn current_code(code: &str) -> &str {
    if MERGED_INTO_SEA.contains(&code) {
        "SEA"
    } else {
        code
    }
}

/// Whether `code` is a region Pulsar can look accounts up in.
pub(crate) fn is_known(code: &str) -> bool {
    REGIONS.iter().any(|region| region.code == code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_merged_southeast_asia_servers_load_as_sea() {
        assert!(is_known("SEA"));
        assert!(!is_known("SG"));
        assert!(!is_known(""));
        assert_eq!(current_code("SG"), "SEA");
        assert_eq!(current_code("PH"), "SEA");
        assert_eq!(current_code("TH"), "SEA");
        assert_eq!(current_code("VN"), "VN");
    }
}
