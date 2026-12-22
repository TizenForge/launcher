//! Downloads a wallpaper or a wallpaper list over HTTPS.
use crate::wallpaper::MAX_BYTES;
use std::io::Write;
use std::time::{Duration, Instant};

/// Downloads at most `MAX_BYTES` in two minutes. The errors never contain the link, because a link can hold a secret.
pub fn fetch(url: &str) -> Result<Vec<u8>, &'static str> {
    use tizenforge_http::{self as http, Request};
    let mut body = Body { data: Vec::new(), end: Instant::now() + Duration::from_secs(120) };
    match http::send(&Request::get(url), &mut body, &mut |_| {}) {
        Ok(200) if !body.data.is_empty() => Ok(body.data),
        Ok(_) => Err("The server did not give this file"),
        Err(tizenforge_app::Error::Http { certificate: true, .. }) => Err("The TV does not trust this server"),
        Err(e) => {
            log::warn!("launcher: download: {e}");
            Err("Could not download this link")
        }
    }
}

/// Collects a download and stops it at the size and time limits.
pub struct Body {
    pub data: Vec<u8>,
    pub end: Instant,
}

impl Write for Body {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.data.len() + bytes.len() > MAX_BYTES as usize || Instant::now() > self.end {
            return Err(std::io::Error::other("The download exceeds its limit"));
        }
        self.data.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_stops_at_its_limits() {
        let mut body = Body { data: Vec::new(), end: Instant::now() + Duration::from_secs(60) };
        assert!(body.write(&vec![0; MAX_BYTES as usize]).is_ok());
        assert!(body.write(&[0]).is_err());
        let mut late = Body { data: Vec::new(), end: Instant::now() - Duration::from_millis(1) };
        assert!(late.write(&[0]).is_err());
    }
}
