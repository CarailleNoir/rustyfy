use std::io::{self, Read, Write};

use serde_json::{Value, json};

const PIPES: u8 = 10;
const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;
const LARGEST_FRAME: u32 = 64 * 1024;
#[cfg(unix)]
const SHELTERS: [&str; 3] = ["", "app/com.discordapp.Discord", "snap.discord"];

#[cfg(windows)]
type Pipe = std::fs::File;
#[cfg(unix)]
type Pipe = std::os::unix::net::UnixStream;

pub struct Link {
    pipe: Pipe,
    count: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obstacle {
    Absent,
    Refused,
}

impl Link {
    pub fn open(application: &str) -> Result<Self, Obstacle> {
        let mut obstacle = Obstacle::Absent;
        for pipe in (0..PIPES).filter_map(connect) {
            let mut link = Self { pipe, count: 0 };
            match link.greet(application) {
                Ok(true) => return Ok(link),
                Err(error) if error.kind() == io::ErrorKind::ConnectionAborted => {
                    obstacle = Obstacle::Refused;
                }
                Ok(false) | Err(_) => {}
            }
        }
        Err(obstacle)
    }

    fn greet(&mut self, application: &str) -> io::Result<bool> {
        self.send(HANDSHAKE, &json!({ "v": 1, "client_id": application }))?;
        Ok(self.receive()?["evt"] == "READY")
    }

    pub fn show(&mut self, activity: &Value) -> io::Result<()> {
        self.count += 1;
        let nonce = self.count.to_string();
        let mut arguments = json!({ "pid": std::process::id() });
        if !activity.is_null() {
            arguments["activity"] = activity.clone();
        }
        let order = json!({ "cmd": "SET_ACTIVITY", "args": arguments, "nonce": nonce });
        self.send(FRAME, &order)?;
        while self.receive()?["nonce"] != nonce.as_str() {}
        Ok(())
    }

    fn send(&mut self, kind: u32, content: &Value) -> io::Result<()> {
        self.pipe.write_all(&frame(kind, &content.to_string()))
    }

    fn receive(&mut self) -> io::Result<Value> {
        loop {
            let mut header = [0; 8];
            self.pipe.read_exact(&mut header)?;
            let [kind, length] = split(header);
            if length > LARGEST_FRAME {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut content = vec![0; usize::try_from(length).unwrap_or_default()];
            self.pipe.read_exact(&mut content)?;
            match kind {
                FRAME => return serde_json::from_slice(&content).map_err(io::Error::from),
                PING => {
                    let text = String::from_utf8_lossy(&content);
                    self.pipe.write_all(&frame(PONG, &text))?;
                }
                CLOSE => return Err(io::ErrorKind::ConnectionAborted.into()),
                _ => {}
            }
        }
    }
}

fn split(header: [u8; 8]) -> [u32; 2] {
    let both = u64::from_le_bytes(header);
    [both, both >> 32].map(|half| u32::try_from(half & u64::from(u32::MAX)).unwrap_or_default())
}

fn frame(kind: u32, text: &str) -> Vec<u8> {
    let length = u32::try_from(text.len()).unwrap_or_default();
    let mut bytes = Vec::with_capacity(8 + text.len());
    bytes.extend(kind.to_le_bytes());
    bytes.extend(length.to_le_bytes());
    bytes.extend(text.as_bytes());
    bytes
}

#[cfg(windows)]
fn connect(number: u8) -> Option<Pipe> {
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!(r"\\.\pipe\discord-ipc-{number}"))
        .ok()
}

#[cfg(unix)]
fn connect(number: u8) -> Option<Pipe> {
    let folder = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .into_iter()
        .find_map(std::env::var_os)
        .unwrap_or_else(|| "/tmp".into());
    let folder = std::path::Path::new(&folder);
    SHELTERS.iter().find_map(|shelter| {
        Pipe::connect(folder.join(shelter).join(format!("discord-ipc-{number}"))).ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_carry_their_kind_and_length() {
        let bytes = frame(FRAME, "{}");
        assert_eq!(bytes, [1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']);
        assert_eq!(split([1, 0, 0, 0, 2, 0, 0, 0]), [1, 2]);
    }
}
