use std::fs;
use std::path::Path;

use super::HostError;

const KEYS: &str = "autologin.";

pub fn forget(preferences: &Path) -> Result<(), HostError> {
    let failure = |error| HostError::System("déconnexion", error);
    let text = fs::read_to_string(preferences).map_err(failure)?;
    fs::write(preferences, without(&text)).map_err(failure)
}

fn without(preferences: &str) -> String {
    preferences
        .split_inclusive('\n')
        .filter(|line| !line.starts_with(KEYS))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signing_out_only_forgets_the_login() {
        let kept = without("a.b=1\nautologin.blob=\"x\"\nautologin.username=\"y\"\nc=2\n");
        assert_eq!(kept, "a.b=1\nc=2\n");
    }
}
