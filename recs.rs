//! Daily Mix and Release Radar. Spotify hides these from new Web API apps, so
//! they are looked up with Discord's token and can also be added by link.
use std::cell::RefCell;

use super::*;

const TAG_RUN: u32 = 13;
const TAG_TOGGLE: u32 = 210;
const TAG_LINK: u32 = 211;
const TAG_ADD: u32 = 212;
const TAG_SHOW_LINK: u32 = 213;
const TAG_MINE: u32 = 214;
const TAG_OPEN_BASE: u32 = 65_000;
const TAG_PLAY_BASE: u32 = 70_000;
const TAG_REMOVE_BASE: u32 = 80_000;
const TAG_END: u32 = 90_000;
const STORE_KEY: &str = "recommendations";

#[derive(Clone)]
struct Mix {
   id: String,
   name: String,
   image: Option<String>,
   saved: bool,
}

enum Job {
   Load,
   Add,
   Play(usize),
   Open(usize),
}

#[derive(Default)]
struct Recs {
   shown: bool,
   loading: bool,
   mixes: Vec<Mix>,
   link: String,
   link_open: bool,
   note: String,
   jobs: Vec<Job>,
}

thread_local! {
   static R: RefCell<Recs> = RefCell::new(Recs::default());
}

fn wanted(name: &str) -> bool {
   let n = name.to_lowercase();
   ["daily mix", "release radar", "микс дня", "радар новинок"].iter().any(|w| n.starts_with(w))
}

fn load_saved() -> Vec<Mix> {
   let raw = storage::get(STORE_KEY).unwrap_or_default();
   raw.lines()
      .filter_map(|line| {
         let mut f = line.split('\t');
         let (id, name, image) = (f.next()?, f.next()?, f.next().unwrap_or(""));
         Some(Mix {
            id: id.to_owned(),
            name: name.to_owned(),
            image: (!image.is_empty()).then(|| image.to_owned()),
            saved: true,
         })
      })
      .collect()
}

fn store() {
   let text = R.with_borrow(|r| {
      r.mixes
         .iter()
         .filter(|m| m.saved)
         .map(|m| format!("{}\t{}\t{}", m.id, m.name, m.image.as_deref().unwrap_or("")))
         .collect::<Vec<_>>()
         .join("\n")
   });
   if storage::set(STORE_KEY, &text).is_err() {
      toast("Could not save the mix list");
   }
}

fn collect(items: &[JsonValue], found: &mut Vec<Mix>) {
   for p in items {
      let text = |k: &str| p.get(k).and_then(|v| v.text()).unwrap_or_default();
      let (id, name) = (text("id"), text("name"));
      let by_spotify =
         p.get("owner").and_then(|o| o.get("id")).and_then(|v| v.text()).as_deref() == Some("spotify");
      if by_spotify && wanted(&name) && !found.iter().any(|m| m.id == id || m.name == name) {
         let image = p
            .get("images")
            .and_then(|i| i.items().first().and_then(|f| f.get("url")))
            .and_then(|v| v.text());
         found.push(Mix { id, name, image, saved: false });
      }
   }
}

/// Saved links first, then whatever Discord's token is allowed to see.
async fn load() {
   let mut found = load_saved();
   for path in [
      "/me/playlists?limit=50",
      "/search?q=Daily%20Mix&type=playlist&limit=10",
      "/search?q=Release%20Radar&type=playlist&limit=10",
   ] {
      // A refusal is expected here and not worth reporting.
      let Ok((200, Some(data))) = spotify_api(HttpMethod::Get, path, None).await else {
         continue;
      };
      let list = data.get("playlists").and_then(|p| p.get("items")).or_else(|| data.get("items"));
      if let Some(list) = list {
         collect(&list.items(), &mut found);
      }
   }
   // A broad search can leave out single numbers, so ask for each missing one.
   for n in 1..=6 {
      let name = format!("Daily Mix {n}");
      if found.iter().any(|m| m.name == name) {
         continue;
      }
      let path = format!("/search?q={}&type=playlist&limit=10", url_encode(&name));
      if let Ok((200, Some(data))) = spotify_api(HttpMethod::Get, &path, None).await
         && let Some(list) = data.get("playlists").and_then(|p| p.get("items"))
      {
         collect(&list.items(), &mut found);
      }
   }
   found.sort_by(|a, b| a.name.cmp(&b.name));
   R.with_borrow_mut(|r| {
      r.mixes = found;
      r.loading = false;
   });
   redraw();
}

