//! Rejects a ROM image that is not the European release of Dragon Quest IX.
//!
//! Every command that reads the ROM goes through here first: the header's game code must be
//! `YDQP` (European release, `docs/re/rom-layout.md`). A non-`YDQP` image is still a readable
//! NDS image, so the check cannot live in `nds-rom`.

use std::path::Path;

use anyhow::{Result, bail};
use nds_rom::Header;

/// The game code of the European release.
const GAME_CODE: &str = "YDQP";

/// Fails unless `header` has the European game code, naming `path`.
pub(crate) fn check(path: &Path, header: &Header) -> Result<()> {
    if header.game_code != GAME_CODE {
        bail!(
            "{}: game code {}, expected YDQP (European release)",
            path.display(),
            header.game_code
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 512-byte cartridge header with `code` at `0x0C`.
    fn header(code: &[u8; 4]) -> Header {
        let mut bytes = [0u8; 0x200];
        bytes[0x0C..0x10].copy_from_slice(code);
        Header::parse(&bytes).unwrap()
    }

    #[test]
    fn accepts_the_european_code() {
        let path = Path::new("rom");
        assert!(check(path, &header(b"YDQP")).is_ok());
    }

    #[test]
    fn rejects_another_code_and_names_the_file() {
        let path = Path::new("build/scratch/bad.nds");
        let error = check(path, &header(b"ABCE")).unwrap_err().to_string();
        assert!(
            error.contains("expected YDQP (European release)"),
            "{error}"
        );
        assert!(error.contains("build/scratch/bad.nds"), "{error}");
        assert!(error.contains("game code ABCE"), "{error}");
    }

    #[test]
    fn compares_the_code_case_sensitively() {
        let path = Path::new("rom");
        assert!(check(path, &header(b"ydqp")).is_err());
        assert!(check(path, &header(b"YDQ0")).is_err());
    }
}
