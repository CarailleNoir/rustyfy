use std::time::Duration;

const REPOSITORY: &str = "CarailleNoir/rustyfy";
const MEASURES: &str = "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/results/";
const LONGEST_ADDRESS: usize = 7000;
const PATIENCE: Duration = Duration::from_secs(20);
const DOWNLOAD_PATIENCE: Duration = Duration::from_mins(30);

pub fn latest_release() -> String {
    format!("https://api.github.com/repos/{REPOSITORY}/releases/latest")
}

pub fn downloads() -> String {
    format!("https://github.com/{REPOSITORY}/releases/download/")
}

pub fn catalogue() -> String {
    format!("https://raw.githubusercontent.com/{REPOSITORY}/main/themes/index.json")
}

pub fn headphones() -> String {
    format!("{MEASURES}INDEX.md")
}

pub fn correction(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or_default();
    format!("{MEASURES}{path}/{name}%20ParametricEQ.txt")
}

pub fn new_theme(file: &str, content: &str) -> Option<String> {
    let address = format!("{}&value={}", empty_theme(file), encoded(content));
    (address.len() <= LONGEST_ADDRESS).then_some(address)
}

pub fn empty_theme(file: &str) -> String {
    format!(
        "https://github.com/{REPOSITORY}/new/main/themes/community?filename={}",
        encoded(file)
    )
}

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .user_agent("rustyfy")
        .timeout_connect(Some(PATIENCE))
        .timeout_recv_response(Some(PATIENCE))
        .timeout_recv_body(Some(DOWNLOAD_PATIENCE))
        .build()
        .into()
}

fn encoded(text: &str) -> String {
    use std::fmt::Write;

    let mut encoded = String::with_capacity(text.len() * 2);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_travels_inside_the_address() {
        let address = new_theme("été.json", "{\n \"a\": 1 }");
        assert!(address.is_some_and(|address| {
            address.ends_with("filename=%C3%A9t%C3%A9.json&value=%7B%0A%20%22a%22%3A%201%20%7D")
        }));
        assert!(new_theme("a.json", &"a".repeat(LONGEST_ADDRESS)).is_none());
    }
}