fn playlist_id(link: &str) -> Option<String> {
   let rest = link
      .trim()
      .split_once("spotify:playlist:")
      .or_else(|| link.split_once("/playlist/"))?
      .1;
   let id: String = rest.chars().take_while(char::is_ascii_alphanumeric).collect();
   (id.len() == 22).then_some(id)
}

async fn add() {
   let Some(id) = R.with_borrow(|r| playlist_id(&r.link)) else {
      toast("Paste a playlist link: Share, Copy link to playlist");
      return;
   };
   // The public embed endpoint names playlists the Web API hides.
   let url = format!(
      "https://open.spotify.com/oembed?url={}",
      url_encode(&format!("https://open.spotify.com/playlist/{id}"))
   );
   let info = match http_fetch(HttpRequest { method: HttpMethod::Get, url, headers: vec![], body: None }).await {
      Ok(res) if res.status == 200 => std::str::from_utf8(&res.body).ok().and_then(JsonValue::parse),
      _ => None,
   };
   let text = |k: &str| info.as_ref().and_then(|j| j.get(k)).and_then(|v| v.text());
   let name = text("title").unwrap_or_else(|| "Playlist".to_owned()).replace(['\t', '\n'], " ");
   let image = text("thumbnail_url");
   R.with_borrow_mut(|r| {
      r.mixes.retain(|m| m.id != id);
      r.mixes.push(Mix { id, name, image, saved: true });
      r.link.clear();
      r.link_open = false;
   });
   store();
   toast("Added to Recommendations");
   redraw();
}

async fn play(index: usize) {
   let Some(id) = R.with_borrow(|r| r.mixes.get(index).map(|m| m.id.clone())) else { return };
   let body = format!("{{\"context_uri\":{}}}", json_escape(&format!("spotify:playlist:{id}")));
   match spotify_api(HttpMethod::Put, "/me/player/play", Some(body)).await {
      Ok((status, data)) if !(200..300).contains(&status) => {
         toast(&explain_status(status, data.as_ref()));
      },
      Err(err) => toast(&err),
      Ok(_) => STATE.with_borrow_mut(|s| s.next_poll_ms = 0),
   }
}

async fn tracks_from(path: &str) -> Vec<JsonValue> {
   match spotify_api(HttpMethod::Get, path, None).await {
      Ok((200, Some(data))) => {
         data.get("items").or_else(|| data.get("queue")).map(|v| v.items()).unwrap_or_default()
      },
      _ => Vec::new(),
   }
}

