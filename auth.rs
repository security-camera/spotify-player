//! Spotify OAuth (Authorization Code + PKCE) helpers. No host calls here.
use sha2::{Digest, Sha256};

pub const REDIRECT_URI: &str = "http://127.0.0.1:8888/callback";
pub const SCOPES: &str = "playlist-read-private playlist-read-collaborative user-library-read user-library-modify playlist-modify-private playlist-modify-public";

pub fn url_encode(s: &str) -> String {
   let mut out = String::with_capacity(s.len());
   for b in s.bytes() {
      match b {
         b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
         _ => out.push_str(&format!("%{b:02X}")),
      }
   }
   out
}

fn base64url(data: &[u8]) -> String {
   const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
   let mut out = String::new();
   for chunk in data.chunks(3) {
      let mut n = 0u32;
      for i in 0..3 {
         n = (n << 8) | u32::from(*chunk.get(i).unwrap_or(&0));
      }
      for i in 0..=chunk.len() {
         out.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
      }
   }
   out
}

/// 43 characters derived from a secret seed, usable as a PKCE verifier or state.
pub fn derive(seed: &str) -> String {
   base64url(&Sha256::digest(seed.as_bytes()))
}

pub fn authorize_url(client_id: &str, verifier: &str, state: &str) -> String {
   format!(
      "https://accounts.spotify.com/authorize?response_type=code&client_id={}&scope={}&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}",
      url_encode(client_id),
      url_encode(SCOPES),
      url_encode(REDIRECT_URI),
      derive(verifier),
      url_encode(state),
   )
}

/// Takes the address the browser was redirected to and returns the code.
pub fn code_from_redirect(pasted: &str, state: &str) -> Result<String, &'static str> {
   let query = pasted
      .trim()
      .split_once('?')
      .map(|(_, q)| q.split('#').next().unwrap_or(""))
      .ok_or("Paste the whole address from the browser")?;
   let param = |name: &str| {
      query
         .split('&')
         .filter_map(|p| p.split_once('='))
         .find(|(k, _)| *k == name)
         .map(|(_, v)| v.to_owned())
   };
   if param("state").as_deref() != Some(state) {
      return Err("That address is from an older attempt, press Connect again");
   }
   if param("error").is_some() {
      return Err("Spotify access was not granted");
   }
   param("code").filter(|c| !c.is_empty()).ok_or("No code in that address")
}