/// Opens a mix in the usual track view. Spotify may refuse its track list, in
/// which case the queue shows what is coming while the mix plays.
async fn open(index: usize) {
   let Some(mix) = R.with_borrow(|r| r.mixes.get(index).cloned()) else { return };
   let uri = format!("spotify:playlist:{}", mix.id);
   manage::opened(&PlaylistEntry {
      owner: "spotify".to_owned(),
      collaborative: false,
      kind: PlaylistKind::Playlist { id: mix.id.clone(), uri: uri.clone() },
      name: mix.name.clone(),
      image: mix.image.clone(),
      total: 0,
   });
   R.with_borrow_mut(|r| r.note.clear());
   STATE.with_borrow_mut(|s| {
      s.list_view = ListView::Tracks;
      s.active_list_name = mix.name.clone();
      s.active_list_uri = Some(uri.clone());
      s.tracks.clear();
      s.tracks_loading = true;
      s.tracks_ver += 1;
   });
   render_panel(false);

   let mut tracks: Vec<TrackEntry> = tracks_from(&format!("/playlists/{}/tracks?limit=100", mix.id))
      .await
      .iter()
      .filter_map(|it| it.get("track").and_then(|t| parse_track(&t)))
      .collect();
   let mut note = String::new();
   if tracks.is_empty() {
      let playing = STATE.with_borrow(|s| {
         s.player.as_ref().and_then(|p| p.context_uri.clone()) == Some(uri.clone())
      });
      if playing {
         if let Ok((200, Some(data))) =
            spotify_api(HttpMethod::Get, "/me/player/queue", None).await
         {
            let queued = data.get("queue").map(|v| v.items()).unwrap_or_default();
            for t in data.get("currently_playing").iter().chain(queued.iter()) {
               if let Some(track) = parse_track(t)
                  && !tracks.iter().any(|x| x.uri == track.uri)
               {
                  tracks.push(track);
               }
            }
         }
         note = "Spotify hides the full list. These are the current and next songs".to_owned();
      } else {
         note = "Spotify hides the full list. Play this mix, then open it again to see what is next"
            .to_owned();
      }
   }
   // The person may have gone elsewhere while this loaded.
   if STATE.with_borrow(|s| s.active_list_uri.as_ref() != Some(&uri)) {
      return;
   }
   R.with_borrow_mut(|r| r.note = note);
   STATE.with_borrow_mut(|s| {
      s.tracks = tracks;
      s.tracks_loading = false;
      s.tracks_ver += 1;
   });
   render_panel(false);
}

pub(super) fn clear_note() {
   R.with_borrow_mut(|r| r.note.clear());
}

pub(super) fn add_note(col: &Node) {
   let note = R.with_borrow(|r| r.note.clone());
   if !note.is_empty()
      && let Ok(n) = txt(note, TextStyle::Muted, None)
   {
      col.insert(&n, None);
   }
}

fn redraw() {
   STATE.with_borrow_mut(|s| s.lists_ver += 1);
   render_panel(false);
}

pub(super) fn shown() -> bool {
   R.with_borrow(|r| r.shown)
}

/// The "Your playlists" button, which leads back from the mixes.
pub(super) fn add_mine(header: &Node) {
   let style = if shown() { ButtonStyle::Ghost } else { ButtonStyle::Primary };
   if let Ok(b) = small_button(TAG_MINE, "Your playlists", style) {
      header.insert(&b, None);
   }
}

pub(super) fn add_toggle(header: &Node) {
   if let Ok(b) = small_button(
      TAG_TOGGLE,
      "Recommendations",
      if shown() { ButtonStyle::Primary } else { ButtonStyle::Ghost },
   ) {
      header.insert(&b, None);
   }
}

/// Draws the mixes in the place of the playlists.
pub(super) fn draw(list: &Node) {
   let (mixes, loading) = R.with_borrow(|r| (r.mixes.clone(), r.loading));
   let note = |value: &str| {
      if let Ok(n) = txt(value.to_owned(), TextStyle::Muted, None) {
         list.insert(&n, None);
      }
   };
   if loading {
      note("Looking for your mixes…");
   } else if mixes.is_empty() {
      note("Spotify did not share your mixes. Add each one by its link under Your playlists");
   }
   for (i, mix) in mixes.iter().enumerate() {
      let Ok(row) = Node::create(TAG_STATIC, &Component::Row(stack(Space::Sm, Align::Center))) else {
         continue;
      };
      if let Some(url) = &mix.image
         && let Ok(img) = Node::create(
            TAG_STATIC,
            &Component::Image(Image { url: url.clone(), width: 44, height: 44 }),
         )
      {
         row.insert(&img, None);
      }
      if let Ok(b) = small_button(TAG_OPEN_BASE + i as u32, &truncate(&mix.name, 24), ButtonStyle::Ghost) {
         row.insert(&b, None);
      }
      if let Ok(b) = small_button(TAG_PLAY_BASE + i as u32, "▶", ButtonStyle::Ghost) {
         row.insert(&b, None);
      }
      if mix.saved
         && let Ok(b) = small_button(TAG_REMOVE_BASE + i as u32, "✕", ButtonStyle::Ghost)
      {
         row.insert(&b, None);
      }
      list.insert(&row, None);
   }
}

/// "+ Add by link", shown with the person's own playlists.
pub(super) fn add_link_row(col: &Node) {
   let (link, link_open) = R.with_borrow(|r| (r.link.clone(), r.link_open));
   if !link_open {
      if let Ok(b) = small_button(TAG_SHOW_LINK, "+ Add by link", ButtonStyle::Ghost) {
         col.insert(&b, None);
      }
      return;
   }
   let Ok(row) = Node::create(TAG_STATIC, &Component::Row(stack(Space::Xs, Align::Center))) else {
      return;
   };
   if let Ok(input) = Node::create(
      TAG_LINK,
      &Component::Input(Input {
         initial: link,
         placeholder: "Playlist link".to_owned(),
         style: InputStyle::Plain,
         multiline: false,
      }),
   ) {
      row.insert(&input, None);
   }
   if let Ok(b) = small_button(TAG_ADD, "Add", ButtonStyle::Ghost) {
      row.insert(&b, None);
   }
   col.insert(&row, None);
}

fn push(job: Job) {
   R.with_borrow_mut(|r| r.jobs.push(job));
   defer(TAG_RUN, 0);
}

pub(super) fn ui_event(tag: u32, event: &Event) -> bool {
   match (tag, event) {
      (TAG_TOGGLE, Event::Press) => {
         let load = R.with_borrow_mut(|r| {
            let load = !r.shown;
            r.shown = true;
            r.loading |= load;
            load
         });
         redraw();
         if load {
            push(Job::Load);
         }
      },
      (TAG_MINE, Event::Press) => {
         R.with_borrow_mut(|r| {
            r.shown = false;
            r.link_open = false;
         });
         redraw();
      },
      (TAG_SHOW_LINK, Event::Press) => {
         R.with_borrow_mut(|r| r.link_open = true);
         redraw();
      },
      (TAG_LINK, Event::Input(v)) => R.with_borrow_mut(|r| r.link = v.clone()),
      (TAG_LINK, Event::Submit(v)) => {
         R.with_borrow_mut(|r| r.link = v.clone());
         push(Job::Add);
      },
      (TAG_ADD, Event::Press) => push(Job::Add),
      (t, Event::Press) if (TAG_OPEN_BASE..TAG_PLAY_BASE).contains(&t) => {
         push(Job::Open((t - TAG_OPEN_BASE) as usize));
      },
      (t, Event::Press) if (TAG_PLAY_BASE..TAG_REMOVE_BASE).contains(&t) => {
         push(Job::Play((t - TAG_PLAY_BASE) as usize));
      },
      (t, Event::Press) if (TAG_REMOVE_BASE..TAG_END).contains(&t) => {
         R.with_borrow_mut(|r| {
            let i = (t - TAG_REMOVE_BASE) as usize;
            if i < r.mixes.len() {
               r.mixes.remove(i);
            }
         });
         store();
         redraw();
      },
      _ => return false,
   }
   true
}

pub(super) async fn run() {
   loop {
      let job = R.with_borrow_mut(|r| (!r.jobs.is_empty()).then(|| r.jobs.remove(0)));
      match job {
         Some(Job::Load) => load().await,
         Some(Job::Add) => add().await,
         Some(Job::Play(i)) => play(i).await,
         Some(Job::Open(i)) => open(i).await,
         None => break,
      }
   }
}

pub(super) const RUN_TAG: u32 = TAG_RUN;
